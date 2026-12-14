//! What must survive between runs: the access token, and how long to leave Garmin alone.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::{Error, Secret};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub token: Option<Token>,
    /// Unix seconds. No token exchange before this.
    pub token_blocked_until: u64,
    /// Unix seconds. No data request before this.
    pub data_blocked_until: u64,
}

#[derive(Serialize, Deserialize)]
pub struct Token {
    pub access_token: Secret,
    pub expires_at: u64,
    /// Identifies the host and key that produced the token.
    pub fingerprint: String,
}

pub struct StateDir(pub PathBuf);

impl StateDir {
    /// A missing or damaged file counts as empty: the only cost is a new token.
    pub fn read(&self) -> State {
        fs::read(self.0.join("state.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Held until the returned file is dropped. Fails before any request is spent if the folder
    /// is not writable.
    pub fn lock(&self) -> Result<File, Error> {
        let path = self.0.join("state.lock");
        fs::create_dir_all(&self.0)
            .and_then(|()| {
                File::options()
                    .create(true)
                    .truncate(false)
                    .write(true)
                    .open(&path)
            })
            .and_then(|file| file.lock().map(|()| file))
            .map_err(|source| Error::State { path, source })
    }

    /// Call only while holding the lock.
    pub fn write(&self, state: &State) -> Result<(), Error> {
        let path = self.0.join("state.json");
        serde_json::to_vec(state)
            .map_err(io::Error::from)
            .and_then(|bytes| write_private(&path, &bytes))
            .map_err(|source| Error::State { path, source })
    }
}

/// Replaces a file with one that, on Unix, only the user can read.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    // Start from a new file, so that its permissions are always ours.
    match fs::remove_file(&temporary) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(bytes)?;
    // Without this, a power cut after the rename can leave an empty file.
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)
}
