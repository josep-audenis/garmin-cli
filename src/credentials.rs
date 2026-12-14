//! Where the user's API key is kept.

use std::{
    env::{self, VarError},
    fmt, fs, io,
    path::PathBuf,
};

use keyring::Entry;

use crate::{
    Context,
    api::{self, Secret},
    error::Error,
};

pub const VARIABLE: &str = "GARMIN_PERSONAL_API_KEY";

/// In the order they are searched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Environment,
    /// Exists only if the user asked for it, so it comes before the store.
    File,
    Store,
}

impl Place {
    fn name(self) -> &'static str {
        match self {
            Self::Environment => VARIABLE,
            Self::File => "a plain file",
            Self::Store if cfg!(windows) => "Windows Credential Manager",
            Self::Store if cfg!(target_os = "macos") => "the macOS Keychain",
            Self::Store => "the system's credential store",
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

pub fn find(context: &Context) -> Result<(Secret, Place), Error> {
    let (text, place) = match env::var(VARIABLE) {
        Ok(text) => (text, Place::Environment),
        Err(VarError::NotUnicode(_)) => return Err(Error::InvalidKey(VARIABLE)),
        Err(VarError::NotPresent) => match fs::read_to_string(file(context)) {
            Ok(text) => (text, Place::File),
            Err(e) if e.kind() == io::ErrorKind::NotFound => match entry(context)?.get_password() {
                Ok(text) => (text, Place::Store),
                Err(keyring::Error::NoEntry) => return Err(Error::NoKey),
                Err(e) => return Err(store_error(&e)),
            },
            Err(e) => return Err(file_error(context, e)),
        },
    };
    let key = Secret::parse(&text).ok_or(Error::InvalidKey(place.name()))?;
    Ok((key, place))
}

/// Fails if the store cannot be used, so that login can stop before it spends a request.
pub fn check_store(context: &Context) -> Result<(), Error> {
    match entry(context)?.get_password() {
        Ok(_) | Err(keyring::Error::NoEntry | keyring::Error::BadEncoding(_)) => Ok(()),
        Err(e) => Err(store_error(&e)),
    }
}

/// Saves the key in one place and removes it from the other.
pub fn save(context: &Context, key: &Secret, insecure: bool) -> Result<Place, Error> {
    if insecure {
        fs::create_dir_all(&context.state_dir)
            .and_then(|()| api::write_private(&file(context), key.expose().as_bytes()))
            .map_err(|e| file_error(context, e))?;
        // The store may not exist here. If an old key stays behind, the file still comes first.
        let _ = delete_from_store(context);
        return Ok(Place::File);
    }
    entry(context)?
        .set_password(key.expose())
        .map_err(|e| store_error(&e))?;
    delete_file(context)?;
    Ok(Place::Store)
}

/// Returns whether there was a key to delete.
pub fn delete(context: &Context) -> Result<bool, Error> {
    let file = delete_file(context)?;
    match delete_from_store(context) {
        Ok(store) => Ok(file || store),
        // Normal on a system without a store, where the key was in the file.
        Err(e) if file => {
            eprintln!("warning: an older key may remain. {e}");
            Ok(true)
        }
        Err(e) => Err(e),
    }
}

fn delete_file(context: &Context) -> Result<bool, Error> {
    match fs::remove_file(file(context)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(file_error(context, e)),
    }
}

fn delete_from_store(context: &Context) -> Result<bool, Error> {
    match entry(context)?.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(e) => Err(store_error(&e)),
    }
}

/// One entry per host, so that tests never touch the user's real key.
fn entry(context: &Context) -> Result<Entry, Error> {
    Entry::new("garmin", host(context)).map_err(|e| store_error(&e))
}

/// One file per host, so that a key is never sent to another one.
fn file(context: &Context) -> PathBuf {
    // Windows does not allow the colon before a port in a file name.
    let host = host(context).replace(':', "-");
    context.state_dir.join(format!("key-{host}"))
}

pub fn host(context: &Context) -> &str {
    let url = context.base_url.trim_end_matches('/');
    url.rsplit('/').next().unwrap_or(url)
}

fn file_error(context: &Context, source: io::Error) -> Error {
    Error::File {
        path: file(context),
        source,
    }
}

fn store_error(error: &keyring::Error) -> Error {
    Error::Store(match (error, Entry::store_status()) {
        // Says only that there is no store. The reason is in the status.
        (keyring::Error::NoDefaultStore, Err(reason)) => reason.to_string(),
        _ => error.to_string(),
    })
}
