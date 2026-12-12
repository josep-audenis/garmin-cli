# Design

Decisions for the first releases, and where they differ from the original brief. Facts about the API are in [research.md](research.md).

## Differentiation

Wrapping the endpoints is not enough: Garmin already does that, and so do dozens of MCP servers. The project competes on four things.

1. **Official and safe.** A revocable, read-only key instead of a Garmin password. It cannot change the account, and it does not depend on scraping a login page.
2. **Frugal.** Each command picks the endpoint that answers with the fewest requests. `health resting-hr --last 365d` is one request. This is the main technical edge, because the limits are strict and unpublished.
3. **Answers, not payloads.** `training summary`, `training zones` and `performance bests` answer an athlete's question from data already in the activity list.
4. **A proper Unix tool.** One native binary, readable tables, a stable JSON contract, meaningful exit codes, and Windows as a first-class platform.

What we give up: training readiness, training status and every write. The README should say so near the top.

Not planned: an MCP server, AI features, a hosted service, or support for the unofficial API.

## Changes from the brief

| Brief | Decision | Why |
| --- | --- | --- |
| `reqwest` and `tokio` | `ureq`, no async runtime | Parallel requests work against the rate limit. Measurements below |
| `chrono` | `jiff` | Calendar dates, week arithmetic and time zones are the core of this tool. `jiff` handles them with a bundled time zone database on Windows |
| `anyhow` and `thiserror` | `thiserror` only | Exit codes depend on the kind of error, so one error enum is simpler than downcasting |
| `tracing` | A `--verbose` request log | A short-lived, synchronous CLI needs one line per request, not spans |
| `cargo install garmin-cli` | `cargo install garmin` | The `garmin-cli` crate belongs to a similar Rust tool |
| `garmin cache` and `garmin sync` | `garmin store` and `garmin sync` | A cache can be dropped without loss. Synced history is data the user chose to keep |
| `activities download` in phase 2 | Kept in phase 2 (v0.2) | |
| FIT analysis | Deferred to v0.4, behind a licensing decision | Most metrics do not need it |

## Commands

```
garmin auth login | status | logout

garmin activities list      [--sport S] [--last 30d | --from D --to D] [--limit N] [--search TEXT]
garmin activities get       ID
garmin activities download  ID... [--format fit|zip] [-o PATH]          v0.2
garmin activities types                                                 v0.2
garmin activities workouts  ID                                          v0.2

garmin health summary | sleep | hrv | resting-hr | stress | body-battery | steps
garmin health heart-rate | spo2 | respiration | hydration | weight
              | fitness-age | nutrition | cycle                         v0.2

garmin training summary     [--week | --month]                          v0.2
garmin training volume      [--last 12w] [--by week|month]              v0.2
garmin training zones | load                                            v0.2

garmin performance vo2max | bests                                       v0.2
garmin performance efficiency | fitness                                 v0.4

garmin profile zones                                                    v0.2
garmin api PATH [-q key=value]
garmin config list | get | set
garmin completion SHELL                                                 v0.2
garmin doctor                                                           v0.2
garmin sync | store status | store clear                                v0.3
garmin dashboard                                                        v0.5
```

`garmin api` works like `gh api`: it sends an authenticated `GET` and prints the response untouched. It covers endpoints we have not modelled and gives users a way around our bugs.

### Conventions

- Dates: `--last 7d`, `12w`, `6m`, `1y`, or `--from` and `--to`. Ranges include both ends and today. `--date` means one day.
- Global flags: `--json`, `--csv`, `--plain`, `--units metric|imperial`, `--verbose`, `--no-color`.
- Data goes to stdout. Everything else goes to stderr.
- A table is the default on a terminal. When piped, the default is `--plain`: tab-separated, no header, no colour, as `gh` does.
- `NO_COLOR` is respected. Nothing prompts when stdin is not a terminal.
- "No data" is a success: an empty result, exit 0, and a note on stderr.

