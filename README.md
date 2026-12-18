# garmin

[![CI](https://github.com/josep-audenis/garmin-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/josep-audenis/garmin-cli/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/garmincli.svg)](https://crates.io/crates/garmincli)
[![MSRV 1.89](https://img.shields.io/badge/rust-1.89%2B-blue.svg)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Your Garmin Connect data in the terminal. Unofficial, not affiliated with Garmin.

```
$ garmin activities list --last 7d
ID           START             SPORT       KM     TIME  AVG HR  LOAD  NAME
10000000002  2026-03-14 08:05  running  12.40  1:08:12     148   131  Long run
10000000001  2026-03-12 18:30  cycling  31.07  1:15:40     129    74  Evening ride

$ garmin health sleep --last 2d
DATE        SCORE  FROM   TO       SLEEP     DEEP    LIGHT      REM    AWAKE
2026-03-13     84  23:10  07:20  7:58:00  1:30:00  4:28:00  2:00:00  0:12:00
2026-03-14     79  23:42  07:05  7:05:00  1:12:00  4:15:00  1:38:00  0:18:00
```

- One program for Linux, macOS and Windows, with nothing else to install.
- It uses Garmin's official Personal API with your own key. It never asks for your Garmin password.
- Your data goes from Garmin to your computer and nowhere else. There is no server and no telemetry.
- It only reads. It cannot change anything in your Garmin account.
- Tables for people; JSON and CSV for scripts.

## Install

**Linux and macOS**

```
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/josep-audenis/garmin-cli/releases/latest/download/garmincli-installer.sh | sh
```

**Windows**, in PowerShell

```
powershell -ExecutionPolicy Bypass -c "irm https://github.com/josep-audenis/garmin-cli/releases/latest/download/garmincli-installer.ps1 | iex"
```

**With Homebrew**, on macOS and Linux, from v0.2

```
brew install josep-audenis/garmin-cli/garmincli
```

**With Scoop**, on Windows

```
scoop bucket add garmin-cli https://github.com/josep-audenis/scoop-garmin-cli
scoop install garmincli
```

**With Rust** 1.89 or later and a C compiler

```
cargo install garmincli
```

The two installer scripts put `garmin` in `~/.cargo/bin` and add that folder to your path, even if you do not have Rust. Open a new terminal afterwards.

You can also download an archive from the [releases page](https://github.com/josep-audenis/garmin-cli/releases). The programs are not signed, so macOS and Windows may warn you about a file that you downloaded with a browser. [SECURITY.md](SECURITY.md#checking-a-download) shows how to check that a download was built from this repository.

> **Mind the hyphen.** The package is `garmincli` and the command is `garmin`. `cargo install garmin-cli` installs [a different project](https://github.com/vicentereig/garmin-cli), which also has a command called `garmin`, so the two conflict if you install both.

### Tab completion

`garmin completion SHELL` prints a script for bash, zsh, fish, PowerShell or elvish. Load it from your shell's startup file:

```
echo 'eval "$(garmin completion bash)"' >> ~/.bashrc
garmin completion fish > ~/.config/fish/completions/garmin.fish
```

In zsh, save the script as `_garmin` in a folder that is on `fpath` before `compinit` runs, for example `~/.zfunc`:

```
mkdir -p ~/.zfunc && garmin completion zsh > ~/.zfunc/_garmin
echo 'fpath=(~/.zfunc $fpath)' >> ~/.zshrc
```

In PowerShell, add `garmin completion powershell | Out-String | Invoke-Expression` to your `$PROFILE`.

## Log in

1. Create a Personal API key on [Garmin's key page](https://connect.garmin.com/app/settings/personalApiToken). Garmin shows it only once, and it expires after the time you choose there.
2. Run `garmin auth login` and paste the key.

The key is saved in your system's credential store: macOS Keychain, Windows Credential Manager or the Secret Service on Linux. Keep it to yourself: Garmin's terms allow only its owner to use it.

On a computer without a credential store, such as many Linux servers, set `GARMIN_PERSONAL_API_KEY`, or save the key in a plain file that only you can read with `garmin auth login --insecure-storage`.

`garmin auth status` shows where the key is. `garmin auth logout` deletes it from your computer. If something does not work, `garmin doctor` checks the key and the settings, and shows the folders it uses, without sending a request to Garmin.

## Use

```
garmin activities list                      # the latest 20
garmin activities list --last 30d --sport running
garmin activities types                     # the names --sport takes
garmin activities list --from 2026-01-01 --to 2026-03-31 --csv > winter.csv
garmin activities get 10000000002
garmin activities download 10000000002 10000000003 --dir fit   # the FIT files

garmin health summary                       # the last 7 days
garmin health sleep --last 90d
garmin health resting-hr --last 1y
garmin health hrv | stress | body-battery | steps
garmin health respiration | spo2 | hydration
garmin health weight --last 1y              # kilograms or pounds
garmin health fitness-age
garmin health heart-rate --date 2026-03-01   # every few minutes
garmin health trends                        # HRV and resting HR against your last two months
garmin profile zones

garmin training summary                     # per sport, the last 28 days
garmin training summary --main-sports       # trail and treadmill runs count as running
garmin training volume --last 1y --by month
garmin training zones | load
garmin training fitness --last 6m           # fitness, fatigue and form from your load
garmin training monotony                    # how alike your training days were, per week
garmin performance bests                    # fastest 1 km, 5 km... in the last year
garmin performance efficiency --last 6m     # meters per heartbeat, run by run
garmin performance vo2max --last 1y

garmin config set units imperial
```

Dates are a period that ends today, such as `--last 7d`, `12w`, `6m` or `1y`, or `--from` and `--to`. Add `--help` to any command to see its options.

`garmin api` sends a request to any address of the Personal API and prints the answer as Garmin sent it:

```
garmin api userprofile-service/userprofile/settings
```

### History on your computer

`garmin sync` keeps your activities, daily summaries, sleep, HRV, weight and VO2 max on your computer, as Garmin sends them. The first run fetches the last 365 days: 20 requests, 12 of them for sleep, plus one per 99 activities. Later runs fetch only the days since, plus the last 7 days again, because watches sync late and activities get edited: about 6 requests.

```
garmin sync                                 # the last 365 days, then what is new
garmin sync --since 2024-01-01              # also older days
garmin store status                         # what is stored, and since when
garmin store clear                          # delete it all
garmin activities list --offline --sport running   # read it, with no request and no key
```

`--offline` works on `activities list`, `training`, `performance bests` and `vo2max`, and `health` except `heart-rate` and `fitness-age`. It reads only what `sync` stored, and says on stderr which of the days you asked for are missing. `--search` ignores case, which Garmin's own search may not.

If Garmin limits requests, `sync` stops and keeps what it fetched. Run it again later to continue. If Garmin refuses one kind of data, `sync` keeps the others and exits with 1. The files are in `~/.local/share/garmin/store` on Linux and macOS, and `%LOCALAPPDATA%\garmin\store` on Windows. If you log in with another Garmin account, run `garmin store clear` first, or the two histories mix. `garmin auth logout` does not delete it.

### In scripts

`--json` and `--csv` print every field. Names include the unit, such as `distance_m`, values are always metric, and a missing value is `null` in JSON and empty in CSV.

```
garmin activities list --last 30d --json | jq 'map(.distance_m // 0) | add / 1000'
```

When the output is piped, the default is tab-separated columns without a header. Those columns may change between versions, so use JSON or CSV in scripts.

| Exit code | Meaning |
| --- | --- |
| 0 | Success, even if there is no data |
| 1 | Something else went wrong, or `garmin doctor` found a problem |
| 2 | Wrong usage |
| 4 | No key, or Garmin rejected it |
| 5 | Garmin is limiting requests |

## Request limits

Garmin limits how many requests you can send, but does not say how many. Some users report about 50 in a day, and blocks that last for days.

So this tool sends as few as it can. A year of resting heart rate is one request, and 90 days of sleep is three. If Garmin blocks you, it stops and tells you when to try again. `--verbose` shows each request.

If you look often, run `garmin sync` once a day and add `--offline` to the commands: that is about 7 requests a day, counting the daily token, however often you look.

## What it cannot show

Garmin's Personal API does not include training readiness, training status, race predictions or the timeline of sleep stages, so this tool cannot show them.

The China region can be selected with `garmin config set region china`, but nobody has tested it yet. If you have an account there, please [say how it goes](https://github.com/josep-audenis/garmin-cli/issues).

The numbers come from Garmin, except the totals and averages of `garmin training`, the bests and efficiency of `garmin performance`, and `garmin health trends`, which this tool picks or computes. [docs/metrics.md](docs/metrics.md) defines each of them. None of them are medical advice.

## Development

You need Rust 1.89 or later and a C compiler.

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The tests never contact Garmin and need no key. Open an issue before making larger changes, and never put real keys or health data in an issue or a pull request. [CONTRIBUTING.md](CONTRIBUTING.md) has the details.

## License

[MIT](LICENSE)
