mod api;
mod cli;
mod commands;
mod error;

use std::{
    env::{self, VarError},
    path::PathBuf,
    process::ExitCode,
};

use clap::Parser;
use etcetera::BaseStrategy;

use api::{Client, Secret};
use cli::{Cli, Command};
use error::Error;

fn main() -> ExitCode {
    let Err(error) = run(&Cli::parse()) else {
        return ExitCode::SUCCESS;
    };
    let code = error.exit_code();
    if code != 0 {
        eprintln!("error: {error}");
    }
    code.into()
}

fn run(cli: &Cli) -> Result<(), Error> {
    match &cli.command {
        Command::Api(args) => commands::api::run(&connect(cli.verbose)?, args),
    }
}

fn connect(verbose: bool) -> Result<Client, Error> {
    let key = match env::var("GARMIN_PERSONAL_API_KEY") {
        Ok(text) => Secret::parse(&text).ok_or(Error::InvalidKey)?,
        Err(VarError::NotPresent) => return Err(Error::NoKey),
        Err(VarError::NotUnicode(_)) => return Err(Error::InvalidKey),
    };
    let base_url =
        env::var("GARMIN_PERSONAL_API_BASE_URL").unwrap_or_else(|_| api::GLOBAL_HOST.into());
    Ok(Client::new(&base_url, key, state_dir()?, verbose)?)
}

fn state_dir() -> Result<PathBuf, Error> {
    if let Some(dir) = env::var_os("GARMIN_CLI_STATE_DIR") {
        return Ok(dir.into());
    }
    let base = etcetera::choose_base_strategy().map_err(|_| Error::NoHome)?;
    // Windows has no state folder. Its cache folder is the one that does not roam.
    let dir = base.state_dir().unwrap_or_else(|| base.cache_dir());
    Ok(dir.join("garmin"))
}
