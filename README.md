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

<p align="center"><a href="https://magicmtn.ai/registry">Provider Registry</a> &nbsp;•&nbsp; <a href="#search-options">Search options</a> &nbsp;•&nbsp; <a href="CONTRIBUTING.md">Contributing</a></p>

# Exa provider for MagicMtn

The [Exa](https://exa.ai) provider handles web searches from MagicMtn’s control plane. It returns ranked sources with titles, URLs, and excerpts agents can cite.

## Install

If your registry includes Exa, install the provider with the MagicMtn CLI.

```sh
magic provider install exa
```

For a downloaded provider archive, use `magic provider install --file` with the path to the archive.

## Connect your Exa team

Save an [Exa API key](https://dashboard.exa.ai/api-keys) for your team in a private `credentials.json` file outside your project.

```json
{"EXA_API_KEY":"YOUR_EXA_API_KEY"}
```

Start your local MagicMtn server with `magic server start`. In another terminal, run these commands from the directory containing the credentials file.

```sh
magic provider configure exa --local --secret-file ./credentials.json
magic provider verify exa --local
```

MagicMtn checks the key against [Exa’s team information endpoint](https://exa.ai/docs/websets/api/teams/get-team-info) without running a search. To rotate the key, repeat configuration with a new key for the same team.

## Search options

Searches return up to 10 sources by default. Set the result limit between 1 and 100. Include or exclude domains to narrow the search. Filters match subdomains, and exclusions take priority.

For example, to find Rust documentation without forum discussions, include `rust-lang.org` and exclude `users.rust-lang.org`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development and testing. This provider is licensed under the [Apache License 2.0](LICENSE).
