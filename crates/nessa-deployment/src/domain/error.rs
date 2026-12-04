use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityError {
    Empty { field: &'static str },
    TooLong { field: &'static str },
    NotALabel { field: &'static str },
    Exhausted { field: &'static str },
    Zero { field: &'static str },
    NotAnAddress,
}

impl fmt::Display for IdentityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty { field } => write!(formatter, "{field} must not be empty"),
            Self::TooLong { field } => write!(
                formatter,
                "{field} must be at most {} bytes",
                super::MAX_LABEL_BYTES
            ),
            Self::NotALabel { field } => write!(
                formatter,
                "{field} must be lowercase letters, digits and inner hyphens"
            ),
            Self::Exhausted { field } => write!(formatter, "{field} cannot go higher"),
            Self::Zero { field } => write!(formatter, "{field} starts at 1"),
            Self::NotAnAddress => write!(formatter, "relay address must be host:port"),
        }
    }
}

impl std::error::Error for IdentityError {}
