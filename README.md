# garmin

An unofficial command-line tool for your own Garmin Connect data, built on Garmin's official Personal API. Not affiliated with Garmin.

**Early development: there is nothing to install yet.** The first release will cover signing in, activities, sleep, HRV and daily health. See the [roadmap](docs/roadmap.md).

## What to expect

- One native binary for Linux, macOS and Windows.
- Your own API key, kept on your machine. No Garmin password, no server, no telemetry.
- Read-only: it cannot change your Garmin account.
- Tables for people; JSON and CSV for scripts.

Garmin's Personal API does not include training readiness, training status or race predictions, so this tool cannot show them.

## Not the `garmin-cli` crate

`cargo install garmin-cli` installs [a different project](https://github.com/vicentereig/garmin-cli). It also provides a command called `garmin`, so the two will conflict if you install both.

## Development

You need Rust 1.89 or later.

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Read the [design](docs/design.md) before making larger changes.

## License

[MIT](LICENSE)
