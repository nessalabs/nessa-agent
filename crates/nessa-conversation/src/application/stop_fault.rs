use nessa_agent_engine::handles::{CloseError, EvidenceFault, RecoveryError};
use nessa_agent_ports::agent_execution::sessions::StorageError;
use std::{error::Error, fmt};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopCause {
    Close(CloseError),
    Unreleased,
    LeaseUnsaved(StorageError),
    Decline {
        missing: Option<EvidenceFault>,
        said: String,
    },
    MarkKept(StorageError),
    GatewayStopping,
    OutOfTime,
}

impl From<&RecoveryError> for StopCause {
    fn from(error: &RecoveryError) -> Self {
        Self::Decline {
            missing: match error {
                RecoveryError::NotSaved(_) => Some(EvidenceFault::Store),
                RecoveryError::Unrecorded { missing, .. } => Some(*missing),
                _ => None,
            },
            said: error.to_string(),
        }
    }
}

impl StopCause {
    fn is_an_unsaved_record(&self) -> bool {
        match self {
            Self::LeaseUnsaved(_) => true,
            Self::Close(CloseError::Unrecorded {
                missing: EvidenceFault::Store,
                report,
            }) => report.also().iter().count() == 1,
            _ => false,
        }
    }
}

impl fmt::Display for StopCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Close(error) => error.fmt(f),
            Self::Unreleased => f.write_str("nothing says that all it used was released"),
            Self::LeaseUnsaved(error) => write!(f, "its lease's end was not saved: {error}"),
            Self::Decline { said, .. } => {
                write!(f, "a message it owed was not recorded ended: {said}")
            }
            Self::MarkKept(error) => {
                write!(f, "it is still marked as having unfinished work: {error}")
            }
            Self::GatewayStopping => f.write_str("the gateway stops it first"),
            Self::OutOfTime => f.write_str("it did not stop in time"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopFault {
    first: StopCause,
    also: Vec<StopCause>,
}

impl StopFault {
    pub(super) fn check(causes: impl IntoIterator<Item = StopCause>) -> Result<(), Self> {
        let mut causes = causes.into_iter();
        match causes.next() {
            None => Ok(()),
            Some(first) => Err(Self {
                first,
                also: causes.collect(),
            }),
        }
    }

    pub fn first(&self) -> &StopCause {
        &self.first
    }

    pub fn causes(&self) -> impl Iterator<Item = &StopCause> {
        std::iter::once(&self.first).chain(&self.also)
    }

    pub(super) fn into_causes(self) -> impl Iterator<Item = StopCause> {
        std::iter::once(self.first).chain(self.also)
    }

    pub(super) fn is_only_unsaved_records(&self) -> bool {
        self.causes().all(StopCause::is_an_unsaved_record)
    }
}

impl From<StopCause> for StopFault {
    fn from(first: StopCause) -> Self {
        Self {
            first,
            also: Vec::new(),
        }
    }
}

impl fmt::Display for StopFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.first.fmt(f)?;
        self.also
            .iter()
            .try_for_each(|cause| write!(f, "; then {cause}"))
    }
}
impl Error for StopFault {}
