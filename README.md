<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/logo-dark.svg">
    <img src=".github/assets/logo-light.svg" alt="MagicMtn logo" width="180" height="180">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/useMagicMtn/provider-exa" alt="Apache 2.0 license"></a>
  <a href="https://github.com/useMagicMtn/provider-exa/actions/workflows/ci.yml"><img src="https://github.com/useMagicMtn/provider-exa/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://app.codecov.io/gh/useMagicMtn/provider-exa"><img src="https://codecov.io/gh/useMagicMtn/provider-exa/branch/main/graph/badge.svg" alt="Code coverage"></a>
</p>

<p align="center"><a href="https://magicmtn.ai/registry">Provider Registry</a> &nbsp;•&nbsp; <a href="#search-from-the-command-line">Search example</a> &nbsp;•&nbsp; <a href="CONTRIBUTING.md">Contributing</a></p>

# Exa provider for MagicMtn

Search the web with [Exa](https://exa.ai) and give your agents ranked sources with titles, URLs, and excerpts they can cite.

## Install

If your registry includes Exa, install the provider with the MagicMtn CLI.

```sh
magic provider install exa
```

For the standalone search command, follow the [CLI installation instructions](CONTRIBUTING.md#build-from-source). To use Exa in your own SDK host, see [Embed the library](CONTRIBUTING.md#embed-the-library).

## Search from the command line

Run the standalone command on a host with an [Exa API key](https://exa.ai/docs/reference/search) configured as `EXA_API_KEY`.

```sh
magicmtn-provider-exa search 'Rust async trait documentation' \
  --max-results 5 \
  --include-domain rust-lang.org \
  --exclude-domain users.rust-lang.org
```

This search returns up to five sources from `rust-lang.org` and its subdomains, excluding the user forum. Each entry in the JSON `results` array has a `url`, `title`, and `content` excerpt.

Choose 1–100 results per search. The default is 10. Repeat either domain option to add more hosts. Exclusions take precedence over inclusions.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development and testing. This provider is licensed under the [Apache License 2.0](LICENSE).
