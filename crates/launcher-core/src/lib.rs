//! Everything TruongLauncher does that does not need a window: the app catalog, release feeds,
//! version numbers, downloads and the checks every download must pass before it is installed.
pub mod catalog;
pub mod feed;
pub mod net;
pub mod sums;
pub mod verify;
pub mod version;

pub use catalog::{CatalogApp, Kind, APPS};

/// Errors are plain sentences, because they are shown to the user as they are.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("Could not reach GitHub: {0}")]
    Network(String),
    #[error("Could not save the download: {0}")]
    Io(#[from] std::io::Error),
    #[error("The download did not pass its signature check, so it was not installed")]
    BadSignature,
    #[error("Cancelled")]
    Cancelled,
}

impl Error {
    pub fn msg(text: impl Into<String>) -> Self {
        Error::Message(text.into())
    }
}

impl From<reqwest::Error> for Error {
    fn from(err: reqwest::Error) -> Self {
        let text = if err.is_timeout() {
            "the connection timed out".to_string()
        } else if err.is_connect() {
            "no connection".to_string()
        } else if let Some(status) = err.status() {
            format!("the server answered {status}")
        } else {
            err.to_string()
        };
        Error::Network(text)
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
