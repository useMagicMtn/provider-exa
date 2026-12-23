use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::Result;
use magicmtn_sdk::plugin::{CredentialValues, ErrorCode, ProviderError};
use magicmtn_sdk::provider_setup::{ConfiguredConnection, ProviderSetup};
use magicmtn_sdk::{BoxFuture, SearchEngineBackend, SearchRequest, SearchResponse, SearchResult};
use reqwest::header::HeaderValue;
use reqwest::{Client, RequestBuilder, StatusCode};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use url::{Host, Url};

const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
// Bound the search payload separately from the host's limit on the full RPC frame.
const MAX_RESULT_BYTES: usize = 768 * 1024;
const MAX_CONTENT_CHARS: usize = 4000;

/// Exa-backed implementation of MagicMtn's web search contract.
#[derive(Clone)]
pub struct ExaProvider {
    client: Client,
    api_root: Url,
    api_key: Option<HeaderValue>,
}

impl ExaProvider {
    /// Connect to Exa with the credential supplied by the MagicMtn host.
    pub fn from_credential(credential: &CredentialValues) -> Result<Self> {
        let key = credential
            .0
            .get("EXA_API_KEY")
            .ok_or_else(|| invalid("missing Exa API key"))?;
        Self::with_key(Url::parse("https://api.exa.ai/")?, Some(key))
    }

    /// Construct an embedded provider. Alternate roots support HTTPS services
    /// and loopback HTTP test servers; the executable uses Exa's public API.
    pub fn new(api_root: Url, api_key: Option<String>) -> Result<Self> {
        Self::with_key(api_root, api_key.as_deref())
    }

    fn with_key(api_root: Url, api_key: Option<&str>) -> Result<Self> {
        let loopback = match api_root.host() {
            Some(Host::Domain("localhost")) => true,
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            _ => false,
        };
        if !(api_root.scheme() == "https" || (api_root.scheme() == "http" && loopback))
            || api_root.host().is_none()
            || api_root.path() != "/"
            || !api_root.username().is_empty()
            || api_root.password().is_some()
            || api_root.query().is_some()
            || api_root.fragment().is_some()
        {
            return Err(invalid(
                "Exa API root requires HTTPS or loopback HTTP and a bare host",
            ));
        }
        let api_key = api_key
            .map(|key| {
                if key.trim().is_empty() {
                    return Err(invalid("EXA_API_KEY must be nonempty"));
                }
                let mut header =
                    HeaderValue::from_str(key).map_err(|_| invalid("EXA_API_KEY is invalid"))?;
                header.set_sensitive(true);
                Ok(header)
            })
            .transpose()?;
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|_| {
                error(
                    ErrorCode::Internal,
                    false,
                    "could not create Exa HTTP client",
                )
            })?;
        Ok(Self {
            client,
            api_root,
            api_key,
        })
    }

    async fn send<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T> {
        let key = self
            .api_key
            .as_ref()
            .ok_or_else(|| invalid("missing Exa API key"))?;
        let mut response = request
            .header("x-api-key", key.clone())
            .send()
            .await
            .map_err(|_| upstream(true, "Exa request failed"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(http_error(status));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| upstream(true, "Exa response was interrupted"))?
        {
            if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
                return Err(upstream(false, "Exa response exceeded the size limit"));
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes)
            .map_err(|_| upstream(false, "Exa returned an invalid response"))
    }

    async fn team_id(&self) -> Result<String> {
        // Leave time for startup and the reply within the SDK host's 10-second verification limit.
        let team: Team = self
            .send(
                self.client
                    .get(self.api_root.join("websets/v0/teams/me")?)
                    .timeout(Duration::from_secs(8)),
            )
            .await?;
        if team.object != "team"
            || team.id.is_empty()
            || team.id.len() > 512
            || !team
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            || self
                .api_key
                .as_ref()
                .is_some_and(|key| key.as_bytes() == team.id.as_bytes())
        {
            return Err(upstream(false, "Exa returned an invalid team identity"));
        }
        Ok(team.id)
    }

    async fn search_web(&self, request: &SearchRequest) -> Result<SearchResponse> {
        if request.query.trim().is_empty() || !(1..=100).contains(&request.max_results) {
            return Err(invalid(
                "search requires a nonempty query and 1 to 100 results",
            ));
        }
        let include = normalize_domains(&request.include_domains)?;
        let exclude = normalize_domains(&request.exclude_domains)?;
        let mut body = json!({
            "query": request.query,
            "type": "auto",
            "numResults": request.max_results,
            "contents": {"highlights": true}
        });
        if !include.is_empty() {
            body["includeDomains"] = json!(include);
        }
        if !exclude.is_empty() {
            body["excludeDomains"] = json!(exclude);
        }
        let response: ExaResponse = self
            .send(self.client.post(self.api_root.join("search")?).json(&body))
            .await?;
        let mut results = Vec::new();
        for result in response.results {
            let url = Url::parse(&result.url)
                .map_err(|_| upstream(false, "Exa returned an invalid source URL"))?;
            if !matches!(url.scheme(), "http" | "https")
                || url.host_str().is_none()
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err(upstream(false, "Exa returned an invalid source URL"));
            }
            let host = url.host_str().unwrap_or_default();
            let host = host.strip_suffix('.').unwrap_or(host);
            if (!include.is_empty() && !matches_domains(host, &include))
                || matches_domains(host, &exclude)
            {
                continue;
            }
            let highlights = result.highlights.unwrap_or_default().join("\n\n");
            let content = if highlights.trim().is_empty() {
                result.text.unwrap_or_default()
            } else {
                highlights
            };
            results.push(SearchResult {
                url: url.into(),
                title: result.title.unwrap_or_default(),
                content: content.chars().take(MAX_CONTENT_CHARS).collect(),
            });
            if results.len() == request.max_results as usize {
                break;
            }
        }
        let response = SearchResponse { results };
        if serde_json::to_vec(&response)?.len() > MAX_RESULT_BYTES {
            return Err(upstream(
                false,
                "Exa search results exceeded the output limit; request fewer results",
            ));
        }
        Ok(response)
    }
}

