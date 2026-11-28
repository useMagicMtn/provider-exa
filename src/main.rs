use anyhow::Result;
use clap::{Parser, Subcommand};
use magicmtn_provider_exa::{ExaProvider, VERSION};
use magicmtn_sdk::{SearchEngineBackend, SearchRequest};

#[derive(Parser)]
#[command(version, about = "Exa search provider for MagicMtn")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Search the web and print ranked sources as JSON
    Search {
        query: String,
        #[arg(long, default_value_t = 10)]
        max_results: u32,
        #[arg(long)]
        include_domain: Vec<String>,
        #[arg(long)]
        exclude_domain: Vec<String>,
    },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let provider = ExaProvider::from_env()?;
    match cli.command {
        None => magicmtn_provider_framework::run_search("exa", VERSION, provider).await,
        Some(Command::Search {
            query,
            max_results,
            include_domain,
            exclude_domain,
        }) => {
            let response = provider
                .search(&SearchRequest {
                    max_results,
                    include_domains: include_domain,
                    exclude_domains: exclude_domain,
                    ..SearchRequest::new(query)
                })
                .await?;
            println!("{}", serde_json::to_string_pretty(&response)?);
            Ok(())
        }
    }
}
