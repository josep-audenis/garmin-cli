mod api;
mod cli;
mod commands;
mod config;
mod credentials;
mod dates;
mod error;
mod output;
mod source;
mod store;
mod units;

use std::{
    env,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::{CommandFactory, Parser};
use etcetera::BaseStrategy;

use api::{Client, Secret};
use cli::{Cli, Command};
use config::Config;
use error::Error;
use units::Units;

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
    // Before the config, so that a shell's startup file never fails on it.
    if let Command::Completion { shell } = &cli.command {
        return completion(*shell);
    }
    // doctor reports a damaged config instead of stopping at it.
    let (config, config_error) = match Config::load() {
        Ok(config) => (config, None),
        Err(error) if matches!(cli.command, Command::Doctor) => (Config::default(), Some(error)),
        Err(error) => return Err(error),
    };
    let context = Context {
        base_url: env::var("GARMIN_PERSONAL_API_BASE_URL")
            .unwrap_or_else(|_| config.region.host().into()),
        state_dir: state_dir()?,
        store_dir: store_dir()?,
        units: config.units,
        verbose: cli.verbose,
    };
    match &cli.command {
        Command::Auth(command) => commands::auth::run(&context, command),
        Command::Activities(command) => commands::activities::run(&context, command),
        Command::Health(command) => {
            commands::health::run(&context.connect()?, context.units, command)
        }
        Command::Training(command) => commands::training::run(&context, command),
        Command::Performance(command) => commands::performance::run(&context, command),
        Command::Profile(command) => {
            commands::profile::run(&context.connect()?, context.units, command)
        }
        Command::Sync(args) => commands::sync::run(&context.connect()?, &context.store()?, args),
        Command::Store(command) => commands::store::run(&context.store()?, context.units, command),
        Command::Doctor => commands::doctor::run(&context, config, config_error.as_ref()),
        Command::Completion { shell } => completion(*shell),
        Command::Config(command) => commands::config::run(config, command),
        Command::Api(args) => commands::api::run(&context.connect()?, args),
    }
}

fn completion(shell: clap_complete::Shell) -> Result<(), Error> {
    // Into memory first: `generate` panics if it cannot write, as when piped to `head`.
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut Cli::command(), "garmin", &mut script);
    Ok(io::stdout().lock().write_all(&script)?)
}

struct Context {
    base_url: String,
    state_dir: PathBuf,
    store_dir: PathBuf,
    units: Units,
    verbose: bool,
}

impl Context {
    fn client(&self, key: Secret) -> Result<Client, Error> {
        Ok(Client::new(
            &self.base_url,
            key,
            self.state_dir.clone(),
            self.verbose,
        )?)
    }

    /// The history of this host. One per host, so that global and China data never mix.
    fn store(&self) -> Result<store::Store, Error> {
        // The host names a folder that clear deletes, so it must be one we know.
        if !api::is_allowed(&self.base_url) {
            return Err(api::Error::BaseUrl.into());
        }
        let host = credentials::host(self).replace(':', "-");
        Ok(store::Store::new(self.store_dir.join(host)))
    }

    /// The store with `--offline`, which needs no key, otherwise Garmin.
    fn source(&self, offline: bool) -> Result<source::Source, Error> {
        Ok(if offline {
            source::Source::Store(self.store()?)
        } else {
            source::Source::Garmin(self.connect()?)
        })
    }

    /// A client for the user's own key.
    fn connect(&self) -> Result<Client, Error> {
        self.client(credentials::find(self)?.0)
    }
}

fn store_dir() -> Result<PathBuf, Error> {
    if let Some(dir) = env::var_os("GARMIN_CLI_STORE_DIR") {
        return Ok(dir.into());
    }
    let base = etcetera::choose_base_strategy().map_err(|_| Error::NoHome)?;
    // Health history should not roam, and Windows' data folder does.
    let dir = if cfg!(windows) {
        base.cache_dir()
    } else {
        base.data_dir()
    };
    Ok(dir.join("garmin").join("store"))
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
