# Roadmap

Each step is one or a few pull requests and leaves the tool working. Later releases are less certain than earlier ones.

## Before any code

1. **Run the live checks** V1 to V7 in [research.md](research.md#4-checks-that-need-a-real-key) with the maintainer's key. V1 comes first: if the token endpoint fails from Europe, everything else waits.
2. **Read Garmin's general [Terms of Use](https://www.garmin.com/en-US/legal/terms-of-use/)** for rules on automated access and data retention.

If V5 shows that zone times, load and best splits are mostly empty, the v0.2 analytics need a new plan.

## v0.1: authentication and core reads (the MVP)

| Step | Result |
| --- | --- |
| 1. Skeleton | `--help`, `--version`, lints, CI on three systems |
| 2. API client | Key exchange, token cache, error and retry policy, tested against a mock server |
| 3. `auth` | `login`, `status`, `logout`, with the OS credential store |
| 4. `api` | Raw `GET`. The first command that returns real data |
| 5. Dates and output | `--last`, `--from`, `--to`; table, plain, CSV and JSON |
| 6. `activities list`, `get` | Filters and paging |
| 7. `health` | `summary`, `sleep`, `hrv`, `resting-hr`, `stress`, `body-battery`, `steps` |
| 8. `config` | Units and region |
| 9. Release | README, `SECURITY.md`, binaries, crates.io |

### The MVP is done when

A new user can:

1. Install one binary on Linux, macOS or Windows, with no runtime.
2. Go from install to seeing their activities in under five minutes, including creating the key.
3. Run `garmin activities list --last 30d` and `garmin health sleep --last 90d` without knowing about pages or range limits.
4. Pipe any data command to `jq`, or redirect it to a CSV file that opens correctly in a spreadsheet.
5. Understand what to do when the key is wrong, has expired, or is rate limited.

And these hold, each checked by a test or a recorded measurement:

| Criterion | Target |
| --- | --- |
| `--version`, median on the maintainer's machine | 15 ms or less |
| Release binary | 8 MB or less |
| Requests for `health resting-hr --last 365d` | 1, plus at most 1 token exchange |
| Token exchanges | 1 per 24 hours of normal use |
| Secrets in output | None, with a seeded key and token and `--verbose` |
| Exit codes 0, 1, 2, 4 and 5 | Each has a test |
| JSON output | Snapshot test for every data command |
| Live run | Every v0.1 command run once against the maintainer's account |

Not in the MVP: downloads, training and performance commands, local storage, completions, a dashboard, GPX or TCX.

## v0.2: full coverage and training answers

The release worth announcing, because it answers questions Garmin's client does not.

1. `training summary`, `volume`, `zones`, `load`.
2. `performance bests`, `vo2max`.
3. `activities download`, with FIT extraction and no overwriting by default.
4. The remaining health commands and `profile zones`.
5. Completions, `doctor`, Homebrew tap, Scoop bucket.
6. `docs/metrics.md`, with a definition for each derived number.

This moves simple training totals ahead of the original plan, which had all analytics in v0.4. They need only the activity list, and they are the reason to install the tool.

## v0.3: local history

1. A SQLite store, created only by `sync`. Other commands never touch it.
2. Incremental sync that resumes after an interruption or a rate limit.
3. `--offline` for data commands.
4. `store status` and `store clear`.

Questions to settle then:

- Store raw JSON by endpoint and date, with views on top, or typed tables? Raw JSON survives new fields without fetching again, which matters with these limits.
- How many recent days to fetch again? Devices sync late and people edit activities.
- How to notice deleted activities.

## v0.4: endurance analytics

1. Fitness and fatigue model, monotony and strain, efficiency trends, recovery trends.
2. A decision on FIT parsing: use `fitparser`, write a small decoder, or leave it out. It depends on the licence question in [research.md](research.md#legal).
3. If FIT is in: laps, heart rate drift and aerobic decoupling.

Every metric needs a cited primary source before it is implemented.

## v0.5: dashboard

`garmin dashboard`, with Ratatui, reading from the local store. Nothing in it should be missing from the normal commands.

## v1.0

The JSON contract is frozen, the documentation is complete, and the tool has been through a key expiry, a rate limit and a Garmin API change in real use.

## Risks

| Risk | Likelihood | Response |
| --- | --- | --- |
| Rate limits are too low for a year of history | Medium | Resumable sync, few requests, plain messages |
| Token endpoint fails in Europe | Unknown, reported now | V1 before writing code |
| Garmin changes or closes the API | Medium | Optional fields everywhere, and the `api` command |
| The closest rival adopts the Personal API | Medium | Ship v0.2 soon. Compete on answers and frugality, not coverage |
| Garmin objects to the name | Low to medium | Say "unofficial" everywhere, and rename if asked. See [design.md](design.md#name) |
| List fields are empty for many devices | Unknown | V5 before planning v0.2 |
