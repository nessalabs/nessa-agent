use std::fmt;

/// Why a policy document was refused.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DocumentError {
    /// The text is not one JSON value.
    NotJson,
    /// Another value follows the document.
    TrailingInput,
    /// An object repeats a key.
    DuplicateKey,
    /// The document is larger than the byte cap.
    TooLarge,
    /// The value is not a JSON object.
    NotAnObject,
    /// The object has a field this document does not use.
    UnknownField,
    /// A required field is missing or null.
    MissingField,
    /// `revision` is not a non-negative integer.
    InvalidRevision,
    /// `source` is not `local` or `orgManaged` with a name.
    InvalidSource,
    /// `agentAccess` is not `off`, `local_gateway_only`, or `on`.
    InvalidAgentAccess,
    /// `browserAccess` is present and is not `off`, `read_only`, or `full`.
    InvalidBrowserAccess,
    /// `proxy` is present and is not an endpoint wry can construct.
    InvalidProxy,
    /// `allowlist` is not an array.
    AllowlistShape,
    /// `caBundle` is present and is not an array.
    CertificateShape,
    /// The allowlist array is longer than the pattern cap.
    TooManyAllowlistEntries,
    /// The certificate array is longer than the bundle cap.
    TooManyCertificates,
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::NotJson => "policy document is not json",
            Self::TrailingInput => "policy document has trailing input",
            Self::DuplicateKey => "policy document repeats a key",
            Self::TooLarge => "policy document is too large",
            Self::NotAnObject => "policy document is not an object",
            Self::UnknownField => "policy document has an unknown field",
            Self::MissingField => "policy document is missing a field",
            Self::InvalidRevision => "policy revision is not an integer",
            Self::InvalidSource => "policy source is not local or an organization",
            Self::InvalidAgentAccess => "agent access is not off, local_gateway_only, or on",
            Self::InvalidBrowserAccess => "browser access is not off, read_only, or full",
            Self::InvalidProxy => "proxy endpoint is not usable",
            Self::AllowlistShape => "allowlist is not an array",
            Self::CertificateShape => "ca bundle is not an array",
            Self::TooManyAllowlistEntries => "allowlist is too long",
            Self::TooManyCertificates => "ca bundle is too long",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for DocumentError {}
