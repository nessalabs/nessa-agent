//! What each operation can fail with.

use super::{
    causes::{
        store_sentence, Aftermath, EvidenceFault, InputRefusal, Leftover, ProviderFault,
        StartFault, UsageLimit,
    },
    fault::{phase_fault, start_fault, Failure, Fault},
    Applied,
};
use crate::{
    agent_execution::{
        agents::{AgentError, MessageRecord, Stopped},
        permissions::PermissionSelectionState,
        sessions::{SteeringFailure, StorageError},
    },
    handles::{Agent, CloseReport, Turn},
};
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, SchedulingCause};
use std::{error::Error, fmt};

/// Why an agent did not start.
#[derive(Debug)]
#[non_exhaustive]
pub enum StartError {
    /// Nothing runs any more. Correct what it says, and build a new agent.
    Failed {
        /// What went wrong.
        why: StartFault,
        /// What went wrong after that.
        also: Aftermath,
    },
    /// The agent program was started and could not be ended for certain. Close
    /// the agent to try again.
    Left {
        /// What went wrong.
        why: StartFault,
        /// What went wrong after that.
        also: Aftermath,
        /// The agent that still owns the program.
        agent: Agent,
    },
}

impl StartError {
    /// `No` once everything was released.
    pub fn applied(&self) -> Applied {
        match self {
            Self::Failed { .. } => Applied::No,
            Self::Left { .. } => Applied::Unknown,
        }
    }

    /// What went wrong.
    pub fn why(&self) -> &StartFault {
        match self {
            Self::Failed { why, .. } | Self::Left { why, .. } => why,
        }
    }

    /// What went wrong after that.
    pub fn also(&self) -> &Aftermath {
        match self {
            Self::Failed { also, .. } | Self::Left { also, .. } => also,
        }
    }

    /// The agent that still owns the program, when it could not be ended for certain.
    pub fn left(&self) -> Option<&Agent> {
        match self {
            Self::Failed { .. } => None,
            Self::Left { agent, .. } => Some(agent),
        }
    }
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed { why, also } => write!(f, "the agent did not start: {why}{also}"),
            Self::Left { why, also, .. } => write!(
                f,
                "the agent did not start and its program may still run, so close it: {why}{also}"
            ),
        }
    }
}
impl Error for StartError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.why())
    }
}

/// The session could not be opened, so there is no agent.
impl From<StorageError> for StartError {
    fn from(error: StorageError) -> Self {
        start_failure(&AgentError::Storage(error), None)
    }
}

pub(in crate::handles) fn start_failure(error: &AgentError, left: Option<Agent>) -> StartError {
    let Failure { first, also, .. } = Failure::new(error);
    let why = start_fault(first);
    match left {
        None => StartError::Failed { why, also },
        Some(agent) => StartError::Left { why, also, agent },
    }
}

/// Why a message was not taken.
#[derive(Debug)]
#[non_exhaustive]
pub enum SendError {
    /// The agent is closing or closed. Build a new one.
    Closed,
    /// The agent stopped after a failure and is cleaning up. It goes on by itself:
    /// send the message again in a moment.
    Recovering,
    /// The agent stopped after a failure and cannot go on. Close it, and build a
    /// new one.
    NeedsClose,
    /// The agent program did not start, or stopped and could not start again.
    NotReady(StartFault),
    /// Too many messages wait already. Send it again when one has ended.
    Full,
    /// The message cannot be sent as it is.
    Refused(InputRefusal),
    /// The id was used for another message, which the agent may have.
    IdTaken,
    /// The session could not be saved.
    NotSaved {
        /// What the store said.
        why: StorageError,
        /// `Unknown` while the save may still land.
        applied: Applied,
    },
    /// Nothing says whether the message was taken. The session's history may, later.
    Unresolved,
    /// The agent did not take the message into the turn that runs: it is busy with
    /// another one, or could not be reached. The message has ended.
    NotHandedOver(Aftermath),
    /// The agent stopped while the message was to join the turn that runs. The message
    /// has ended, or the session owes it a turn.
    CutOff,
    /// The agent was asked to take the message into the turn that runs, and nothing says
    /// whether it did.
    Unanswered,
    /// The host's own check refused the message once it was saved.
    HostRefused,
    /// The host's own check could not answer once the message was saved.
    HostUnavailable,
    /// The message was taken, but a record of that was not kept, so the agent
    /// stops. The turn says how it ended.
    Unrecorded {
        /// The message's turn.
        turn: Turn,
        /// The record that is missing.
        missing: EvidenceFault,
    },
}

