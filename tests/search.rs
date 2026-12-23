use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use magicmtn_provider_exa::ExaProvider;
use magicmtn_sdk::plugin::{ErrorCode, ProviderError};
use magicmtn_sdk::provider_setup::ProviderSetup;
use magicmtn_sdk::{SearchEngineBackend, SearchRequest};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use url::Url;

struct Server {
    root: Url,
    requests: mpsc::UnboundedReceiver<(HeaderMap, Value)>,
    task: tokio::task::JoinHandle<()>,
}

impl Server {
    async fn start(status: StatusCode, body: String, headers: HeaderMap) -> Self {
        let (sender, requests) = mpsc::unbounded_channel();
        let handler = move |request_headers: HeaderMap, data: Bytes| {
            let request = if data.is_empty() {
                Value::Null
            } else {
                serde_json::from_slice(&data).expect("JSON request")
            };
            sender
                .send((request_headers, request))
                .expect("record request");
            let response = (status, headers.clone(), body.clone());
            async move { response }
        };
        let app = Router::new()
            .route("/search", post(handler.clone()))
            .route("/websets/v0/teams/me", get(handler));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock API");
        let root = Url::parse(&format!(
            "http://{}/",
            listener.local_addr().expect("local address")
        ))
        .expect("mock URL");
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.expect("serve mock API");
        });
        Self {
            root,
            requests,
            task,
        }
    }

    async fn json(value: Value) -> Self {
        Self::start(StatusCode::OK, value.to_string(), HeaderMap::new()).await
    }

    fn provider(&self) -> ExaProvider {
        ExaProvider::new(self.root.clone(), Some("test-secret".into())).expect("create provider")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn assert_error(error: anyhow::Error, code: ErrorCode, retryable: bool) {
    let error = error
        .downcast_ref::<ProviderError>()
        .expect("typed provider error");
    assert_eq!(error.code, code);
    assert_eq!(error.retryable, retryable);
    assert!(!error.message.contains("test-secret"));
    assert!(!error.message.contains("private-query"));
}

#[tokio::test]
async fn setup_and_verification_return_the_same_team_across_key_rotation() {
    let mut server = Server::json(json!({
        "object": "team", "id": "team_123", "name": "Example"
    }))
    .await;
    for key in ["test-secret", "rotated-secret"] {
        let provider = ExaProvider::new(server.root.clone(), Some(key.into())).unwrap();
        let connection = provider.configure(&Default::default()).await.unwrap();
        assert_eq!(connection.account, "team_123");
        assert!(connection.configuration.is_empty());
        assert_eq!(provider.verify().await.unwrap(), connection.account);
        for _ in 0..2 {
            let (headers, body) = server.requests.try_recv().unwrap();
            assert_eq!(headers["x-api-key"], key);
            assert!(body.is_null());
        }
    }
    assert!(server.requests.try_recv().is_err());
}

#[tokio::test]
async fn setup_rejects_invalid_team_responses_and_never_returns_the_key_as_identity() {
    for body in [
        json!({"object": "team", "id": ""}),
        json!({"object": "team", "id": "test-secret"}),
        json!({"object": "key", "id": "key_1"}),
        json!({"object": "team", "id": "team with spaces"}),
        json!({"object": "team", "id": "a".repeat(513)}),
        json!({"object": "team"}),
    ] {
        let server = Server::json(body).await;
        assert_error(
            server.provider().verify().await.unwrap_err(),
            ErrorCode::UpstreamUnavailable,
            false,
        );
    }
    let server = Server::start(
        StatusCode::UNAUTHORIZED,
        "test-secret".into(),
        HeaderMap::new(),
    )
    .await;
    assert_error(
        server
            .provider()
            .configure(&Default::default())
            .await
            .unwrap_err(),
        ErrorCode::InvalidRequest,
        false,
    );
}

#[tokio::test]
async fn translates_search_and_enforces_domains_before_limiting_ranked_results() {
    let mut server = Server::json(json!({"results": [
        {"url": "https://notexample.com/outside", "highlights": ["outside"]},
        {"url": "https://example.com.evil.test/outside"},
        {"url": "https://sub.blocked.example.com/excluded"},
        {"url": "https://DOCS.EXAMPLE.COM/first", "title": "First", "highlights": ["one", "two"]},
        {"url": "https://example.com/second", "title": "Second", "highlights": ["three"]},
        {"url": "https://example.com/third", "title": "Third"}
    ]}))
    .await;
    let mut request = SearchRequest::new("private-query");
    request.max_results = 2;
    request.include_domains = vec!["EXAMPLE.com".into(), "example.com".into()];
    request.exclude_domains = vec!["blocked.EXAMPLE.com".into()];
    let response = server.provider().search(&request).await.expect("search");
    assert_eq!(response.results.len(), 2);
    assert_eq!(response.results[0].url, "https://docs.example.com/first");
    assert_eq!(response.results[0].content, "one\n\ntwo");
    assert_eq!(response.results[1].title, "Second");
    let (headers, body) = server.requests.recv().await.expect("received request");
    assert_eq!(headers["x-api-key"], "test-secret");
    assert_eq!(
        body,
        json!({
            "query": "private-query", "type": "auto", "numResults": 2,
            "includeDomains": ["example.com"], "excludeDomains": ["blocked.example.com"],
            "contents": {"highlights": true}
        })
    );
    assert!(
        server.requests.try_recv().is_err(),
        "search makes one API call"
    );
}

#[tokio::test]
async fn preserves_unicode_excerpts_and_handles_optional_source_fields() {
    let server = Server::json(json!({"results": [
        {"url": "https://example.com/1", "highlights": ["雪".repeat(5000)]},
        {"url": "https://example.com/2", "title": null, "highlights": [], "text": "source text"},
        {"url": "https://example.com/3", "highlights": null, "summary": "generated answer"}
    ]}))
    .await;
    let response = server
        .provider()
        .search(&SearchRequest::new("query"))
        .await
        .expect("search");
    assert_eq!(response.results[0].content, "雪".repeat(4000));
    assert_eq!(response.results[1].content, "source text");
    assert_eq!(response.results[1].title, "");
    assert_eq!(response.results[2].content, "");
}

#[tokio::test]
async fn empty_matches_are_successful_and_unrestricted_search_omits_filters() {
    let mut server = Server::json(json!({"results": []})).await;
    let response = server
        .provider()
        .search(&SearchRequest::new("query"))
        .await
        .expect("search");
    assert!(response.results.is_empty());
    let (_, body) = server.requests.recv().await.expect("received request");
    assert_eq!(body["numResults"], 10);
    assert!(body.get("includeDomains").is_none());
    assert!(body.get("excludeDomains").is_none());
}

#[tokio::test]
async fn rejects_invalid_requests_before_contacting_exa() {
    let mut server = Server::json(json!({"results": []})).await;
    let provider = server.provider();
    let mut requests = vec![SearchRequest::new(" \n\t")];
    for count in [0, 101, u32::MAX] {
        let mut request = SearchRequest::new("query");
        request.max_results = count;
        requests.push(request);
    }
    for domain in [
        "",
        "https://example.com",
        "example.com/path",
        "*.example.com",
        "example.com:443",
        "a@b.com",
        " example.com",
        "a..com",
        "-example.com",
        "a_b.com",
        "%65xample.com",
        "127.0.0.1",
    ] {
        let mut request = SearchRequest::new("query");
        request.include_domains = vec![domain.into()];
        requests.push(request);
    }
    let mut too_many_domains = SearchRequest::new("query");
    too_many_domains.exclude_domains = vec!["example.com".into(); 1201];
    requests.push(too_many_domains);
    for request in requests {
        assert_error(
            provider
                .search(&request)
                .await
                .expect_err("invalid request"),
            ErrorCode::InvalidRequest,
            false,
        );
    }
    assert!(server.requests.try_recv().is_err());
}

#[tokio::test]
async fn http_errors_are_typed_sanitized_and_never_retried_automatically() {
    for (status, code, retryable) in [
        (400, ErrorCode::InvalidRequest, false),
        (401, ErrorCode::InvalidRequest, false),
        (402, ErrorCode::InvalidRequest, false),
        (403, ErrorCode::InvalidRequest, false),
        (408, ErrorCode::UpstreamUnavailable, true),
        (429, ErrorCode::UpstreamUnavailable, true),
        (500, ErrorCode::UpstreamUnavailable, true),
        (503, ErrorCode::UpstreamUnavailable, true),
    ] {
        let mut server = Server::start(
            StatusCode::from_u16(status).expect("status"),
            "test-secret private-query".into(),
            HeaderMap::new(),
        )
        .await;
        let error = server
            .provider()
            .search(&SearchRequest::new("private-query"))
            .await
            .expect_err("upstream failure");
        assert_error(error, code, retryable);
        server.requests.recv().await.expect("one request");
        assert!(server.requests.try_recv().is_err());
    }
}

#[tokio::test]
async fn malformed_successes_and_oversized_responses_are_errors() {
    for body in [
        "not json test-secret".into(),
        json!({"error": "private-query"}).to_string(),
        json!({"results": null}).to_string(),
        json!({"results": [{"title": "missing URL"}]}).to_string(),
        json!({"results": [{"url": "ftp://example.com/file"}]}).to_string(),
        json!({"results": [{"url": "https://secret@example.com/"}]}).to_string(),
        json!({"results": [{"url": "relative/path"}]}).to_string(),
        "x".repeat(2 * 1024 * 1024 + 1),
    ] {
        let server = Server::start(StatusCode::OK, body, HeaderMap::new()).await;
        assert_error(
            server
                .provider()
                .search(&SearchRequest::new("query"))
                .await
                .expect_err("bad response"),
            ErrorCode::UpstreamUnavailable,
            false,
        );
    }
}

#[tokio::test]
async fn redirects_do_not_forward_credentials() {
    let mut destination = Server::json(json!({"results": []})).await;
    let mut headers = HeaderMap::new();
    headers.insert(
        "location",
        destination
            .root
            .join("search")
            .expect("URL")
            .as_str()
            .parse()
            .expect("header"),
    );
    let server = Server::start(StatusCode::TEMPORARY_REDIRECT, String::new(), headers).await;
    assert_error(
        server
            .provider()
            .search(&SearchRequest::new("query"))
            .await
            .expect_err("redirect rejected"),
        ErrorCode::UpstreamUnavailable,
        false,
    );
    assert!(destination.requests.try_recv().is_err());
}

#[tokio::test]
async fn missing_credentials_prevent_upstream_requests() {
    let mut server = Server::json(json!({"results": []})).await;
    let provider =
        ExaProvider::new(server.root.clone(), None).expect("credential-free construction");
    assert_error(
        provider
            .search(&SearchRequest::new("query"))
            .await
            .expect_err("missing key"),
        ErrorCode::InvalidRequest,
        false,
    );
    assert_error(
        provider.verify().await.expect_err("missing key"),
        ErrorCode::InvalidRequest,
        false,
    );
    assert!(server.requests.try_recv().is_err());
}

#[test]
fn rejects_unsafe_endpoints_and_invalid_credentials() {
    for root in [
        "http://api.exa.ai/",
        "https://secret@api.exa.ai/",
        "https://api.exa.ai/path",
        "https://api.exa.ai/?key=secret",
        "https://api.exa.ai/#fragment",
    ] {
        assert!(ExaProvider::new(Url::parse(root).expect("URL"), None).is_err());
    }
    for key in ["", " \t", "test-secret\r\nheader: value"] {
        assert!(
            ExaProvider::new(
                Url::parse("https://api.exa.ai/").expect("URL"),
                Some(key.into())
            )
            .is_err()
        );
    }
}

#[tokio::test]
async fn normalizes_internationalized_domains_and_excludes_their_subdomains() {
    let mut server = Server::json(json!({"results": [
        {"url": "https://xn--bcher-kva.de/", "title": "Books"},
        {"url": "https://shop.xn--bcher-kva.de/", "title": "Excluded"}
    ]}))
    .await;
    let mut request = SearchRequest::new("books");
    request.include_domains = vec!["BÜCHER.de.".into()];
    request.exclude_domains = vec!["shop.bücher.de".into()];
    let response = server.provider().search(&request).await.expect("search");
    assert_eq!(response.results.len(), 1);
    assert_eq!(response.results[0].title, "Books");
    let (_, body) = server.requests.recv().await.expect("received request");
    assert_eq!(body["includeDomains"], json!(["xn--bcher-kva.de"]));
    assert_eq!(body["excludeDomains"], json!(["shop.xn--bcher-kva.de"]));
}

#[tokio::test]
async fn returns_a_typed_error_when_results_would_overflow_rpc_frames() {
    let results: Vec<Value> = (0..100)
        .map(|index| {
            json!({
                "url": format!("https://example.com/{index}"),
                "highlights": ["雪".repeat(4000)]
            })
        })
        .collect();
    let server = Server::json(json!({"results": results})).await;
    let mut request = SearchRequest::new("query");
    request.max_results = 100;
    assert_error(
        server
            .provider()
            .search(&request)
            .await
            .expect_err("output too large"),
        ErrorCode::UpstreamUnavailable,
        false,
    );
}

#[tokio::test]
async fn connection_failures_are_typed_and_sanitized() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("reserve port");
    let address = listener.local_addr().expect("local address");
    drop(listener);
    let provider = ExaProvider::new(
        Url::parse(&format!("http://{address}/")).expect("URL"),
        Some("test-secret".into()),
    )
    .expect("provider");
    assert_error(
        provider
            .search(&SearchRequest::new("private-query"))
            .await
            .expect_err("closed port"),
        ErrorCode::UpstreamUnavailable,
        true,
    );
}
