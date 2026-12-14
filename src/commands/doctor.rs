//! Checks the setup without sending a request.

use std::{
    env,
    io::{self, Write},
};

use crate::{
    Context,
    api::duration,
    config::{self, Config},
    credentials,
    error::Error,
};

pub fn run(context: &Context, config: Config, config_error: Option<&Error>) -> Result<(), Error> {
    let mut out = io::stdout().lock();
    let mut problems = 0;
    writeln!(out, "garmin {}", env!("CARGO_PKG_VERSION"))?;

    match config_error {
        Some(error) => {
            problems += 1;
            writeln!(out, "Config: problem: {error}")?;
        }
        None => {
            let path = config::path()?;
            let state = if path.exists() {
                ""
            } else {
                ", the defaults: no file yet"
            };
            writeln!(
                out,
                "Config: {} (units {}, region {}{state})",
                path.display(),
                config.units.name(),
                config.region.name(),
            )?;
        }
    }
    let from_variable = if env::var_os("GARMIN_PERSONAL_API_BASE_URL").is_some() {
        ", from GARMIN_PERSONAL_API_BASE_URL"
    } else {
        ""
    };
    writeln!(out, "Garmin host: {}{from_variable}", context.base_url)?;
    writeln!(out, "State folder: {}", context.state_dir.display())?;

    let key = credentials::find(context);
    let store = credentials::check_store(context);
    match &store {
        Ok(()) => writeln!(out, "Key store: works")?,
        Err(error) => writeln!(out, "Key store: does not work: {error}")?,
    }
    match key {
        Ok((key, place)) => {
            writeln!(out, "API key: found in {place}")?;
            match context.client(key) {
                Ok(client) => {
                    let token = client.token_expires_in().map_or_else(
                        || "none, the next command gets one".into(),
                        |seconds| format!("expires in about {}", duration(seconds)),
                    );
                    writeln!(out, "Access token: {token}")?;
                    if let Some(seconds) = client.blocked_for() {
                        problems += 1;
                        let wait = duration(seconds);
                        writeln!(out, "Blocked by Garmin: problem: try again in about {wait}")?;
                    }
                }
                Err(error) => {
                    problems += 1;
                    writeln!(out, "Garmin host: problem: {error}")?;
                }
            }
        }
        // The store line above already says why.
        Err(Error::Store(_)) => {
            problems += 1;
            writeln!(
                out,
                "API key: problem: not found, because the key store does not work"
            )?;
        }
        // A broken store is a problem only when the key is not found anywhere else.
        Err(error) => {
            problems += 1;
            writeln!(out, "API key: problem: {error}")?;
        }
    }

    if problems == 0 {
        writeln!(out, "No problems found. This sent no request to Garmin.")?;
        Ok(())
    } else {
        Err(Error::Problems(problems))
    }
}