impl SendError {
    /// Whether the agent may have the message, or may get it.
    pub fn applied(&self) -> Applied {
        match self {
            Self::Closed
            | Self::Recovering
            | Self::NeedsClose
            | Self::NotReady(_)
            | Self::Full
            | Self::Refused(_)
            | Self::NotHandedOver(_)
            | Self::HostRefused
            | Self::HostUnavailable => Applied::No,
            Self::NotSaved { applied, .. } => *applied,
            Self::IdTaken
            | Self::Unresolved
            | Self::CutOff
            | Self::Unanswered
            | Self::Unrecorded { .. } => Applied::Unknown,
        }
    }
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("the message was not sent: the agent is closed"),
            Self::Recovering => {
                f.write_str("the message was not sent: the agent recovers from a failure")
            }
            Self::NeedsClose => f.write_str(
                "the message was not sent: the agent stopped after a failure and has to be closed",
            ),
            Self::NotReady(why) => write!(f, "the message was not sent: {why}"),
            Self::Full => f.write_str("the message was not sent: too many wait already"),
            Self::Refused(why) => why.fmt(f),
            Self::IdTaken => f.write_str("the message's id was used for another message"),
            Self::NotSaved { why, applied } => {
                let sentence = store_sentence(why);
                match applied {
                    Applied::No => write!(f, "the message was not sent: {sentence}"),
                    Applied::Unknown => write!(f, "the message may not have been sent: {sentence}"),
                }
            }
            Self::Unresolved => f.write_str("nothing says whether the message was taken"),
            Self::NotHandedOver(because) => {
                write!(f, "the agent did not take the message{because}")
            }
            Self::CutOff => f.write_str("the agent stopped before the message joined the turn"),
            Self::Unanswered => {
                f.write_str("nothing says whether the agent took the message into its turn")
            }
            Self::HostRefused => f.write_str("the message was not sent: the host refused it"),
            Self::HostUnavailable => {
                f.write_str("the message was not sent: the host could not check it")
            }
            Self::Unrecorded { missing, .. } => write!(
                f,
                "the message was taken, and the agent stops because {missing}"
            ),
        }
    }
}
impl Error for SendError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NotReady(why) => Some(why),
            Self::Refused(why) => Some(why),
            Self::NotSaved { why, .. } => Some(why),
            Self::Unrecorded { missing, .. } => Some(missing),
            Self::Closed
            | Self::Recovering
            | Self::NeedsClose
            | Self::Full
            | Self::IdTaken
            | Self::Unresolved
            | Self::NotHandedOver(_)
            | Self::CutOff
            | Self::Unanswered
            | Self::HostRefused
            | Self::HostUnavailable => None,
        }
    }
}

/// What a refused send looks at beside the error.
pub(in crate::handles) struct Refused {
    /// Why the program is not there, when its start failed.
    pub start: Option<AgentError>,
    /// Whether the session holds the message, saved or not.
    pub held: bool,
    /// Why the agent takes nothing now.
    pub stopped: Option<Stopped>,
}

pub(in crate::handles) fn send_failure(error: &AgentError, refused: Refused) -> SendError {
    match Failure::new(error).first {
        Fault::Closed => match refused.stopped {
            Some(Stopped::ByCaller) => SendError::Closed,
            Some(Stopped::NeedsClose) => SendError::NeedsClose,
            Some(Stopped::Recovering) | None => SendError::Recovering,
        },
        Fault::NotReady(phase) => SendError::NotReady(refused.start.as_ref().map_or_else(
            || phase_fault(phase),
            |start| start_fault(Failure::new(start).first),
        )),
        Fault::Full => SendError::Full,
        Fault::Input(why) => SendError::Refused(why),
        Fault::IdTaken => SendError::IdTaken,
        Fault::Store(why) => SendError::NotSaved {
            why,
            applied: if refused.held {
                Applied::Unknown
            } else {
                Applied::No
            },
        },
        first @ (Fault::Start(_) | Fault::Provider(_) | Fault::Audit | Fault::Left(_)) => {
            SendError::NotReady(start_fault(first))
        }
        Fault::HostRefused => SendError::HostRefused,
        Fault::HostUnavailable => SendError::HostUnavailable,
        Fault::Unanswered => SendError::Unanswered,
        Fault::Busy
        | Fault::Unresolved
        | Fault::StaleReview
        | Fault::OutputLimit
        | Fault::HookBefore(_)
        | Fault::HookAfter(_)
        | Fault::Cut => SendError::Unresolved,
    }
}

