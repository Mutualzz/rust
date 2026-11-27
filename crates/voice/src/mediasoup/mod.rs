mod h264;
pub mod handler;
mod js;
pub mod ortc;
pub mod ortc_utils;
pub mod sdp;
pub mod transport;
pub mod types;

#[cfg(test)]
mod tests;

use std::fmt;

pub const VERSION: &str = "3.21.0";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediasoupError {
    Type(String),
    Invalid(String),
}

impl MediasoupError {
    pub(crate) fn type_error(message: impl Into<String>) -> Self {
        Self::Type(message.into())
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Type(message) | Self::Invalid(message) => message,
        }
    }
}

impl fmt::Display for MediasoupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Type(message) => write!(formatter, "TypeError: {message}"),
            Self::Invalid(message) => write!(formatter, "Error: {message}"),
        }
    }
}

impl std::error::Error for MediasoupError {}

pub type MediasoupResult<T> = Result<T, MediasoupError>;

#[cfg(test)]
mod live_tests;
