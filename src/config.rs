//! The user's settings, in a file that `garmin config` writes.

use std::{env, fs, io, path::PathBuf};

use etcetera::BaseStrategy;
use serde::{Deserialize, Serialize};

use crate::{api, error::Error, units::Units};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub units: Units,
    pub region: Region,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Region {
    /// Garmin Connect everywhere except mainland China
    #[default]
    Global,
    /// Garmin Connect in mainland China, which has its own servers and accounts
    China,
}

impl Region {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::China => "china",
        }
    }

    pub const fn host(self) -> &'static str {
        match self {
            Self::Global => api::GLOBAL_HOST,
            Self::China => api::CHINA_HOST,
        }
    }
}

impl Config {
    /// A damaged file is an error: ignoring it could send requests to the wrong region.
    pub fn load() -> Result<Self, Error> {
        let path = path()?;
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| Error::File {
                path,
                source: e.into(),
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(Error::File { path, source }),
        }
    }

    pub fn save(self) -> Result<(), Error> {
        let path = path()?;
        let write = || {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            api::write_private(&path, &serde_json::to_vec_pretty(&self)?)
        };
        write().map_err(|source| Error::File { path, source })
    }
}

pub fn path() -> Result<PathBuf, Error> {
    let dir = match env::var_os("GARMIN_CLI_CONFIG_DIR") {
        Some(dir) => dir.into(),
        None => etcetera::choose_base_strategy()
            .map_err(|_| Error::NoHome)?
            .config_dir()
            .join("garmin"),
    };
    Ok(dir.join("config.json"))
}
