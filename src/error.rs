use std::io;

use crate::api;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "no API key. Create one at {} and set GARMIN_PERSONAL_API_KEY to it",
        api::KEY_PAGE
    )]
    NoKey,
    #[error("GARMIN_PERSONAL_API_KEY is empty or has characters that a key cannot have")]
    InvalidKey,
    #[error("cannot find your home folder")]
    NoHome,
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
            Self::NoKey | Self::InvalidKey | Self::Api(api::Error::KeyRejected) => 4,
            Self::Api(api::Error::RateLimited { .. }) => 5,
            _ => 1,
        }
    }
}