| Exit code | Meaning |
| --- | --- |
| 0 | Success, including no data |
| 1 | Any other failure |
| 2 | Invalid usage (clap's default) |
| 4 | Not authenticated, or the key was rejected (same as `gh`) |
| 5 | Rate limited. The message says when to try again, if known |

### JSON contract

- `--json` prints our fields, not Garmin's. Names are `snake_case` and include the unit: `distance_m`, `duration_s`, `avg_hr_bpm`.
- Values are always metric and unrounded. `--units` affects tables only.
- Missing values are `null`, never zero and never omitted.
- Lists are top-level arrays. Timestamps are RFC 3339 with an offset when the offset is known.
- Within a major version, fields are added but not renamed or removed. Snapshot tests enforce this.
- Raw responses are available through `garmin api`.

## Architecture

One crate. Split it when a second consumer exists.

```
src/
  main.rs          parse, run, map errors to exit codes
  cli.rs           clap definitions
  commands/        one file per command group: fetch, convert, print
  api/
    mod.rs         Client: request, token handling, retry policy
    auth.rs        key exchange, token cache
    endpoints.rs   one function per endpoint, including range splitting and paging
    models.rs      serde types for Garmin responses
    error.rs
  credentials.rs   environment, keyring, file
  dates.rs         range parsing and splitting
  output.rs        table, plain, CSV, JSON
  units.rs
  config.rs
```

Later: `store.rs` (v0.3), `analytics/` (v0.2, pure functions only), `tui/` (v0.5).

Rules:

- `api/` imports nothing from the rest of the crate. That keeps it ready to become a library without paying for one now.
- `api/models.rs` describes what Garmin sends. Every field is an `Option`. Output types are separate structs in `commands/`, because they are our public contract and Garmin's names are not.
- Only model fields we use.
- `analytics/` takes slices and returns values. No I/O, no clock.
- No trait for the HTTP client. Tests point the real client at a local server.

### Request planning

`endpoints.rs` owns the limits:

- A range longer than the endpoint's maximum is split into the fewest windows.
- `activities list` pages until `--limit` or the end of the range.
- If a command needs more than 20 requests, it prints the count to stderr before starting.
- Requests are sequential.

### Errors and retries

| Response | Action |
| --- | --- |
| Network error, 502, 503, 504 | Up to 2 retries on data requests, with backoff |
| 401 on data | Exchange the key once, then retry once |
| 401 on exchange | Stop. The key is invalid, expired or deleted. Exit 4 |
| 429 with a wait of 60 seconds or less | Wait once, then retry |
| 429 otherwise | Stop. Exit 5 |
| Any failure on the token endpoint | No automatic retry |
| 204 or an empty body | No data |

After a 429 or a block on the token endpoint, the CLI records a "do not call before" time, at least one hour ahead. Later runs fail locally until then. Without this, a script in a loop would extend the block.

## Dependencies

Versions checked on crates.io on 2026-12-12. MSRV is 1.89, which the standard library's `File::lock` and `rusqlite` both need.

| Crate | For | Notes |
| --- | --- | --- |
| `clap` 4.6 | Arguments | `derive`, `env` |
| `ureq` 3.6 | HTTP | rustls, gzip |
| `serde` 1, `serde_json` 1 | JSON | |
| `jiff` 1.1 | Dates | |
| `keyring` 4.2 | OS credential stores | Default features: Keychain, Credential Manager, Secret Service |
| `rpassword` 7.5 | Hidden key prompt | |
| `comfy-table` 8 | Tables | `default-features = false` if width detection works without it |
| `csv` 1.4 | CSV | Quoting is easy to get wrong by hand |
| `toml` 1 | Config file | |
| `etcetera` 0.11 | Config and data folders | |
| `thiserror` 2 | Errors | |
| `base64`, `sha2` | Token expiry, key fingerprint | |
| `clap_complete` | Completions | v0.2 |
| `zip` 9 | Extracting FIT files | v0.2. Only the `deflate` feature |
| `rusqlite` 0.44 | Local store | v0.3. `bundled` |
| `ratatui` 0.30 | Dashboard | v0.5 |

Development: `assert_cmd`, `insta`, `httpmock`, `tempfile`.

Considered and rejected: `progenitor` and `typify` generate code from OpenAPI, but 112 schemas is far more than we need, the spec has no licence, and generated types would not handle its quirks. `arrow` and `parquet` are too heavy for a CLI; DuckDB reads our CSV and JSON.

### HTTP client

Measured with two minimal programs: clap, serde_json and one GET. Release profile with fat LTO, one codegen unit and stripped symbols, on the maintainer's Windows 11 machine.

| | `ureq` | `reqwest` and `tokio` |
| --- | --- | --- |
| Binary | 3.4 MiB | 4.2 MiB |
| Crates linked | 54 | 122 |
| Clean release build | 94 s | 218 s |
| `--version`, median of 55 runs | 7.4 ms | 9.6 ms |

The startup difference is small. The case for `ureq` is simpler code, half the supply chain and faster builds. Concurrency is what `tokio` would buy, and with these rate limits we do not want it.

## Authentication and security

### Key sources, in order

1. `GARMIN_PERSONAL_API_KEY`, the name Garmin's own client uses.
2. The OS credential store, written by `auth login`.
3. A file readable only by the user, if they chose `auth login --insecure-storage`.

There is no `--api-key` flag, because it would leak the key into shell history and the process list. For scripts: `garmin auth login --with-key < key.txt`.

If no credential store is available, as on many Linux servers, `auth login` stops and explains the choices. It does not fall back to a file silently.

### Login

1. Print the key page's URL and the steps, and offer to open it.
2. Read the key from a hidden prompt.
3. Exchange it. Store it only if that works.
4. Read the profile settings once, for a greeting and the default units.

`auth logout` deletes the key, the token and the file. It cannot delete the key on Garmin's side, so it prints the URL where the user can.

`auth status` reports where the key comes from and when the token expires, without a request. `--check` makes one.

### Token cache

The token is kept in a file in the user's data folder: mode `0600` on Unix, the profile folder's permissions on Windows. It is not in the credential store for three reasons. It may not fit (Windows allows 2,560 bytes), each read can trigger a prompt on macOS, and a valid token lets most runs skip the credential store.

It grants read access to all the user's data for up to 24 hours. Garmin's client makes the same trade-off. Document it in `SECURITY.md`.

- The cache records which key source produced it. For an environment key, it stores a SHA-256 fingerprint.
- The token is renewed when under 5 minutes remain. Expiry comes from the JWT `exp` claim, read but not verified.
- A file lock covers the exchange, so parallel runs cause one exchange instead of several.

### Rules

- Credentials are sent only to the two Garmin hosts. An override for tests accepts only loopback addresses.
- Redirects are not followed.
- Keys and tokens live in a type that has no `Display` and prints `[redacted]` for `Debug`.
- Errors from the token endpoint never include the response body, because on success the body is the token.
- `--verbose` logs method, path, status and duration. Never headers or bodies. Paths contain dates and activity IDs, so the documentation warns about pasting logs.
- Response bodies have a size limit.
- No telemetry and no update check.

### Threats

| Threat | Mitigation |
| --- | --- |
| Key in logs, history or a bug report | Redacted type, no key flag, no bodies in errors |
| Another local user reads the token | File mode. Other programs running as the same user are out of scope |
| Key sent to a wrong host | Fixed hosts, no redirects, TLS |
| Malicious dependency | Few dependencies, `cargo-deny`, committed lock file |
| Tampered release | Checksums and GitHub build attestations |
| Health data committed as a test fixture | Synthetic fixtures only, checked in review |

## Testing

| Layer | What | How |
| --- | --- | --- |
| Unit | Date parsing and splitting, units, analytics | Plain `#[test]` |
| HTTP | Auth lifecycle, 401, 429, 204, paging, malformed JSON | `httpmock` and the real client |
| CLI | Output, exit codes, stdout and stderr | `assert_cmd` and `insta`, against the mock server |
| Live | The real API | `#[ignore]`, run by hand with a key in the environment. At most 10 requests |

Cases that must exist:

- Leap days, year boundaries, ISO weeks and daylight saving changes.
- Two parallel processes cause one token exchange.
- A cached token from one key is never used with another.
- A seeded key and token never appear in any output, including `--verbose` and errors.
- Every model parses `{}`.

Tests set a fixed "today" through an environment variable that only debug builds read. Fixtures are written by hand with invented values.

CI runs on Linux, macOS and Windows: `cargo fmt --check`, `clippy -D warnings`, tests, the MSRV build and `cargo-deny`.

Garmin can change the spec without notice. A small script can extract the endpoints and field names we use and compare them with a committed list. Add it when the first change catches us out.

## Distribution

| Channel | How | When |
| --- | --- | --- |
| GitHub Releases | `cargo-dist` 0.34: Linux x64 and ARM, macOS x64 and ARM, Windows x64 | v0.1 |
| Shell and PowerShell installers | `cargo-dist` | v0.1 |
| crates.io | Trusted publishing | v0.1 |
| Homebrew tap | `cargo-dist` | v0.2 |
| Scoop | `cargo-dist` does not list it as supported, so our own bucket with `autoupdate` | v0.2 |
| homebrew-core, winget, AUR | On demand | v1.0 |

Signing is the one conflict with the zero-cost goal. Apple notarization needs a paid developer account, and Windows certificates cost money too. Ship unsigned, document it, and steer macOS users to Homebrew.

## Name

Decided on 2026-12-12: the command and the package are both `garmin`. The repository stays `garmin-cli`.

| Where | Name |
| --- | --- |
| Command, config folder, credential store entry | `garmin` |
| crates.io, Homebrew, Scoop | `garmin` (free in all three on 2026-12-12) |
| GitHub repository | `garmin-cli` |

Accepted trade-offs:

- **Trademark.** A package called `garmin` can look official. The README, the crate description and `--help` must say "unofficial, not affiliated with Garmin". If Garmin objects, we rename.
- **Same command as another tool.** [vicentereig/garmin-cli](https://github.com/vicentereig/garmin-cli) also installs a `garmin` binary. The README must warn people who have both.
- **Wrong crate.** `cargo install garmin-cli` installs that other tool. Our install instructions must always say `cargo install garmin`.

The crate name is not reserved until the first publish.
