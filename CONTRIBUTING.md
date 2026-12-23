# Contributing to the Exa provider

## Build from source

Use [stable Rust](https://rustup.rs/) with rustfmt, Clippy, and a native linker. Cargo downloads the MagicMtn SDK and provider framework from crates.io at the versions in `Cargo.lock`. If an existing checkout has SDK overrides in `.cargo/config.toml`, move those overrides aside before running locked builds.

Run these commands from the repository root.

```sh
rustup component add rustfmt clippy
cargo build --locked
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

Follow the [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html). MagicMtn’s control plane sends search requests through the SDK. Keep the implementation in the library so the provider process and embedded hosts share the same behavior.

- [src/search.rs](src/search.rs) implements `SearchEngineBackend`. It calls [Exa Search](https://exa.ai/docs/reference/search) with `type: auto`, `numResults`, domain filters, and `contents.highlights: true`. Cover changes to the outgoing request and returned sources in [tests/search.rs](tests/search.rs).
- [src/lib.rs](src/lib.rs) exports `ExaProvider` and the package version. The default `plugin` feature adds the executable.
- [src/main.rs](src/main.rs) starts the SDK’s persistent RPC runner. Cover discovery, dispatch, and shutdown in [tests/rpc.rs](tests/rpc.rs).

Accept a nonblank query and 1–100 results, with 10 by default. Normalize case and internationalized domain names. Check returned URLs at hostname label boundaries, including subdomains. Exclusions take priority. Preserve Exa’s ranking and apply the result limit after filtering.

Join highlights with a blank line and fall back to source text when highlights are empty. Cap each excerpt at 4,000 Unicode characters. A successful search with no matches returns an empty list.

Invalid requests, authentication failures, and exhausted credits return `InvalidRequest`. Transport failures and malformed responses return `UpstreamUnavailable`. Flag transient failures as retryable so the caller can decide whether to retry.

Keep the 10-second connect timeout and 60-second request deadline. Disable redirects and automatic retries. Limit upstream bodies to 2 MiB and serialized search results to 768 KiB. The host applies a separate limit to the full RPC frame. Keep credentials, queries, response bodies, and raw transport errors out of diagnostics.

## Check the provider protocol

The control plane launches the provider and sends newline-delimited JSON over stdin. The native package uses the SDK’s credentialed protocol v4. Send a discovery startup frame to inspect the manifest without credentials or network access.

```sh
cargo run --locked --quiet <<'RPC'
{"id":1,"protocol_version":4,"provider":"exa","credential":null,"verify_account":false}
RPC
```

Expect a single description advertising `search`, setup with no options, and the required `EXA_API_KEY` field. The SDK credential broker supplies the key in the startup frame for an authenticated session. Keep stdout reserved for RPC frames.

The framework calls `ProviderSetup` for configuration and verification. Both read [Exa team information](https://exa.ai/docs/websets/api/teams/get-team-info) with an 8-second timeout and return the team ID so the host can check account continuity across rotations. A search session skips this lookup. The provider dispatches `Operation::Search` to `SearchEngineBackend::search` and returns `Value::Search`.

## Test the native package

On macOS or Linux with Python 3.11 or later, build a native archive and test it with the SDK host.

```sh
./package.sh
cargo test --locked --test rpc native_archive -- --ignored
```

The archive in `dist/` contains the provider executable, a checksum manifest, and the Apache license. The test installs it in a temporary registry, admits a synthetic credential, and checks search dispatch with an invalid query that stops before any HTTP request.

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
