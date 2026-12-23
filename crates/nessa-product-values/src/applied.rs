use serde::{Deserialize, Serialize};

/// What a refused call may have done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Applied {
    /// Nothing happened, so calling again is safe.
    No,
    /// It may have happened. Read the state before calling again.
    Unknown,
}

impl Applied {
    /// The value as the wire spells it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::No => "no",
            Self::Unknown => "unknown",
        }
    }
}
