# Research: Garmin Connect Personal API and existing tools

Checked on 2026-12-12. **Nothing here was tested with a real API key.** Every claim carries its source:

| Tag | Source |
| --- | --- |
| [S] | Garmin's OpenAPI 3.0.1 document, embedded in the JavaScript of the [Swagger page](https://developer.garmin.com/gc-developer-program/personal/swagger-docs/) |
| [D] | Garmin documentation: [Personal API](https://developer.garmin.com/gc-developer-program/personal/personal-api/), [FAQ](https://developer.garmin.com/gc-developer-program/personal/personal-faq/), [overview](https://developer.garmin.com/gc-developer-program/overview/) |
| [T] | Garmin Connect Personal API Supplemental Terms, read from the [strings file](https://connect.garmin.com/web-translations/partner_portal/partner_portal.properties) the key page loads |
| [C] | Source of Garmin's client, [connect-personal-api-python](https://github.com/garmin/connect-personal-api-python) v1.1.0 |
| [R] | Report by a third party. Not confirmed by Garmin |

## 1. The API

### Shape

- 28 endpoints, all `GET`, all read-only [S]. They are listed in [capability-matrix.md](capability-matrix.md).
- Hosts: `https://personal.connectapi.garmin.com` and `https://personal.connectapi.garmin.cn` [S].
- Coverage: activities (JSON and the original file), health, women's health, profile settings [S][D]. The overview lists training, courses and golf only for business tiers [D].
- Pull only. There are no webhooks for the Personal tier [D].
- The spec declares no security scheme and marks few fields as required [S]. Treat every field as optional.

### Authentication

1. The user creates a key at <https://connect.garmin.com/app/settings/personalApiToken>. It is shown once [D].
2. Key lifetime is chosen at creation: 30, 90 or 180 days, or one year. Garmin emails about a week before expiry [D].
3. There is one key at a time. A new key requires deleting the current one [T].
4. `POST /personalapitoken-service/personal-api/personal-api-key/token` with `Authorization: ApiKey <key>` returns the access token [D]. The body is the bare JWT, not JSON [C].
5. Data requests send `Authorization: Bearer <token>` [C].
6. A token lasts 24 hours or until the key expires, whichever is first. There are no refresh tokens: call the endpoint again [D].
7. Deleting the key disables tokens issued from it [D].

### Range limits

| Data | Maximum range per request [S] |
| --- | --- |
| Daily summaries v2 | 1 year |
| Weight, all entries | 364 days |
| Sleep summaries, Body Battery, hydration | 31 days |
| Steps, stress | 28 days |
| HRV summaries, VO2 max, weight range, weight goals, wellness activities | Not stated |
| Activities | No date limit stated. `limit` defaults to 99 per page; no maximum stated |

Third parties measured different windows. [Shape](https://shapecalendar.com/guides/garmin-personal-api) reports 180 days for daily summaries and HRV, 28 for sleep and Body Battery, and 7 for steps and stress. [A Japanese developer](https://note.com/run_programmer/n/n94e1b5a7a950?hl=en) reports 28 for steps and stress, 31 for Body Battery and 32 for sleep [R]. The limits need a live check (V3 below).

### Rate limits

Garmin publishes no numbers. The terms allow it to throttle, delay, reject or suspend requests without notice, and to change limits at any time [T]. What users report [R]:

- **Token endpoint.** [One developer](https://forums.garmin.com/developer/fit-sdk/f/discussion/447927/personal-api-token-endpoint-returns-retryinseconds--1-blocked-how-is-it-lifted-and-what-is-the-limit-window) was blocked for days with `{"count":6589,"limit":100,"retryInSeconds":-1}`. A second user was also blocked, and a new key did not clear it. The window behind `limit: 100` is unknown.
- **Data endpoints.** [One developer](https://forums.garmin.com/developer/fit-sdk/f/discussion/448263/personal-api-request-for-batched-reads-graphql-or-a-multi-metric-daily-endpoint) got HTTP 429 after about 47 requests in a day. The Japanese developer made about 100 sequential requests without one.
- No Garmin employee had answered in either thread.

This is the main engineering constraint. The client must spend as few requests as possible, and must never exchange the key more often than needed.

### Current reliability

Since 4 December 2026, users on servers in Europe, Brazil and Tokyo report HTTP 500 from the token endpoint with valid keys, while the same call works from US regions [R] (same thread as the token block). Whether home connections in Europe are affected is unknown. Check this first (V1).

### The finding that shapes the product

Two endpoints carry most of what the CLI needs:

- **`/usersummary-service/v2/dailysummaries`** returns steps, floors, calories, resting heart rate, intensity minutes, stress, Body Battery, hydration, respiration and pulse ox for up to a year in one request [S].
- **The activity list** returns, per activity, far more than a list view: `hrTimeInZone_1..5`, `powerTimeInZone_1..7`, `activityTrainingLoad`, aerobic and anaerobic training effect, `vO2MaxValue`, `avgGradeAdjustedSpeed`, best times (`fastestSplit_1000`, `_5000`, `_10000`, `_21098`, `_42195` and others) and best power (`maxAvgPower_1` to `_18000` seconds) [S].

So volume, zone distribution, load, personal bests and a power curve can come from the list alone, with no per-activity request and no FIT parsing. A year of data for someone with 300 activities needs about 18 requests: 1 daily summary, 12 sleep, 4 activity pages and at least 1 HRV. Fetching one day at a time would take more than a thousand.

The spec says these fields exist. Whether Garmin fills them for a given device and sport is unverified (V5).

### What the API does not offer

Not in the spec [S], so not on our roadmap:

- Training readiness, training status, load focus, recovery time, race predictions, endurance and hill scores.
- Lactate threshold history (an activity can carry a threshold value).
- Gear, courses, planned workouts, training plans, devices, blood pressure.
- Laps as JSON. The detail endpoint has `splitSummaries`, grouped by type. Individual laps are in the FIT file.
- Activity time series as JSON (heart rate, pace, GPS). These are in the FIT file.
- Sleep stage timeline. Only the time spent in each stage.
- Intraday stress. Only daily values.
- GPX or TCX conversion. The download is the original file in a ZIP.
- Any write.

A forum user confirmed that several of these paths return 404 on the Personal API host [R].

### Data quirks to handle

- Timestamps often have no offset and no `Z`, even when they are UTC. Field names tell them apart: `...GMT` and `...Local` [S].
- Activity times use `yyyy-MM-dd HH:mm:ss` in the list and ISO 8601 in the detail [S].
- The same measure has different names in the list and the detail: `avgPower` and `averagePower`, `averageRunningCadenceInStepsPerMinute` and `averageRunCadence` [S].
- HRV returns 204 with no body when there is no data [S]. Others may return empty bodies; Garmin's client treats any empty body as no data [C].
- `VO2 max` days nest by sport: `generic`, `cycling`, `rowing` [S].
- Intraday series are arrays of arrays whose columns are named by a separate descriptor list. Read the descriptors; do not hard-code positions [S].
- Units are mixed: weight in kilograms in one place and grams in another, depth filters in centimetres, exercise set durations in milliseconds [S].
- Missing authentication returned HTTP 400, not 401, when tested without credentials. An invalid token returned 401. (Tested 2026-12-12.)

## 2. Existing tools

Stars as of 2026-12-12. The list comes from GitHub searches and is not exhaustive.

### Garmin's `gc-personal` (140 stars, Apache-2.0)

Garmin calls it a concrete example of how to query the API, and it is a good one. The source is small, typed and tested. From reading it:

Worth keeping:

- Key lookup order and the `GARMIN_PERSONAL_API_KEY` variable. We use the same name.
- The token cache is bound to the key by a fingerprint, so switching keys cannot reuse a token.
- Downloads are written to a temporary file and then linked into place, so a failure leaves no partial file.
- Requests go to stderr, data to stdout, and it refuses to write a ZIP to a terminal.

Where a better product is possible:

| Area | `gc-personal` today |
| --- | --- |
| Install | Needs Python 3.12 and a package install |
| Startup | 307 ms median for `--version` on the maintainer's machine, against 7 ms for a minimal Rust binary (see [design.md](design.md#http-client)) |
| Output | Raw JSON only. No table, CSV or stable field names |
| Commands | One flat command per endpoint, 26 of them |
| Dates | `YYYY-MM-DD` only. No relative ranges |
| Long ranges | Passed through. The user has to split a 90-day sleep query |
| Pagination | Manual `--start` and `--limit` |
| Filters | 4 of the 30 search options besides paging |
| Errors | Any failure exits 1. No handling for 401, 429 or retries |
| Secrets | Plain-text files. No OS credential store |
| Analysis | None |

### Other command-line tools

| Project | Stars | Language | API | Notes |
| --- | --- | --- | --- | --- |
| [vicentereig/garmin-cli](https://github.com/vicentereig/garmin-cli) | 58 | Rust | Unofficial, SSO login | The closest rival. Owns the `garmin-cli` crate and installs a `garmin` binary. Parquet sync, broad commands. No Windows binary in its last three releases. Several issues about login breakage |
| [bpauli/gccli](https://github.com/bpauli/gccli) | 33 | Go | Unofficial (writes data) | Very broad: uploads, workouts, courses, devices. OS keyring |
| [eddmann/garmin-connect-cli](https://github.com/eddmann/garmin-connect-cli) | 16 | Python | Unofficial, email and password | Good output design: JSONL, TSV, field selection |
| [jjuanrivvera/garminctl](https://github.com/jjuanrivvera/garminctl) | 1 | Go | Unofficial | SQLite store, offline mode, `api` escape hatch |
| [ndedic/garmin-kit](https://github.com/ndedic/garmin-kit) | 1 | TypeScript | **Personal API** | CLI plus MCP server. JSON output. Needs Node |

### Adjacent projects

- Established libraries and databases on the unofficial API: [GarminDB](https://github.com/tcgoetz/GarminDB) (3,373) and [python-garminconnect](https://github.com/cyberjunky/python-garminconnect) (3,319).
- MCP servers are crowded: [Taxuspt/garmin_mcp](https://github.com/Taxuspt/garmin_mcp) has 1,632 stars, and dozens more appeared after the Personal API opened in October 2026. We should not add another. Clean JSON output already serves agents.

### The gap

In these searches I found no standalone native CLI built on the official API and designed for people rather than for an AI client. The unofficial tools offer more data, including writes and training readiness. They pay for it with the user's password or session, and they break when Garmin changes its login.

## 3. Limitations

### Technical

- Request limits are unknown and possibly low (about 50 to 100 a day in the worst report).
- Keys expire after a year at most, and no endpoint reports when. The CLI cannot warn before expiry.
- No documented history depth.
- The API is under two months old. Garmin's own changes may break it.

### Legal

This is a reading of the published text, not legal advice.

- **Key use.** A key may be used only by its owner, with tools they "develop or operate for [their] own use" [T]. Someone running this CLI on their own machine fits that wording. Sharing a key with anyone else does not, so the project must never ask for, receive or proxy one.
- **Commercial use.** The Personal API is not meant for commercial applications serving multiple users [D].
- **Retention.** Neither the Supplemental Terms nor the FAQ mention caching or retention. The text of Garmin's general Terms of Use could not be extracted and still needs to be read by a person.
- **Attribution.** Garmin's [API brand guidelines](https://developer.garmin.com/downloads/brand/Garmin-Developer-API-Brand-Guidelines.pdf) require a Garmin attribution next to displayed data and on derived results. They are written for licensed developers, so it is unclear whether they bind this project. Complying is cheap: tables print "Source: Garmin", and derived metrics say they are derived from Garmin data. Our metrics must not be named as if Garmin made them.
- **Name.** The pages I read do not say whether an unofficial tool may use "Garmin" in its name. The bundled spec and logos are not ours to ship.
- **The spec.** It carries no licence. Do not commit a copy to this repository.
- **FIT parsing.** The [FIT SDK licence](https://github.com/garmin/fit-python-sdk/blob/main/LICENSE.txt) forbids redistributing the SDK or derivatives in a way that puts them under an open-source licence. The `fitparser` crate is MIT, but its message tables are generated from that SDK. Many open-source projects do the same. Decide deliberately before depending on it (roadmap, v0.4).
- **Garmin's client** is Apache-2.0 and this project is MIT. Learning from it is fine. Copying code would require keeping its notices.

### Product

- The official API has less data than the unofficial one. Some users will prefer a tool that shows training readiness.
- Read-only. No uploads, no workout creation.
- Creating a key takes a few manual steps on Garmin's site.
- Derived metrics are estimates. They are not medical or training advice.

## 4. Checks that need a real key

Run these before fixing the data models. Record only status codes, field names and counts, never values.

| ID | Question | How |
| --- | --- | --- |
| V1 | Does the token exchange work from the maintainer's network? | One exchange with `gc-personal refresh-token` |
| V2 | How large is the token? Windows Credential Manager holds 2,560 bytes per entry | Character count |
| V3 | What are the real range limits? | One request at the documented maximum for each range endpoint |
| V4 | What is the largest `limit` for activities? | 99, then 200 |
| V5 | Are zone times, training load, best splits and best power filled in? | One page of activities; count non-null fields by sport |
| V6 | How far back does data go? | Daily summaries for the first year of the account |
| V7 | What does "no data" look like for each endpoint? | A date before the first device |
| V8 | What do a 429's headers and body contain? | Capture if one occurs. Do not provoke it |
| V9 | What is in the download ZIP for FIT, manual and imported activities? | One of each |
| V10 | What do `isPR` and `isParent` look like for multisport activities? | One triathlon or brick, if available |
