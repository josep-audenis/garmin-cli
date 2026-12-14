# Security

## Report a problem

Report security problems in private through [GitHub's form](https://github.com/josep-audenis/garmin-cli/security/advisories/new), not in a public issue. Never include your API key, an access token or real health data.

Only the latest release gets fixes.

If your key may have leaked, delete it on [Garmin's key page](https://connect.garmin.com/app/settings/personalApiToken). That also disables the access tokens made from it.

## What is stored on your computer

| What | Where | Protection |
| --- | --- | --- |
| API key | The system's credential store | The system's own |
| API key, only with `--insecure-storage` | A file in the state folder | None beyond the file's permissions |
| Access token | `state.json` in the state folder | None beyond the file's permissions |
| Settings | `config.json` in the config folder | No secrets in it |
| Your Garmin data, only after `garmin sync` | JSON files in `store` in the data folder | None beyond the files' permissions |

On Linux and macOS, the state folder is `~/.local/state/garmin`, the config folder is `~/.config/garmin`, the data folder is `~/.local/share/garmin`, and only your user can read the files. On Windows, the state and data folders are `%LOCALAPPDATA%\garmin` and the config folder is `%APPDATA%\garmin`, with the permissions of your user profile.

The synced data is your health and training history, as Garmin sends it, with Garmin's list of activity types. It stays until you delete it with `garmin store clear`; `garmin auth logout` does not delete it. Only `garmin sync` writes it, and only commands run with `--offline` read it.

**The access token can read all your Garmin data for up to 24 hours.** It is in a file because it may not fit in the credential store. Any program that runs as your user can read it. `garmin auth logout` deletes the token and the key from your computer.

## What is sent

- Your key and token go only to Garmin's Personal API: `personal.connectapi.garmin.com`, or `personal.connectapi.garmin.cn` if you choose the China region. Redirects are not followed.
- There is no telemetry, no update check and no server of ours.
- With `--offline`, a command sends nothing and does not read your key.
- Keys and tokens never appear in output or errors. `--verbose` prints paths, which contain dates and activity IDs, so read a log before you share it.
- `garmin api` and the data commands print your health data. Be careful where you paste it.

## Checking a download

Releases are built by GitHub Actions from this repository. With [GitHub's command-line tool](https://cli.github.com), check a downloaded archive like this:

```
gh attestation verify FILE --repo josep-audenis/garmin-cli
```

Each archive also has a `.sha256` file. The programs are not signed with an Apple or Microsoft certificate.