impl ProviderSetup for ExaProvider {
    fn configure<'a>(
        &'a self,
        options: &'a BTreeMap<String, String>,
    ) -> BoxFuture<'a, ConfiguredConnection> {
        Box::pin(async move {
            if !options.is_empty() {
                return Err(invalid("Exa takes no connection options"));
            }
            Ok(ConfiguredConnection {
                account: self.team_id().await?,
                configuration: BTreeMap::new(),
            })
        })
    }

    fn verify(&self) -> BoxFuture<'_, String> {
        Box::pin(self.team_id())
    }
}

#[derive(Deserialize)]
struct Team {
    object: String,
    id: String,
}

impl SearchEngineBackend for ExaProvider {
    fn search<'a>(&'a self, request: &'a SearchRequest) -> BoxFuture<'a, SearchResponse> {
        Box::pin(self.search_web(request))
    }
}

#[derive(Deserialize)]
struct ExaResponse {
    results: Vec<ExaResult>,
}

#[derive(Deserialize)]
struct ExaResult {
    url: String,
    title: Option<String>,
    highlights: Option<Vec<String>>,
    text: Option<String>,
}

fn normalize_domains(domains: &[String]) -> Result<Vec<String>> {
    if domains.len() > 1200 {
        return Err(invalid("each domain filter supports at most 1200 entries"));
    }
    let mut normalized = Vec::new();
    for domain in domains {
        // Validate the hostname syntax before URL parsing can normalize away
        // separators, whitespace, or percent escapes.
        if domain
            .chars()
            .any(|c| c.is_whitespace() || "/\\:@?#%*".contains(c))
        {
            return Err(invalid("domain filters require bare hostnames"));
        }
        let Ok(Host::Domain(host)) = Host::parse(domain.strip_suffix('.').unwrap_or(domain)) else {
            return Err(invalid("domain filters require bare hostnames"));
        };
        if host.len() > 253
            || host.split('.').any(|label| {
                label.is_empty()
                    || label.len() > 63
                    || label.starts_with('-')
                    || label.ends_with('-')
                    || !label
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-')
            })
        {
            return Err(invalid("domain filters require valid hostnames"));
        }
        if !normalized.contains(&host) {
            normalized.push(host);
        }
    }
    Ok(normalized)
}

fn matches_domains(host: &str, domains: &[String]) -> bool {
    domains.iter().any(|domain| {
        host == domain
            || host
                .strip_suffix(domain.as_str())
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

fn error(code: ErrorCode, retryable: bool, message: &str) -> anyhow::Error {
    ProviderError {
        code,
        retryable,
        message: message.into(),
    }
    .into()
}

fn invalid(message: &str) -> anyhow::Error {
    error(ErrorCode::InvalidRequest, false, message)
}

fn upstream(retryable: bool, message: &str) -> anyhow::Error {
    error(ErrorCode::UpstreamUnavailable, retryable, message)
}

fn http_error(status: StatusCode) -> anyhow::Error {
    // Upstream bodies and raw transport errors can echo queries or secrets.
    match status {
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => {
            invalid("Exa rejected the request")
        }
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            invalid("Exa authentication failed; check EXA_API_KEY")
        }
        StatusCode::PAYMENT_REQUIRED => invalid("Exa account requires search credits"),
        StatusCode::TOO_MANY_REQUESTS => upstream(true, "Exa rate limit reached"),
        _ => upstream(
            status.is_server_error() || status == StatusCode::REQUEST_TIMEOUT,
            "Exa request failed",
        ),
    }
}