/// What the session says of a steer that failed after it was saved.
pub(in crate::handles) struct Lost {
    pub failure: SteeringFailure,
    /// Whether a stop of the agent ended it.
    pub cut: bool,
}

pub(in crate::handles) fn steer_failure(
    error: &AgentError,
    refused: Refused,
    lost: Option<Lost>,
) -> SendError {
    let read = Failure::new(error);
    let Some(lost) = lost.filter(|_| read.first != Fault::IdTaken) else {
        return send_failure(error, refused);
    };
    match (lost.failure, read.first.clone()) {
        (SteeringFailure::Unconfirmed, _) => SendError::Unanswered,
        (SteeringFailure::NotDelivered, _) if lost.cut => SendError::CutOff,
        (SteeringFailure::NotDelivered, Fault::HostRefused) => SendError::HostRefused,
        (SteeringFailure::NotDelivered, Fault::HostUnavailable) => SendError::HostUnavailable,
        (SteeringFailure::NotDelivered, Fault::Input(why)) => SendError::Refused(why),
        (SteeringFailure::NotDelivered, _) => SendError::NotHandedOver(read.told()),
    }
}

/// A turn that did not end well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnError(Box<Broken>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Broken {
    why: TurnFault,
    also: Aftermath,
    applied: Applied,
    owed: bool,
    waits: bool,
    limit: Option<UsageLimit>,
}

/// What ended a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TurnFault {
    /// The agent was closed first.
    Closed,
    /// The agent stopped by itself after a failure, such as one of another turn,
    /// before this turn ended. Nobody closed it, and it may go on:
    /// [`Agent::send`](crate::handles::Agent::send) says.
    Stopped,
    /// The turn never ran, because the agent was not able to take it.
    NotStarted(StartFault),
    /// The message could not be given to the agent as it is.
    Refused(InputRefusal),
    /// A hook of this program refused the turn before it ran.
    HookRefused(String),
    /// The agent program failed.
    Provider(ProviderFault),
    /// The turn said more than a session keeps.
    OutputLimit,
    /// The turn could not be saved.
    Unsaved(StorageError),
    /// The audit sink did not take a record of the turn.
    Unrecorded,
    /// The turn was cut off, and nothing says how it would have ended.
    Interrupted,
    /// The turn ended this way, and something after it failed: a save, a record
    /// or a hook.
    AfterEnd(ExecutionOutcome),
}

/// Whether `cause` is what ended the message's last turn.
pub(in crate::handles) fn ended_by(record: Option<MessageRecord>, cause: SchedulingCause) -> bool {
    record.is_some_and(|record| record.ending == Some(cause))
}

impl TurnError {
    pub(in crate::handles) fn new(error: &AgentError, record: Option<MessageRecord>) -> Self {
        let Failure {
            first,
            mut also,
            outcome,
        } = Failure::new(error);
        let why = match (outcome, first) {
            (Some(outcome), first) => {
                also = also.after(&first);
                TurnFault::AfterEnd(outcome)
            }
            (None, Fault::Closed) if ended_by(record, SchedulingCause::RunnerStopped) => {
                TurnFault::Stopped
            }
            (None, Fault::Closed) => TurnFault::Closed,
            (
                None,
                first @ (Fault::Provider(_) | Fault::Store(_) | Fault::Audit | Fault::Left(_)),
            ) if record.is_some_and(|record| !record.ran) => {
                TurnFault::NotStarted(start_fault(first))
            }
            (None, Fault::NotReady(phase)) => TurnFault::NotStarted(phase_fault(phase)),
            (None, Fault::Start(why)) => TurnFault::NotStarted(why),
            (None, Fault::Input(why)) => TurnFault::Refused(why),
            (None, first @ Fault::HookBefore(_)) => TurnFault::HookRefused(first.to_string()),
            (None, Fault::Provider(why)) => TurnFault::Provider(why),
            (None, Fault::OutputLimit) => TurnFault::OutputLimit,
            (None, Fault::Store(why)) => TurnFault::Unsaved(why),
            (None, Fault::Audit) => TurnFault::Unrecorded,
            (
                None,
                first @ (Fault::Full
                | Fault::IdTaken
                | Fault::Busy
                | Fault::Unresolved
                | Fault::HostRefused
                | Fault::HostUnavailable
                | Fault::Unanswered
                | Fault::StaleReview
                | Fault::HookAfter(_)
                | Fault::Cut
                | Fault::Left(_)),
            ) => {
                also = also.after(&first);
                TurnFault::Interrupted
            }
        };
        Self(Box::new(Broken {
            why,
            also,
            applied: record.map_or(Applied::Unknown, |record| record.applied),
            owed: record.is_none_or(|record| record.owed),
            waits: error.blocks_immediate_resume(),
            limit: error.usage_limit().cloned().map(UsageLimit::new),
        }))
    }

