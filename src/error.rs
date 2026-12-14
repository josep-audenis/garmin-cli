use std::{io, path::PathBuf};

use crate::{
    api,
    credentials::{self, Place},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "no API key. Run `garmin auth login`, or set {}. Create a key at {}",
        credentials::VARIABLE,
        api::KEY_PAGE
    )]
    NoKey,
    #[error("the API key from {0} is empty or has characters that a key cannot have")]
    InvalidKey(&'static str),
    #[error(
        "{} is set, and commands use it instead of a saved key. Unset it first, then log in",
        credentials::VARIABLE
    )]
    VariableSet,
    #[error("no terminal to ask for the key. Pipe it to `garmin auth login --with-key`")]
    NoTerminal,
    #[error("cannot read the key: {0}")]
    ReadKey(io::Error),
    #[error(
        "cannot use {place}: {0}. Set {variable}, or save the key in a plain file with `garmin auth login --insecure-storage`",
        place = Place::Store,
        variable = credentials::VARIABLE
    )]
    Store(String),
    #[error("cannot use {}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
    #[error("cannot find your home folder")]
    NoHome,
    #[error("{0}")]
    Dates(&'static str),
    #[error("{0}")]
    NotSynced(&'static str),
    #[error("cannot read Garmin's file for activity {id}: {reason}")]
    Zip { id: u64, reason: String },
    #[error("{0} {problem} found", problem = if *.0 == 1 { "problem" } else { "problems" })]
    Problems(usize),
    #[error("the response is binary. Redirect it to a file")]
    BinaryToTerminal,
    #[error("cannot write the output: {0}")]
    Output(#[from] io::Error),
    #[error(transparent)]
    Api(#[from] api::Error),
}

impl Error {
    pub fn exit_code(&self) -> u8 {
        match self {
            // The reader closed the pipe, as in `garmin ... | head`.
            Self::Output(e) if e.kind() == io::ErrorKind::BrokenPipe => 0,
            // The same as clap's own usage errors.
            Self::Dates(_) => 2,
            Self::NoKey
            | Self::InvalidKey(_)
            | Self::Store(_)
            | Self::Api(api::Error::KeyRejected) => 4,
            Self::Api(api::Error::RateLimited { .. }) => 5,
            _ => 1,
        }
    }
}
