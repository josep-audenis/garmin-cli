# Contributing

Thanks for helping. Bug reports, tests on new devices and regions, and fixes are all welcome.

## Before you start

- Open an issue before a larger change, so we can agree on it before you spend time.
- This tool uses only Garmin's official Personal API. A feature that needs another endpoint, or a field Garmin's specification does not list, cannot be added.
- Garmin limits requests and does not say how many. A change that sends more requests needs a good reason.

## Never share secrets or real data

Never put an API key, an access token or your real health data in an issue, a pull request, a test fixture or a commit. Invent the values. `--verbose` output never shows a key or token, but check it for personal data before you paste it.

Report security problems in private, as [SECURITY.md](SECURITY.md) describes.

## Build and test

You need Rust 1.89 or later and a C compiler.

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests never contact Garmin and need no key. Tests that call the real API are marked `#[ignore]` and run only by hand.

## Pull requests

- Keep each pull request to one change, in small commits.
- Every change of behaviour comes with a test. A bug fix starts with a test that fails without it.
- The `--json` output is a public contract. Adding a field is fine. Renaming or removing one is a breaking change.
- Explain any new dependency in the pull request.
- A metric that this tool computes, rather than takes from Garmin, needs a definition, a source and its limits in [docs/metrics.md](docs/metrics.md). It must never be presented as Garmin's, or as medical advice.
- Add a line to [CHANGELOG.md](CHANGELOG.md) for anything a user would notice.

By contributing, you agree that your work is released under the [MIT license](LICENSE).
