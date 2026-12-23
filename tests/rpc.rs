#![cfg(feature = "plugin")]

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use magicmtn_provider_framework::host::{CredentialRef, PreparedCredential, Registry};
use magicmtn_sdk::SearchRequest;
use magicmtn_sdk::plugin::{
    CredentialValues, DIAGNOSTIC_PROTOCOL_VERSION, ErrorCode, Operation, Outcome, ProviderError,
    ProviderStartup, Request, Response, Value,
};

const EXE: &str = env!("CARGO_BIN_EXE_magicmtn-provider-exa");

fn credentials() -> CredentialValues {
    CredentialValues([("EXA_API_KEY".into(), "test-secret".into())].into())
}

fn exchange<const N: usize>(
    credential: Option<&CredentialValues>,
    operations: [Operation; N],
) -> Vec<Outcome> {
    let mut child = Command::new(EXE)
        .env("EXA_API_KEY", "ignored-ambient-key")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start provider");
    let mut stdin = child.stdin.take().unwrap();
    let startup = ProviderStartup {
        id: 1,
        protocol_version: DIAGNOSTIC_PROTOCOL_VERSION,
        provider: "exa",
        credential,
        verify_account: false,
    };
    serde_json::to_writer(&mut stdin, &startup).unwrap();
    writeln!(stdin).unwrap();
    for (index, operation) in operations.into_iter().enumerate() {
        let request = Request {
            id: index as u64 + 2,
            protocol_version: DIAGNOSTIC_PROTOCOL_VERSION,
            provider: "exa".into(),
            operation,
        };
        serde_json::to_writer(&mut stdin, &request).unwrap();
        writeln!(stdin).unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let frames = String::from_utf8(output.stdout).unwrap();
    for secret in ["test-secret", "ignored-ambient-key", "private-query"] {
        assert!(!frames.contains(secret));
    }
    assert_eq!(frames.lines().count(), N + 1);
    frames
        .lines()
        .enumerate()
        .map(|(index, line)| {
            let response: Response = serde_json::from_str(line).unwrap();
            assert_eq!(response.id, index as u64 + 1);
            assert_eq!(response.provider, "exa");
            assert_eq!(response.protocol_version, DIAGNOSTIC_PROTOCOL_VERSION);
            response.outcome
        })
        .collect()
}

#[test]
fn discovery_advertises_search_and_setup_without_credentials() {
    let outcomes = exchange(None, []);
    let Outcome::Ok(Value::Description(manifest)) = &outcomes[0] else {
        panic!("expected a provider manifest");
    };
    assert!(manifest.capabilities.search);
    assert!(
        manifest
            .capabilities
            .setup
            .as_ref()
            .unwrap()
            .options
            .is_empty()
    );
    assert_eq!(
        manifest.credential.as_ref().unwrap().fields,
        ["EXA_API_KEY"]
    );
    assert_eq!(manifest.provider_version, env!("CARGO_PKG_VERSION"));
}

#[test]
fn ambient_key_cannot_replace_a_missing_broker_key() {
    let empty = CredentialValues(Default::default());
    assert!(matches!(exchange(Some(&empty), [])[0], Outcome::Error(_)));
}

#[test]
fn broker_session_dispatches_typed_errors_and_stays_available() {
    let mut request = SearchRequest::new("private-query");
    request.max_results = 0;
    let outcomes = exchange(
        Some(&credentials()),
        [
            Operation::Search { request },
            Operation::ProviderConfigure {
                options: [("unknown".into(), "value".into())].into(),
            },
            Operation::SandboxCreate {
                egress: magicmtn_sdk::computer::EgressPolicy::Unrestricted,
                template: "test".into(),
                ttl_seconds: None,
            },
            Operation::Describe,
            Operation::Shutdown,
        ],
    );
    assert!(matches!(outcomes[0], Outcome::Ok(Value::Description(_))));
    for (outcome, code) in outcomes[1..4].iter().zip([
        ErrorCode::InvalidRequest,
        ErrorCode::InvalidRequest,
        ErrorCode::UnsupportedOperation,
    ]) {
        let Outcome::Error(error) = outcome else {
            panic!("expected a provider error")
        };
        assert_eq!(error.code, code);
    }
    assert!(matches!(outcomes[4], Outcome::Ok(Value::Description(_))));
    assert!(matches!(outcomes[5], Outcome::Ok(Value::Done)));
}

#[tokio::test]
#[ignore = "requires the native archive built by ./package.sh"]
async fn sdk_host_installs_native_archive_and_dispatches_search() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let registry = Registry::new(root.path().to_path_buf())?;
    let archive = format!(
        "dist/exa-{}-{}-{}.tar.gz",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    let installed = registry.install(&std::fs::read(archive)?).await?;
    assert_eq!(
        installed.package.protocol_version,
        DIAGNOSTIC_PROTOCOL_VERSION
    );
    assert!(installed.manifest.capabilities.search);
    let key = CredentialRef {
        organization: "example".into(),
        connection: "test".into(),
        provider: "exa".into(),
        reference: "fixture".into(),
    };
    registry.publish_credential(
        registry.begin_credential_update(key.clone())?,
        PreparedCredential {
            version: "1".into(),
            account: "team_test".into(),
            values: Arc::new(credentials()),
            expires_at: None,
        },
    )?;
    let admission = registry.admit_credential(&key, &installed.pin())?;
    let client = registry
        .prepared_client(admission, "test", &Default::default())
        .await?;
    // Exercise the real broker and search dispatcher without contacting Exa.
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
        error.downcast_ref::<ProviderError>().unwrap().code,
        ErrorCode::InvalidRequest
    );
    client.shutdown().await;
    Ok(())
}

#[test]
fn provider_rejects_arguments_without_echoing_them() {
    for args in [
        &["search", "private-query"][..],
        &["--help"],
        &["--version"],
    ] {
        let output = Command::new(EXE)
            .args(args)
            .output()
            .expect("start provider");
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let diagnostic = String::from_utf8(output.stderr).expect("UTF-8 diagnostic");
        assert!(diagnostic.contains("RPC"));
        assert!(!diagnostic.contains("private-query"));
    }
}
