use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid URL (only http/https are supported)")]
    InvalidUrl,
    #[error("server responded with HTTP {0}")]
    Http(u16),
    #[error("network error: {0}")]
    Network(String),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("server does not support resuming this file")]
    RangeUnsupported,
    #[error("file size changed on server")]
    SizeMismatch,
    #[error("configuration error: {0}")]
    Config(String),
    #[error("download not found")]
    NotFound,
    #[error("cancelled")]
    Cancelled,
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        if let Some(s) = e.status() {
            return Error::Http(s.as_u16());
        }
        // Hide URLs (may contain tokens) from user-facing messages.
        Error::Network(e.without_url().to_string())
    }
}

impl Error {
    /// Errors worth retrying on the same connection.
    pub fn is_transient(&self) -> bool {
        match self {
            Error::Network(_) => true,
            Error::Http(code) => matches!(code, 408 | 425 | 429 | 500 | 502 | 503 | 504),
            _ => false,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
