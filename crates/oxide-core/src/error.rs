//! Typed error enum for `oxide-core` (ARCH-04).
//!
//! New APIs should return `OxideResult<T>` instead of `Result<T, String>`.
//! Existing `Result<T, String>` APIs remain source-compatible and can convert via `From`.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OxideError {
    Io(String),
    Git(String),
    InvalidInput(String),
    Auth(String),
    Network(String),
    Config(String),
    NotFound(String),
    Cancelled,
    Other(String),
}

pub type OxideResult<T> = Result<T, OxideError>;

impl fmt::Display for OxideError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OxideError::Io(m)
            | OxideError::Git(m)
            | OxideError::InvalidInput(m)
            | OxideError::Auth(m)
            | OxideError::Network(m)
            | OxideError::Config(m)
            | OxideError::NotFound(m)
            | OxideError::Other(m) => f.write_str(m),
            OxideError::Cancelled => f.write_str("Operation cancelled"),
        }
    }
}

impl std::error::Error for OxideError {}

impl From<std::io::Error> for OxideError {
    fn from(err: std::io::Error) -> Self {
        OxideError::Io(err.to_string())
    }
}

impl From<String> for OxideError {
    fn from(msg: String) -> Self {
        OxideError::Other(msg)
    }
}

impl From<&str> for OxideError {
    fn from(msg: &str) -> Self {
        OxideError::Other(msg.to_string())
    }
}

impl From<OxideError> for String {
    fn from(err: OxideError) -> Self {
        err.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oxide_error_roundtrips_display_and_io() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
        let e: OxideError = io_err.into();
        assert_eq!(e, OxideError::Io("missing".to_string()));
        assert_eq!(e.to_string(), "missing");
        let s: String = e.into();
        assert_eq!(s, "missing");
        assert_eq!(OxideError::Cancelled.to_string(), "Operation cancelled");
    }
}
