//! Why recovery did not go on with a message, or did not end it.

use super::{
    causes::{store_sentence, EvidenceFault, InputRefusal, StartFault},
    fault::{phase_fault, start_fault, Failure, Fault},
    Applied,
};
use crate::{
    agent_execution::{
        agents::{AgentError, RecoveryFailure, Stopped},
        sessions::StorageError,
    },
    handles::Turn,
};
use std::{error::Error, fmt};

/// Why [`Recovery`](crate::handles::Recovery) did not do what it was asked.
#[derive(Debug)]
#[non_exhaustive]
pub enum RecoveryError {
    /// The agent is closing or closed. Build a new one.
    Closed,
    /// The agent program did not start, or stopped after a failure.
    NotReady(StartFault),
    /// The message waits, runs, is over, or is not known here.
    NotOwed,
    /// A message that was sent later, or a usage limit, holds it back. It can be
    /// declined.
    HeldBack,
    /// The agent as it runs now does not take the message, or has another approval mode
    /// than the one asked for.
    Refused(InputRefusal),
    /// Too many messages wait already.
    Full,
    /// The message was cut too often, and is ended now.
    Exhausted,
    /// The session could not be saved, so a message may still be owed.
    NotSaved(StorageError),
    /// It was done, and a record of it is missing.
    Unrecorded {
        /// The turn that goes on, when the message was resumed.
        turn: Option<Turn>,
        /// The record that is missing.
        missing: EvidenceFault,
    },
}

impl RecoveryError {
    /// `No` when the message is what it was before.
    pub fn applied(&self) -> Applied {
        match self {
            Self::Closed
            | Self::NotReady(_)
            | Self::NotOwed
            | Self::HeldBack
            | Self::Refused(_)
            | Self::Full => Applied::No,
            Self::Exhausted | Self::NotSaved(_) | Self::Unrecorded { .. } => Applied::Unknown,
        }
    }
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("the agent is closed"),
            Self::NotReady(why) => why.fmt(f),
            Self::NotOwed => f.write_str("the message is not owed a turn"),
            Self::HeldBack => f.write_str("something later holds the message back"),
            Self::Refused(why) => why.fmt(f),
            Self::Full => f.write_str("too many messages wait already"),
            Self::Exhausted => {
                f.write_str("the message was cut too often, and does not go on any more")
            }
            Self::NotSaved(why) => {
                write!(f, "it may not have been done: {}", store_sentence(why))
            }
            Self::Unrecorded { missing, .. } => write!(f, "it was done, and {missing}"),
        }
    }
}
impl Error for RecoveryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NotReady(why) => Some(why),
            Self::Refused(why) => Some(why),
            Self::NotSaved(why) => Some(why),
            Self::Unrecorded { missing, .. } => Some(missing),
            Self::Closed | Self::NotOwed | Self::HeldBack | Self::Full | Self::Exhausted => None,
        }
    }
}

/// `stopped` is why the agent takes nothing now.
pub(in crate::handles) fn recovery_failure(
    failure: RecoveryFailure,
    stopped: Option<Stopped>,
) -> RecoveryError {
    let error = match failure {
        RecoveryFailure::NotOwed => return RecoveryError::NotOwed,
        RecoveryFailure::HeldBack => return RecoveryError::HeldBack,
        RecoveryFailure::Exhausted => return RecoveryError::Exhausted,
        RecoveryFailure::Failed(error) => error,
    };
    match Failure::new(&error).first {
        Fault::Closed => match stopped {
            Some(Stopped::Recovering | Stopped::NeedsClose) => {
                RecoveryError::NotReady(StartFault::Interrupted)
            }
            Some(Stopped::ByCaller) | None => RecoveryError::Closed,
        },
        Fault::NotReady(phase) => RecoveryError::NotReady(phase_fault(phase)),
        first @ (Fault::Start(_) | Fault::Left(_)) => RecoveryError::NotReady(start_fault(first)),
        Fault::Full => RecoveryError::Full,
        Fault::Input(why) => RecoveryError::Refused(why),
        Fault::Store(why) => RecoveryError::NotSaved(why),
        Fault::IdTaken => RecoveryError::NotSaved(StorageError::Corrupt(
            "another message has the id of the next run".into(),
        )),
        first => RecoveryError::Unrecorded {
            turn: None,
            missing: missing(first),
        },
    }
}

pub(in crate::handles) fn settle_failure(error: &AgentError) -> RecoveryError {
    match Failure::new(error).first {
        Fault::Store(why) => RecoveryError::NotSaved(why),
        first => RecoveryError::Unrecorded {
            turn: None,
            missing: missing(first),
        },
    }
}

/// Only a save or the audit sink can still fail once a message was looked at, and the
/// sink fails in its own words.
fn missing(first: Fault) -> EvidenceFault {
    match first {
        Fault::Store(_) | Fault::Unresolved | Fault::Closed => EvidenceFault::Store,
        _ => EvidenceFault::Audit,
    }
}
