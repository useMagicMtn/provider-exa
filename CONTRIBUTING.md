# Contributing to the Exa provider

## Build from source

Use [stable Rust](https://rustup.rs/) with rustfmt, Clippy, and a native linker. Cargo downloads the MagicMtn SDK and provider framework from crates.io at the versions in `Cargo.lock`. If an existing checkout has SDK overrides in `.cargo/config.toml`, move those overrides aside before running locked builds.

Run these commands from the repository root.

```sh
rustup component add rustfmt clippy
cargo build --locked
cargo run --locked -- search --help
```

To install and check the standalone command without making a search, run the following commands.

```sh
cargo install --locked --path .
magicmtn-provider-exa search --help
```

## Run checks

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo check --locked --lib --no-default-features
```

The tests use loopback HTTP servers and local subprocesses. They need no Exa account and make no paid requests. Run one suite with `cargo test --locked --test search` or `cargo test --locked --test rpc`.

## Change search behavior

Follow the [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html). Keep the CLI and the Rust library on the same search implementation.

- [src/search.rs](src/search.rs) implements `SearchEngineBackend`. It calls [Exa Search](https://exa.ai/docs/reference/search) with `type: auto`, `numResults`, domain filters, and `contents.highlights: true`. Cover changes to the outgoing request and returned sources in [tests/search.rs](tests/search.rs).
- [src/lib.rs](src/lib.rs) exports `ExaProvider` and the package version. The default `plugin` feature adds the executable.
- [src/main.rs](src/main.rs) parses CLI arguments and hands persistent RPC to the SDK’s `run_search` runner. Cover CLI output, discovery, dispatch, and shutdown in [tests/rpc.rs](tests/rpc.rs).

Accept a nonblank query and 1–100 results, with 10 by default. Normalize case and internationalized domain names. Check returned URLs at hostname label boundaries, including subdomains. Exclusions take priority. Preserve Exa’s ranking and apply the result limit after filtering.

Join highlights with a blank line and fall back to source text when highlights are empty. Cap each excerpt at 4,000 Unicode characters. A successful search with no matches returns an empty list.

Invalid requests, authentication failures, and exhausted credits return `InvalidRequest`. Transport failures and malformed responses return `UpstreamUnavailable`. Flag transient failures as retryable so the caller can decide whether to retry.

Keep the 10-second connect timeout and 60-second request deadline. Disable redirects and automatic retries. Limit upstream bodies to 2 MiB and serialized search results to 768 KiB. The host applies a separate limit to the full RPC frame. Keep credentials, queries, response bodies, and raw transport errors out of diagnostics.

## Check the provider protocol

Start the executable without arguments to serve newline-delimited JSON over stdin and stdout. This protocol v1 exchange checks discovery and shutdown without credentials or network access.

```sh
cargo run --locked --quiet <<'RPC'
{"id":1,"protocol_version":1,"provider":"exa","operation":{"name":"describe"}}
{"id":2,"protocol_version":1,"provider":"exa","operation":{"name":"shutdown"}}
RPC
```

Expect two replies with matching IDs. The first advertises `capabilities.search` and the second returns `done`. Search requests use the `search` operation and return the SDK’s `search` value kind. Send diagnostics to stderr.

## Embed the library

Disable default features on the `magicmtn-provider-exa` dependency to omit the executable. In a Tokio application, pass the key supplied by your host to `ExaProvider::new`. The API root must be a bare HTTPS origin. Loopback HTTP is also accepted for tests.

```rust
use magicmtn_provider_exa::ExaProvider;
use magicmtn_sdk::{SearchEngineBackend, SearchRequest, SearchResponse};

async fn search(api_key: String) -> anyhow::Result<SearchResponse> {
    let provider = ExaProvider::new("https://api.exa.ai/".parse()?, Some(api_key))?;
    let mut request = SearchRequest::new("Rust async traits");
    request.include_domains.push("rust-lang.org".into());
    provider.search(&request).await
}
```

## Test a local SDK change

For work across repositories, place the [Provider SDK](https://github.com/useMagicMtn/provider-sdk) checkout at `../provider-sdk` or adjust the paths in a local copy of the [Cargo example](.cargo/config.toml.example). Apply the overrides to a single test run, then resolve against crates.io again.

```sh
cargo --config .cargo/config.toml.example test
cargo check
```

Review `Cargo.lock` before submitting. Both SDK crates should have registry sources and checksums. Leave temporary path overrides out of the pull request.

## Submit a change

Describe the user-visible behavior and the checks you ran. Add a regression test for a fix. Use synthetic queries and credentials in examples and fixtures. Report any live Exa checks separately from the mock tests. Coding agents should also read [AGENTS.md](AGENTS.md).

For packaging changes, run `cargo package --locked` from a clean checkout. Inspect the source archive in `target/package/` for the [Apache 2.0 license](LICENSE), README, and contributor guide. Keep credentials, local Cargo overrides, and generated artifacts out of the archive.