    /// What ended the turn.
    pub fn why(&self) -> &TurnFault {
        &self.0.why
    }

    /// What failed after that.
    pub fn also(&self) -> &Aftermath {
        &self.0.also
    }

    /// `No` only when the agent never got the message and never will, so it can
    /// be sent again. This and [`Self::owed`] say how it stood when the turn ended.
    pub fn applied(&self) -> Applied {
        self.0.applied
    }

    /// Whether the session still owes the message a turn. Also when nothing is
    /// known of the message; one whose record contradicts itself is not run again.
    /// Sending an owed message again could run it twice, once something resumes what is owed. Starting
    /// an agent on the session does not.
    pub fn owed(&self) -> bool {
        self.0.owed
    }

    /// Whether resuming at once would only fail again, because of a usage limit.
    pub fn waits_before_resume(&self) -> bool {
        self.0.waits
    }

    /// The usage limit the turn hit, if it did.
    pub fn usage_limit(&self) -> Option<&UsageLimit> {
        self.0.limit.as_ref()
    }
}

impl fmt::Display for TurnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.0.why, self.0.also)
    }
}
impl Error for TurnError {}

impl fmt::Display for TurnFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("the agent was closed before the turn ended"),
            Self::Stopped => f.write_str("the agent stopped after a failure before the turn ended"),
            Self::NotStarted(why) => write!(f, "the turn did not run: {why}"),
            Self::Refused(why) => why.fmt(f),
            Self::HookRefused(why) => f.write_str(why),
            Self::Provider(why) => why.fmt(f),
            Self::OutputLimit => f.write_str("the turn said more than a session keeps"),
            Self::Unsaved(why) => f.write_str(&store_sentence(why)),
            Self::Unrecorded => EvidenceFault::Audit.fmt(f),
            Self::Interrupted => f.write_str("the turn was cut off"),
            Self::AfterEnd(outcome) => write!(f, "the turn ended ({outcome:?}), and then failed"),
        }
    }
}

/// Why a review was not answered.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReviewError {
    /// It is not waiting any more: it was answered or withdrawn, or its turn ended.
    NotWaiting,
    /// The answer is not one it takes. It still waits.
    Invalid(String),
    /// The answer did not reach the agent program for certain.
    Undelivered {
        /// What is known of the review now.
        selection: PermissionSelectionState,
        /// What went wrong.
        because: Aftermath,
    },
    /// The audit sink did not take the record of the answer. The agent stops, unless
    /// the review still waits.
    Unrecorded {
        /// What is known of the review now.
        selection: PermissionSelectionState,
    },
    /// The waiting reviews could not be listed, so one may be waiting.
    Unreadable(String),
}

impl ReviewError {
    /// Whether the answer may have been taken.
    pub fn applied(&self) -> Applied {
        match self.selection() {
            PermissionSelectionState::Pending => Applied::No,
            _ => Applied::Unknown,
        }
    }

    /// Whether the review took the answer. `Pending` when it did not, also when it does
    /// not wait any more.
    pub fn selection(&self) -> PermissionSelectionState {
        match self {
            Self::Undelivered { selection, .. } | Self::Unrecorded { selection } => *selection,
            Self::NotWaiting | Self::Invalid(_) | Self::Unreadable(_) => {
                PermissionSelectionState::Pending
            }
        }
    }
}

