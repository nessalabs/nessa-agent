use super::value_objects::ModelKey;
use crate::common::value_objects::{DateError, TokenLimitsError, UrlError};
use std::{error::Error, fmt};

/// Why a model or a catalog was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MetadataError {
    /// A field has a value it cannot have.
    Invalid {
        /// Which field.
        field: &'static str,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// A date cannot be read.
    InvalidDate(DateError),
    /// An address cannot be read.
    InvalidUrl(UrlError),
    /// The limits do not go together.
    InvalidTokenLimits(TokenLimitsError),
    /// No provider has this name.
    UnsupportedProvider(String),
    /// The catalog has no model.
    EmptyCatalog,
    /// Two entries have the same key.
    Duplicate(ModelKey),
}
impl fmt::Display for MetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { field, reason } => write!(f, "{field}: {reason}"),
            Self::InvalidDate(error) => error.fmt(f),
            Self::InvalidUrl(error) => error.fmt(f),
            Self::InvalidTokenLimits(error) => error.fmt(f),
            Self::UnsupportedProvider(provider) => {
                write!(f, "unsupported model provider: {provider}")
            }
            Self::EmptyCatalog => write!(f, "a model catalog must contain at least one model"),
            Self::Duplicate(key) => {
                write!(
                    f,
                    "duplicate model: {}/{}",
                    key.provider().as_str(),
                    key.model_id()
                )
            }
        }
    }
}
impl Error for MetadataError {}
pub(super) fn invalid(field: &'static str, reason: &'static str) -> MetadataError {
    MetadataError::Invalid { field, reason }
}

impl From<DateError> for MetadataError {
    fn from(error: DateError) -> Self {
        Self::InvalidDate(error)
    }
}

impl From<UrlError> for MetadataError {
    fn from(error: UrlError) -> Self {
        Self::InvalidUrl(error)
    }
}

impl From<TokenLimitsError> for MetadataError {
    fn from(error: TokenLimitsError) -> Self {
        Self::InvalidTokenLimits(error)
    }
}
