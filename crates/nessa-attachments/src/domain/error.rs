use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentError {
    MediaType,
    Size,
    Caller,
    Lifetime,
}
impl fmt::Display for AttachmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MediaType => write!(f, "media type must be a lowercase type/subtype"),
            Self::Size => write!(f, "attachment size must be between 1 byte and 64 MiB"),
            Self::Caller => write!(f, "caller surface and action must be nonblank and bounded"),
            Self::Lifetime => write!(f, "ticket deadline cannot be represented"),
        }
    }
}
impl Error for AttachmentError {}
