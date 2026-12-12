# Project instructions

An unofficial, open-source command-line tool for Garmin Connect, written in Rust. Think `gh` for an athlete's own Garmin data: fast, scriptable and useful, not a thin API wrapper.

**Status:** planning. There is no code yet.

**Name:** the command and the crate are `garmin`; the repository is `garmin-cli`. The `garmin-cli` crate is someone else's tool, so never tell users to install it. User-facing text says "unofficial, not affiliated with Garmin".

## Read first

- `docs/design.md`: commands, architecture, dependencies, security. Follow it, or change it in the same pull request.
- `docs/capability-matrix.md`: what the API can do, and which endpoint each command uses.
- `docs/research.md`: API facts with sources, limitations, and checks still to run.
- `docs/roadmap.md`: what to build next, and when the MVP is done.

## Hard rules

1. **Official API only.** Use the 28 endpoints in the capability matrix, on Garmin's two Personal API hosts. Never invent an endpoint or a field. If the spec does not list it, it does not exist for us.
2. **No secrets or real data in the repository.** No keys, tokens or personal health data, including in fixtures, snapshots, commits and issues. Invent the values.
3. **Never print a key or token.** Not in errors, logs or `--verbose`. Never show a response body from the token endpoint: on success, it is the token.
4. **No backend, telemetry or shared credentials.** Data goes from Garmin to the user's machine.
5. **Never call the real API from automated tests.** Live tests are `#[ignore]` and run by hand.
6. **Do not commit Garmin's OpenAPI document, logos or SDK files.** They are not licensed to us.
7. **Derived metrics are ours.** Give each a definition, a primary source and its limits in `docs/metrics.md`. Never present one as a Garmin metric, and never make medical claims.

## Spend requests carefully

Garmin's limits are unpublished and may be as low as 50 to 100 requests a day. A block on the token endpoint can last for days.

- Choose the endpoint that answers with the fewest requests. Daily summaries v2 covers a year in one call.
- Send requests one at a time.
- Never retry the token endpoint automatically.
- Before adding a request to a command, check whether the activity list already has the field.

## Code

- Synchronous Rust, edition 2024, MSRV 1.89. No async runtime.
- `src/api/` imports nothing from the rest of the crate.
- Fields in API models are `Option`. Model only what we use.
- `--json` output is a public contract: `snake_case` names with units, metric values, `null` for missing. Adding a field is fine. Renaming or removing one is a breaking change.
- Data to stdout, everything else to stderr. "No data" is a success.
- No `unwrap` or `expect` outside tests, unless a comment says why it cannot fail.
- Before adding a dependency, check whether the standard library or an existing one will do. Explain new ones in the pull request.
- No traits, options or layers for future needs.

## Tests

Every behaviour change comes with a test. Bug fixes start with a failing one. Run before finishing:

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Working style

- Small commits, each doing one thing.
- Say what was verified and what was not. A field in the spec is not proof that Garmin fills it.
- Question the plan when evidence contradicts it, and update the document that was wrong.
