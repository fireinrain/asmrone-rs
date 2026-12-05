//! Structured error type shared by every SDK layer.

use std::io;

/// Result alias bound to [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The request never produced a usable HTTP response.
    #[error("network error: {0}")]
    Transport(#[from] reqwest::Error),

    /// The response body was not valid JSON for the requested type.
    #[error("failed to decode response body: {0}")]
    Decode(#[from] serde_json::Error),

    /// The API answered with an error payload.
    #[error("asmr.one API error (HTTP {status}): {message}")]
    Api { status: u16, message: String },

    /// The API requires an authenticated session.
    #[error("authentication required: {0}")]
    Unauthorized(String),

    /// Invalid configuration supplied by the caller.
    #[error("invalid configuration: {0}")]
    Config(String),

    /// Invalid argument supplied by the caller.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),

    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
}

impl Error {
    /// True when the failure is an authentication problem (HTTP 401).
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, Error::Unauthorized(_)) || matches!(self, Error::Api { status: 401, .. })
    }

    /// True when the failure is a server-side 5xx or throttling response.
    pub fn is_retryable(&self) -> bool {
        match self {
            Error::Api { status, .. } => *status == 429 || (500..600).contains(status),
            Error::Transport(err) => err.is_timeout() || err.is_connect() || err.is_request(),
            _ => false,
        }
    }
}
