use std::io::{self, Write};

use crate::{
    config::{Config, Region},
    error::Error,
    units::Units,
};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// Show every setting
    List,
    /// Show one setting
    Get { setting: Name },
    /// Change a setting
    #[command(subcommand)]
    Set(Setting),
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum Name {
    Units,
    Region,
}

#[derive(Debug, clap::Subcommand)]
pub enum Setting {
    /// Units in tables and plain output. JSON and CSV are always metric
    Units { value: Units },
    /// The Garmin servers that have your account
    Region { value: Region },
}

pub fn run(mut config: Config, command: &Command) -> Result<(), Error> {
    let mut out = io::stdout().lock();
    match command {
        Command::List => {
            writeln!(out, "units={}", config.units.name())?;
            writeln!(out, "region={}", config.region.name())?;
        }
        Command::Get { setting } => {
            let value = match setting {
                Name::Units => config.units.name(),
                Name::Region => config.region.name(),
            };
            writeln!(out, "{value}")?;
        }
        Command::Set(Setting::Units { value }) => {
            config.units = *value;
            config.save()?;
        }
        Command::Set(Setting::Region { value }) => {
            let changed = config.region != *value;
            config.region = *value;
            config.save()?;
            if changed {
                eprintln!(
                    "Each region needs its own API key. If you have not saved one for this region, run `garmin auth login`."
                );
            }
            if *value == Region::China {
                eprintln!(
                    "Use a key from your account in China. The key page that this tool links to is for the global region."
                );
            }
        }
    }
    Ok(())
}
