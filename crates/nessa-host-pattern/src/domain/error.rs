use std::fmt;

/// Why text was not a host pattern.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PatternError {
    /// The text is not a host, a wildcard host, or a host with a port.
    Malformed,
    /// The wildcard is `*` or, in the default scope, a single label.
    TooBroad,
    /// The host is not a DNS name or an IP address after normalization.
    NotAHost,
    /// The port is missing, zero, padded, or above 65535.
    NotAPort,
}

impl fmt::Display for PatternError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Malformed => "malformed host pattern",
            Self::TooBroad => "wildcard host pattern is too broad",
            Self::NotAHost => "not a host",
            Self::NotAPort => "not a port",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for PatternError {}
