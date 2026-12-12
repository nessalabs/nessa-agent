use std::fmt;

/// Why an allowlist was not built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AllowlistError {
    /// A pattern is a single-label wildcard.
    TooBroad,
    /// More patterns were offered than the set holds.
    TooMany,
}

impl fmt::Display for AllowlistError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::TooBroad => "browser allowlist refuses a single-label wildcard",
            Self::TooMany => "too many allowlist patterns",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for AllowlistError {}
