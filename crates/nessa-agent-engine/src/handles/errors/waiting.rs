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
    /// It has ended, or is just ending. Its result says how.
    Ended,
    /// The agent is closing, or stopped after a failure, and the turn ends with it.
    Closed,
    /// The agent has it and cannot stop one turn. Closing the agent ends it.
    Unsupported,
    /// The agent has it, and may not have been told to stop.
    Undelivered(Aftermath),
    /// It was taken out of the queue, and a record of that is missing.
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
            Self::Closed => f.write_str("the turn ends with the agent, which is closing"),
            Self::Unsupported => f.write_str("this agent cannot stop a single turn"),
            Self::Undelivered(because) => {
                write!(f, "the agent may not have been told to stop{because}")
            }
            Self::Unrecorded(missing) => {
                write!(f, "the turn was taken out of the queue, and {missing}")
            }
        }
    }
}
impl Error for StopError {}

pub(in crate::handles) fn stop_failure(failure: StopFailure) -> StopError {
    let error = match failure {
        StopFailure::Ended => return StopError::Ended,
        StopFailure::Unsupported => return StopError::Unsupported,
        StopFailure::Removed(error) => return StopError::Unrecorded(missing(&error)),
        StopFailure::Asked(error) => error,
    };
    match Failure::new(&error) {
        Failure {
            first: Fault::Closed | Fault::NotReady(_),
            ..
        } => StopError::Closed,
        failure => StopError::Undelivered(failure.told()),
    }
}

/// Why the queue was not changed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum QueueError {
    /// The agent is closing or stopped, and what waited ends with it.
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
            Self::Closed
            | Self::NotWaiting
            | Self::Changed
            | Self::SteeredFirst
            | Self::Invalid(_) => Applied::No,
            Self::Unrecorded(_) => Applied::Unknown,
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
        _ => QueueError::Unrecorded(missing(error)),
    }
}

fn missing(error: &AgentError) -> EvidenceFault {
    match Failure::new(error).first {
        Fault::Audit => EvidenceFault::Audit,
        _ => EvidenceFault::Store,
    }
}
