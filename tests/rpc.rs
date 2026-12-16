#![cfg(feature = "plugin")]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use magicmtn_provider_framework::host::Client;
use magicmtn_sdk::SearchRequest;
use magicmtn_sdk::plugin::{
    ErrorCode, Operation, Outcome, PROTOCOL_VERSION, Request, Response, Value,
};

#[test]
fn discovers_and_dispatches_search_without_credentials_over_persistent_rpc() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_magicmtn-provider-exa"))
        .env_remove("EXA_API_KEY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start provider");
    let mut stdin = child.stdin.take().expect("stdin");
    for (index, operation) in [
        Operation::Describe,
        Operation::Search {
            request: SearchRequest::new("query"),
        },
        Operation::SandboxCreate {
            egress: magicmtn_sdk::computer::EgressPolicy::Unrestricted,
            template: "test".into(),
            ttl_seconds: None,
        },
        Operation::Describe,
        Operation::Shutdown,
    ]
    .into_iter()
    .enumerate()
    {
        serde_json::to_writer(
            &mut stdin,
            &Request {
                id: index as u64,
                protocol_version: PROTOCOL_VERSION,
                provider: "exa".into(),
                operation,
            },
        )
        .expect("encode request");
        stdin.write_all(b"\n").expect("write frame");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("provider output");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses: Vec<Response> = String::from_utf8(output.stdout)
        .expect("UTF-8 frames")
        .lines()
        .map(|line| serde_json::from_str(line).expect("response frame"))
        .collect();
    assert_eq!(responses.len(), 5);
    for (index, response) in responses.iter().enumerate() {
        assert_eq!(response.id, index as u64);
        assert_eq!(response.provider, "exa");
        assert_eq!(response.protocol_version, PROTOCOL_VERSION);
    }
    let Outcome::Ok(Value::Description(manifest)) = &responses[0].outcome else {
        panic!("manifest");
    };
    assert!(manifest.capabilities.search);
    let Outcome::Error(error) = &responses[1].outcome else {
        panic!("credential error");
    };
    assert_eq!(error.code, ErrorCode::InvalidRequest);
    assert!(error.message.contains("EXA_API_KEY"));
    let Outcome::Error(error) = &responses[2].outcome else {
        panic!("unsupported operation");
    };
    assert_eq!(error.code, ErrorCode::UnsupportedOperation);
    assert!(matches!(
        responses[3].outcome,
        Outcome::Ok(Value::Description(_))
    ));
    assert!(matches!(responses[4].outcome, Outcome::Ok(Value::Done)));
}

#[tokio::test]
async fn sdk_host_negotiates_search_and_dispatches_validation_errors() {
    let client = Client::start(
        Path::new(env!("CARGO_BIN_EXE_magicmtn-provider-exa")),
        "exa",
    )
    .await
    .expect("SDK handshake");
    assert!(client.manifest.capabilities.search);
    // An invalid query exercises dispatch without contacting Exa, even if a
    // developer has configured real credentials in the test environment.
    let error = client
        .call(
            Operation::Search {
                request: SearchRequest::new(" "),
            },
            Duration::from_secs(2),
        )
        .await
        .expect_err("invalid query");
    assert_eq!(
        error
            .downcast_ref::<magicmtn_sdk::plugin::ProviderError>()
            .expect("typed error")
            .code,
        ErrorCode::InvalidRequest
    );
    client.shutdown().await;
}

#[test]
fn cli_reports_credential_errors_on_stderr() {
    let output = Command::new(env!("CARGO_BIN_EXE_magicmtn-provider-exa"))
        .env_remove("EXA_API_KEY")
        .args([
            "search",
            "Rust async",
            "--max-results",
            "3",
            "--include-domain",
            "rust-lang.org",
        ])
        .output()
        .expect("run CLI");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("EXA_API_KEY"));
}
