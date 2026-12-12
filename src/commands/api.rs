use std::io::{self, IsTerminal, Write};

use crate::{api::Client, error::Error};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Path on Garmin's host, such as userprofile-service/userprofile/settings
    #[arg(value_parser = parse_path)]
    path: String,
    /// Query parameter. Repeat it to send more than one
    #[arg(short, long, value_name = "NAME=VALUE", value_parser = parse_query)]
    query: Vec<(String, String)>,
}

pub fn run(client: &Client, args: &Args) -> Result<(), Error> {
    let body = client.get(&args.path, &args.query)?;
    if body.is_empty() {
        eprintln!("No data.");
        return Ok(());
    }
    let mut out = io::stdout().lock();
    let terminal = out.is_terminal();
    if terminal && str::from_utf8(&body).is_err() {
        return Err(Error::BinaryToTerminal);
    }
    out.write_all(&body)?;
    if terminal {
        out.write_all(b"\n")?;
    }
    Ok(out.flush()?)
}

/// The leading slash is optional because Git Bash on Windows turns `/a/b` into a Windows path.
fn parse_path(text: &str) -> Result<String, &'static str> {
    let path = text.trim_start_matches('/');
    let valid = |b: u8| b.is_ascii_graphic() && !b":\\#".contains(&b);
    if path.is_empty() || !path.bytes().all(valid) {
        return Err(
            "expected a path on Garmin's host, without https:// (in Git Bash, leave out the first slash)",
        );
    }
    Ok(format!("/{path}"))
}

fn parse_query(text: &str) -> Result<(String, String), &'static str> {
    match text.split_once('=') {
        Some((name, value)) if !name.is_empty() => Ok((name.into(), value.into())),
        _ => Err("expected NAME=VALUE"),
    }
}
