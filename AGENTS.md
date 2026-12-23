# Agent guide for the Exa provider

Read [CONTRIBUTING.md](CONTRIBUTING.md) for setup, search semantics, and the RPC smoke test. Follow the [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html).

## Where to make changes

- Keep request validation, HTTP transport, filtering, and response mapping in `src/search.rs`. Test them with the loopback server in `tests/search.rs`.
- Keep public exports in `src/lib.rs`. Preserve library builds with default features disabled.
- Keep CLI parsing and the SDK’s `run_search` entry point in `src/main.rs`. Test the executable and SDK host in `tests/rpc.rs`.

## Compatibility and privacy

- Preserve the provider ID `exa`, the `search` capability, and the SDK protocol. Discovery and shutdown must work without credentials or network access.
- Reserve stdout for RPC frames or CLI JSON. Send diagnostics to stderr. Never log keys, queries, upstream bodies, or raw transport errors.
- Keep credentials on the provider host. Use the MagicMtn credential broker and `ProviderSetup` for account configuration. Separate secrets from nonsecret options and preserve account identity when rotating keys.
- Require HTTPS except for loopback HTTP tests. Keep redirects and automatic retries disabled. Preserve connection and request deadlines, response size bounds, and the excerpt limit.
- Match hostnames and subdomains at label boundaries. Apply exclusions before limiting ranked results. Return source excerpts and typed errors. Only a successful search with no matches returns an empty list.

## Validation

Run all four checks after code or dependency changes.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo check --locked --lib --no-default-features
```

Use mock HTTP and subprocess tests for routine validation. Report live Exa calls separately. For documentation changes, verify commands, examples, links, and paths against the implementation.

## Repository conventions

- Keep the README focused on users. Put builds, Rust integration, protocol details, tests, and packaging in [CONTRIBUTING.md](CONTRIBUTING.md). Use present tense and one source line per Markdown paragraph or list item.
- Use fictional examples. Keep customer identifiers and credentials out of code, docs, fixtures, and review text.
- Keep local Cargo overrides, `target/`, and `dist/` out of commits. Preserve the registry sources in `Cargo.lock` when testing a local SDK.
- Use Jujutsu (`jj`) for version control. Leave changes uncommitted and unpublished unless asked.
