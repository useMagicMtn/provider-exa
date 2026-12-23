use std::sync::Arc;

use anyhow::{Result, bail, ensure};
use magicmtn_provider_exa::{ExaProvider, VERSION};
use magicmtn_provider_framework::run_credentialed_with_setup;
use magicmtn_sdk::plugin::{Capabilities, CredentialSpec, Operation, Value};
use magicmtn_sdk::provider_setup::SetupSpec;
use magicmtn_sdk::{BoxFuture, SearchEngineBackend};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    ensure!(
        std::env::args_os().nth(1).is_none(),
        "Exa accepts only RPC requests from a MagicMtn host"
    );
    run_credentialed_with_setup(
        "exa",
        VERSION,
        Capabilities::search(),
        CredentialSpec {
            fields: vec!["EXA_API_KEY".into()],
        },
        SetupSpec {
            options: Default::default(),
        },
        |credential| async move {
            let provider = Arc::new(ExaProvider::from_credential(&credential)?);
            let backend = Arc::clone(&provider);
            let dispatch = move |operation| -> BoxFuture<'static, Value> {
                let provider = Arc::clone(&provider);
                Box::pin(async move {
                    match operation {
                        Operation::Search { request } => {
                            provider.search(&request).await.map(Value::Search)
                        }
                        _ => bail!("unsupported Exa operation"),
                    }
                })
            };
            Ok((backend, dispatch))
        },
    )
    .await
}
