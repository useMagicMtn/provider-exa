# Agent instructions

Read [CONTRIBUTING.md](CONTRIBUTING.md) for setup, architecture, protocol details,
and validation. This package implements MagicMtn's `SearchEngineBackend` using
Exa and exposes a Rust library, search CLI, and persistent RPC executable.

## Development

- Use the [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html).
- Keep search behavior in `src/search.rs`; `src/main.rs` handles CLI and RPC setup.
- Use the SDK types and shared framework runner for the provider contract.
- Preserve library use with `--no-default-features`.
- Keep `.cargo/config.toml`, credentials, `target/`, and `dist/` out of commits.

For code changes, run:

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo check --locked --lib --no-default-features
```

Use mock HTTP and subprocess tests for routine validation. Report live Exa calls
separately. For documentation-only changes, verify examples, paths, and commands
against the implementation.

## Compatibility

- Preserve provider identity `exa`, the `search` capability, and the SDK protocol.
- Keep discovery independent of credentials and network access.
- Reserve stdout for RPC frames or CLI JSON; send diagnostics to stderr.
- Keep credentials on the provider host and sanitize transport errors. Never log
  API keys, queries, or upstream response bodies.
- Preserve HTTPS validation, disabled redirects and automatic retries, request
  deadlines, and response bounds that fit within the SDK's RPC frame.
- Enforce domain filters at hostname label boundaries, including subdomains,
  with exclusions taking precedence. Preserve ranking and the result limit.
- Return source excerpts and typed errors. An empty successful result means
  the search completed with no matches.

## Documentation

Keep `README.md` concise and focused on what users can do. Put setup, testing,
protocol, and release details in `CONTRIBUTING.md`. Keep instructions grounded in
the implemented commands and public interfaces. Write feature copy in the present
tense and omit availability caveats such as "not enabled yet" or "not connected yet".
