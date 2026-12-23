use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refusal {
    KeyRefused,
    Account(String),
    Quota,
    NoRoom,
    ShapeNotOffered,
    GroupSize,
    Time,
    TooLarge,
    GroupDiffers,
    JobDiffers,
    Rejected(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ComputeError {
    Unavailable(String),
    Uncertain(String),
    Refused(Refusal),
    NotFound,
    LeftRunning {
        cause: Box<ComputeError>,
        cleanup: Box<ComputeError>,
    },
    AuditFailed {
        cause: Option<Box<ComputeError>>,
        audit: String,
    },
}

impl fmt::Display for ComputeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(detail) => write!(formatter, "nothing was changed: {detail}"),
            Self::Uncertain(detail) => write!(formatter, "it may have happened: {detail}"),
            Self::Refused(refusal) => write!(formatter, "refused: {refusal:?}"),
            Self::NotFound => formatter.write_str("no such machine"),
            Self::LeftRunning { cause, cleanup } => write!(
                formatter,
                "{cause}; machines may still be running, stopping them failed: {cleanup}"
            ),
            Self::AuditFailed { cause, audit } => {
                if let Some(cause) = cause {
                    write!(formatter, "{cause}; ")?;
                }
                write!(formatter, "the record of it was not kept: {audit}")
            }
        }
    }
}

impl std::error::Error for ComputeError {}

impl From<Refusal> for ComputeError {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}
