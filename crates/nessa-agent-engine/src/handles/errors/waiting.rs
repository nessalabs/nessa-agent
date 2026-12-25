//! What stopping a turn and changing the queue can fail with.

use super::{
    causes::{Aftermath, EvidenceFault, InputRefusal},
    fault::{Failure, Fault},
    Applied,
};
use crate::agent_execution::agents::{AgentError, StopFailure};
use std::{error::Error, fmt};

/// Why a turn was not stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StopError {
    /// The message is over for good. Its result says how it ended.
    Ended,
    /// The agent is closed or closing, or stopped after a failure. This stop changed
    /// nothing: the session may still owe the message, and
    /// [`Recovery`](crate::handles::Recovery) of the next agent on it can decline it.
    Closed,
    /// The agent has it and cannot stop one turn. Closing the agent ends it.
    Unsupported,
    /// The agent has it, and may not have been told to stop.
    Undelivered(Aftermath),
    /// It is stopped here, and a record of that is missing. After a crash the session
    /// may still owe the message.
    Unrecorded(EvidenceFault),
}

impl StopError {
    /// Whether the stop may have reached the turn.
    pub fn applied(&self) -> Applied {
        match self {
            Self::Ended | Self::Closed | Self::Unsupported => Applied::No,
            Self::Undelivered(_) | Self::Unrecorded(_) => Applied::Unknown,
        }
    }
}

impl fmt::Display for StopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ended => f.write_str("the turn has ended already"),
            Self::Closed => {
                f.write_str("the agent is closed or closing, and the turn was not stopped")
            }
            Self::Unsupported => f.write_str("this agent cannot stop a single turn"),
            Self::Undelivered(because) => {
                write!(f, "the agent may not have been told to stop{because}")
            }
            Self::Unrecorded(missing) => {
                write!(f, "the turn is stopped, and {missing}")
            }
        }
    }
}
impl Error for StopError {}

pub(in crate::handles) fn stop_failure(failure: StopFailure) -> StopError {
    match failure {
        StopFailure::Ended => StopError::Ended,
        StopFailure::Closing => StopError::Closed,
        StopFailure::Unsupported => StopError::Unsupported,
        StopFailure::Unsaved(error) => StopError::Unrecorded(missing(&error)),
        StopFailure::Asked(error) => StopError::Undelivered(Failure::new(&error).told()),
    }
}

/// Why the queue was not changed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum QueueError {
    /// The agent closed or stopped, and what waited ends with it. The change may
    /// have been made before.
    Closed,
    /// The turn runs, has ended, or never waited here.
    NotWaiting,
    /// Another turn started, came or went. List the queue again.
    Changed,
    /// A message sent into a running turn stays ahead of the others.
    SteeredFirst,
    /// An id is not one, or is named twice.
    Invalid(String),
    /// The change may have been made, and a record of it is missing.
    Unrecorded(EvidenceFault),
}

impl QueueError {
    /// Whether the queue may have changed.
    pub fn applied(&self) -> Applied {
        match self {
            Self::NotWaiting | Self::Changed | Self::SteeredFirst | Self::Invalid(_) => Applied::No,
            Self::Closed | Self::Unrecorded(_) => Applied::Unknown,
        }
    }
}

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("the queue ends with the agent, which is closing"),
            Self::NotWaiting => f.write_str("the turn does not wait any more"),
            Self::Changed => f.write_str("other turns wait now"),
            Self::SteeredFirst => {
                f.write_str("a message sent into a running turn stays ahead of the others")
            }
            Self::Invalid(why) => write!(f, "the queue does not take that: {why}"),
            Self::Unrecorded(missing) => write!(f, "the queue may have changed, and {missing}"),
        }
    }
}
impl Error for QueueError {}

pub(in crate::handles) fn queue_failure(error: &AgentError) -> QueueError {
    match Failure::new(error).first {
        Fault::Closed => QueueError::Closed,
        Fault::Input(InputRefusal::Invalid(why)) => QueueError::Invalid(why),
        fault => QueueError::Unrecorded(evidence(fault)),
    }
}

fn missing(error: &AgentError) -> EvidenceFault {
    evidence(Failure::new(error).first)
}

/// These calls save before anything else can fail, so any other failure leaves the
/// store's record in doubt.
fn evidence(fault: Fault) -> EvidenceFault {
    match fault {
        Fault::Audit => EvidenceFault::Audit,
        Fault::NotReady(_)
        | Fault::Closed
        | Fault::Full
        | Fault::IdTaken
        | Fault::Busy
        | Fault::Unresolved
        | Fault::HostRefused
        | Fault::HostUnavailable
        | Fault::Unanswered
        | Fault::StaleReview
        | Fault::Input(_)
        | Fault::Start(_)
        | Fault::Provider(_)
        | Fault::Store(_)
        | Fault::OutputLimit
        | Fault::HookBefore(_)
        | Fault::HookAfter(_)
        | Fault::Cut
        | Fault::Left(_) => EvidenceFault::Store,
    }
}
