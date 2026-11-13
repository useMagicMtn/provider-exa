<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/logo-dark.svg">
    <img src=".github/assets/logo-light.svg" alt="MagicMtn logo" width="180" height="180">
  </picture>
</p>

# MagicMtn Provider for Exa

Give your agents web search with [Exa](https://exa.ai). Find relevant sources,
read focused excerpts, and cite the original pages through MagicMtn's
`SearchEngineBackend` interface.

- Ranked results with source URLs, titles, and query-relevant excerpts.
- Include or exclude domains to focus research on the sources you choose.
- Use from MagicMtn, the command line, or your own Rust application.

## Get started

Follow the [source build instructions](CONTRIBUTING.md#build-from-source), then
set your [Exa API key](https://exa.ai/docs/reference/search) in the environment
where the provider runs:

```sh
export EXA_API_KEY='your-api-key'
```

Search from the command line:

```sh
./target/release/magicmtn-provider-exa search 'Rust async trait documentation' \
  --max-results 5 \
  --include-domain rust-lang.org \
  --exclude-domain users.rust-lang.org
```

The command prints JSON containing a `results` array. Each result has a `url`,
`title`, and `content` excerpt. Choose 1–100 results (default 10). Repeat either
domain option to add sources; filters include subdomains, and exclusions take
precedence.

Run the executable without arguments to serve search requests through
MagicMtn's provider protocol.

## Use from Rust

`ExaProvider` implements the SDK's `SearchEngineBackend` trait:

```rust
use magicmtn_provider_exa::ExaProvider;
use magicmtn_sdk::{SearchEngineBackend, SearchRequest};

async fn search() -> anyhow::Result<()> {
    let provider = ExaProvider::from_env()?;
    let response = provider.search(&SearchRequest::new("Rust async traits")).await?;
    for source in response.results {
        println!("{} — {}", source.title, source.url);
    }
    Ok(())
}
```

For library embedding, disable default features and use your application's Tokio
runtime. Credentials stay with the provider through `EXA_API_KEY` or the
`ExaProvider::new` constructor.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup, tests, and protocol
details. Coding agents should also read [AGENTS.md](AGENTS.md).
