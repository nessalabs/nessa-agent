use std::fmt;

/// How far the in-app browser itself may go.
///
/// This is the person's browsing mode. Agent access is a separate fact.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum BrowserAccess {
    /// No navigation, pop-up, or download.
    Off,
    /// Allowlisted pages may open. Downloads are refused.
    ReadOnly,
    /// Allowlisted pages may open and their downloads may be saved.
    Full,
}

impl BrowserAccess {
    /// The document spelling of this mode.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::ReadOnly => "read_only",
            Self::Full => "full",
        }
    }

    /// Parse the document spelling.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(Self::Off),
            "read_only" => Some(Self::ReadOnly),
            "full" => Some(Self::Full),
            _ => None,
        }
    }
}

impl fmt::Display for BrowserAccess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
