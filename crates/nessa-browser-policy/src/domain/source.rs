use std::fmt;

/// Longest organization name, in Unicode scalar values.
pub const MAX_ORG_NAME_CHARS: usize = 200;

/// Why an organization name was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceError {
    /// The name is empty, too long, or has surrounding whitespace or a hidden character.
    Name,
}

impl fmt::Display for SourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not an organization name")
    }
}

impl std::error::Error for SourceError {}

/// The organization name stored on an org-managed policy.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct OrgName(Box<str>);

impl OrgName {
    /// A name with no leading or trailing whitespace and no control or bidi character.
    pub fn new(value: impl Into<String>) -> Result<Self, SourceError> {
        let value = value.into();
        let count = value.chars().count();
        if count == 0 || count > MAX_ORG_NAME_CHARS {
            return Err(SourceError::Name);
        }
        let edges = value.chars().next().is_some_and(char::is_whitespace)
            || value.chars().next_back().is_some_and(char::is_whitespace);
        if edges || value.chars().any(hidden_name_char) {
            return Err(SourceError::Name);
        }
        Ok(Self(value.into_boxed_str()))
    }

    /// The name as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for OrgName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

fn hidden_name_char(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{200B}'
                | '\u{200C}'
                | '\u{200D}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{FEFF}'
                | '\u{202A}'
                | '\u{202B}'
                | '\u{202C}'
                | '\u{202D}'
                | '\u{202E}'
                | '\u{2066}'
                | '\u{2067}'
                | '\u{2068}'
                | '\u{2069}'
        )
}

/// Where a policy came from.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum PolicySource {
    /// The person's own policy.
    Local,
    /// A policy published for `org_name`.
    OrgManaged {
        /// The organization the policy names.
        org_name: OrgName,
    },
}