impl fmt::Display for ReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotWaiting => f.write_str("the review is not waiting any more"),
            Self::Invalid(why) => write!(f, "the review does not take that answer: {why}"),
            Self::Undelivered { because, .. } => {
                f.write_str(match self.applied() {
                    Applied::No => "the review was not answered",
                    Applied::Unknown => "the review's answer may not have arrived",
                })?;
                because.fmt(f)
            }
            Self::Unrecorded { .. } => {
                let what = match self.applied() {
                    Applied::No => "the review was not answered",
                    Applied::Unknown => "the agent stops at this review",
                };
                write!(f, "{what}: {}", EvidenceFault::Audit)
            }
            Self::Unreadable(why) => {
                write!(f, "the waiting reviews could not be read: {why}")
            }
        }
    }
}
impl Error for ReviewError {}

/// `selection` is what is known of the review now.
pub(in crate::handles) fn review_failure(
    error: &AgentError,
    selection: PermissionSelectionState,
) -> ReviewError {
    let Failure { first, also, .. } = Failure::new(error);
    let waits = selection == PermissionSelectionState::Pending;
    match first {
        Fault::StaleReview => ReviewError::NotWaiting,
        Fault::Closed | Fault::NotReady(_) if waits => ReviewError::NotWaiting,
        Fault::Input(InputRefusal::Invalid(why)) if waits => ReviewError::Invalid(why),
        Fault::Audit => ReviewError::Unrecorded { selection },
        first => ReviewError::Undelivered {
            selection,
            because: also.after(&first),
        },
    }
}

/// Nothing says how far a withdrawal came that failed on its way.
pub(in crate::handles) fn withdrawal_failure(error: &AgentError) -> ReviewError {
    review_failure(error, PermissionSelectionState::Unknown)
}

/// The choices were checked before, which leaves one reason to refuse the input.
pub(in crate::handles) fn question_failure(
    error: &AgentError,
    known: PermissionSelectionState,
) -> ReviewError {
    match Failure::new(error).first {
        Fault::Input(_) | Fault::NotReady(_) => ReviewError::NotWaiting,
        _ => review_failure(error, known),
    }
}

/// Everything `error` says, as a list.
pub(in crate::handles) fn aftermath(error: &AgentError) -> Aftermath {
    Failure::new(error).told()
}

/// Why a close is not finished. The report says what was released all the same.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CloseError {
    /// Something could not be released. Closing again tries again.
    Kept {
        /// What is left.
        left: Leftover,
        /// What the close did.
        report: CloseReport,
    },
    /// Everything was released, and a record of the close is missing.
    Unrecorded {
        /// Which record.
        missing: EvidenceFault,
        /// What the close did.
        report: CloseReport,
    },
    /// The close itself was cut short by a failure inside this program.
    Interrupted {
        /// What the close did.
        report: CloseReport,
    },
}

impl CloseError {
    /// Always `Unknown`: a close that failed has still begun.
    pub fn applied(&self) -> Applied {
        Applied::Unknown
    }

    /// What the close did.
    pub fn report(&self) -> &CloseReport {
        match self {
            Self::Kept { report, .. }
            | Self::Unrecorded { report, .. }
            | Self::Interrupted { report } => report,
        }
    }
}

impl fmt::Display for CloseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kept { left, report } => {
                write!(f, "the agent is not closed: {left}{}", report.also())
            }
            Self::Unrecorded { missing, report } => {
                write!(f, "the agent is closed, and {missing}{}", report.also())
            }
            Self::Interrupted { report } => {
                write!(f, "the close was cut short{}", report.also())
            }
        }
    }
}
impl Error for CloseError {}

/// `error` is what the close failed with, `left` what it kept, and `forced`
/// whether the program had to be killed.
pub(in crate::handles) fn close_failure(
    error: &AgentError,
    left: Option<Leftover>,
    forced: bool,
) -> CloseError {
    let Failure { first, also, .. } = Failure::new(error);
    let report = CloseReport::new(left.is_none(), forced, also.after(&first));
    match (left, first) {
        (Some(left), _) => CloseError::Kept { left, report },
        (None, Fault::Store(_)) => CloseError::Unrecorded {
            missing: EvidenceFault::Store,
            report,
        },
        (None, Fault::Audit) => CloseError::Unrecorded {
            missing: EvidenceFault::Audit,
            report,
        },
        (None, _) => CloseError::Interrupted { report },
    }
}
