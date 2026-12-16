# Contributing

Thanks for contributing to the Exa provider. Keep changes focused on useful,
portable web search for MagicMtn agents.

## Build from source

Use a Rust toolchain supporting edition 2024. Keep this repository beside a
`provider-sdk` checkout containing `SearchEngineBackend` and the `run_search` provider
runner:

```text
workspace/
├── provider-sdk/
└── provider-exa/
```

From `provider-exa`, configure the SDK paths and build the executable:

```sh
cp .cargo/config.toml.example .cargo/config.toml
cargo build --locked --release
```

The executable is `target/release/magicmtn-provider-exa`. Adjust the paths in
`.cargo/config.toml` for a different checkout layout. This local configuration is
ignored; keep reusable dependency configuration in the example file.

For iteration, `cargo run --locked -- search 'your query'` builds and runs the CLI.
Set `EXA_API_KEY` in the calling environment for searches against Exa.

## Checks

Run these checks before submitting a code change:

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo check --locked --lib --no-default-features
```

The tests use loopback HTTP servers and provider subprocesses. They exercise
request translation, source filtering, response limits, error handling, CLI
behavior, and compatibility with the SDK host. They run without Exa credentials
and make no paid API calls. Use `cargo test --locked <test_name>` for a focused
check. Report live API validation separately from mock tests.

## Code map

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Public provider export and package version |
| `src/search.rs` | Exa requests, authentication, filtering, excerpts, and errors |
| `src/main.rs` | Search CLI and persistent provider entry point |
| `tests/search.rs` | Mock HTTP tests for the search contract and transport |
| `tests/rpc.rs` | CLI, discovery, RPC dispatch, and SDK host tests |
| `.cargo/config.toml.example` | Local SDK dependency overrides |

Use the [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html)
and preserve the library build with default features disabled. Keep provider
behavior in the library so embedded callers and the executable share it.

## Search behavior

The provider maps `SearchRequest` to Exa's
[Search API](https://exa.ai/docs/reference/search) using `type: auto`,
`numResults`, domain filters, and `contents.highlights: true`.

Filter entries are bare hostnames. Matching normalizes case and internationalized
names, respects hostname label boundaries, and includes subdomains. Exclusions
take precedence. Apply the filters to returned URLs before enforcing the result
limit, preserving Exa's ordering.

Result content joins source highlights, with source text as a fallback. Keep it
as source material suitable for citation. Each excerpt is capped at 4,000 Unicode
characters. A successful search with no matches returns an empty list; failures
return typed SDK errors.

## Provider protocol

The executable serves newline-delimited JSON RPC on stdin/stdout when run without
arguments. Its identity is `exa`, protocol version is `1`, and its manifest
advertises `capabilities.search: true`. The shared provider framework handles
discovery, dispatch, and shutdown.

Example search frame:

```json
{"id":1,"protocol_version":1,"provider":"exa","operation":{"name":"search","arguments":{"request":{"query":"Rust async","max_results":5}}}}
```

Search responses use the SDK's `search` value kind. Discovery and shutdown are
independent of credentials and network access. Reserve stdout for RPC frames or
CLI JSON results; CLI diagnostics belong on stderr.

## Transport and errors

The executable uses `https://api.exa.ai/search`. Embedded callers can supply an
HTTPS API root or a loopback HTTP endpoint through `ExaProvider::new`.

| Setting | Value |
| --- | --- |
| Connection timeout | 10 seconds |
| Request deadline | 60 seconds |
| Upstream response limit | 2 MiB |
| Serialized result limit | 768 KiB, within the SDK's 1 MiB RPC frame |
| Automatic retries and redirects | Disabled |

Keep API keys, queries, upstream bodies, and raw transport errors out of
diagnostics. Invalid requests, authentication failures, and exhausted credits
map to `InvalidRequest`. Transport and upstream response failures map to
`UpstreamUnavailable`; transient errors carry retryability information for the
caller. Consult the mapping in `src/search.rs` when changing error behavior.

## Submitting changes

Describe the user-visible behavior and relevant validation in the pull request.
Add focused coverage for changes to filters, response translation, or error
handling. Keep dependency updates deliberate and include `Cargo.lock` when they
change resolution. Exclude credentials, local Cargo configuration, build output,
and generated archives from commits.

Keep the README focused on user value and usage. Put contributor workflows here
and agent-specific instructions in `AGENTS.md`. For a release, keep the package
version, SDK compatibility, license and distribution metadata, and user-facing
installation instructions consistent with the artifacts being published.
