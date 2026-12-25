use crate::agent_execution::agents::AgentError;
use crate::agent_execution::permissions::ActionContext;
use crate::agent_execution::providers::ApprovalMode;
use nessa_agent_domain::agent_execution::executions::{HostTurnFacts, Initiation};
use nessa_agent_ports::agent_execution::executions::{AdmissionNotice, AfterSaveCheck};
use std::fmt;
use std::sync::Arc;

/// Who submits a turn: the caller the host verified, and how the turn was
/// started. The SDK saves both with the turn and compares both on retry; a
/// retry with a different context or initiation is a different submission.
/// Construction checks nothing: the host has already verified both.
///
/// A check attached with [`Self::with_after_save`] is not part of that
/// identity. [`Agent::steer`](crate::handles::Agent::steer)
/// calls it after the input is durable and before the turn is injected into
/// the provider or queued for a later boundary. When the agent cannot take a
/// message into a turn that runs, `steer` queues the message and does not call
/// it. Dropping the submitter without that call drops the check. [`Agent::send`](crate::handles::Agent::send)
/// does not call it.
///
/// A notice attached with [`Self::when_admitted`] is not part of that
/// identity either. A fresh queue admission calls it once, while the
/// scheduler lock is still held, before the runner is started. A recovered
/// retry does not call it. [`Agent::steer`](crate::handles::Agent::steer)
/// calls it only when it queues the message because the agent cannot take one
/// into a turn that runs.
#[derive(Clone)]
pub struct Submitter {
    /// Caller attribution verified by the host. Audit, scheduling and queue
    /// evidence keep this alone.
    pub context: ActionContext,
    /// Whether the owner or a share grant started the turn, and whether its
    /// tools were checked. Saved only on the turn's own record.
    pub initiation: Initiation,
    /// What the host fixed about the turn at admission, saved on the turn's
    /// record and compared on retry like the initiation. `None` unless set
    /// with [`Self::with_host_facts`].
    pub host_facts: Option<HostTurnFacts>,
    /// Host check run by [`Agent::steer`](crate::handles::Agent::steer)
    /// after the save and before injection, when the agent can take a message
    /// into a turn that runs. Absent for a turn the host does not re-check.
    /// Not compared on retry.
    pub(crate) after_save: Option<Arc<dyn AfterSaveCheck>>,
    /// The approval mode the turn must run at, checked at admission against
    /// the mode the agent would run it at. Not compared on retry.
    pub(crate) approval_mode: Option<ApprovalMode>,
    /// Called once on a fresh queue admission, before the runner starts.
    /// Not compared on retry. Absent when the host has nothing to arm.
    pub(crate) admission: Option<Arc<dyn AdmissionNotice>>,
}

impl Submitter {
    /// A turn started by `initiation` through `context`.
    ///
    /// No [`AfterSaveCheck`] is attached. `context` is the caller the host
    /// verified. `initiation` is the owner or the share grant, and whether
    /// its tools were checked.
    pub fn new(context: ActionContext, initiation: Initiation) -> Self {
        Self {
            context,
            initiation,
            host_facts: None,
            after_save: None,
            approval_mode: None,
            admission: None,
        }
    }

    /// A turn the conversation's owner submits through `context`; its tools
    /// are not checked.
    pub fn owner(context: ActionContext) -> Self {
        Self::new(context, Initiation::owner())
    }

    /// Save `facts` with the turn. A successor turn of it carries the same
    /// facts; a retry with other facts is a different submission
    /// ([`AgentError::SubmissionConflict`]).
    pub fn with_host_facts(mut self, facts: Option<HostTurnFacts>) -> Self {
        self.host_facts = facts;
        self
    }

    /// Re-check `check` after this steer is saved and before it is injected.
    ///
    /// Replaces a check already attached. The SDK keeps the `Arc` until
    /// `steer` finishes or the submitter is dropped, whichever is later for
    /// the clones it makes. One call of [`AfterSaveCheck::after_save`] is
    /// the decision; later clones do not ask again unless the host's check
    /// does.
    pub fn with_after_save(mut self, check: Arc<dyn AfterSaveCheck>) -> Self {
        self.after_save = Some(check);
        self
    }

    /// Admit this turn only where it runs at `mode`.
    ///
    /// Require the preset of the configuration that accepts this input.
    /// Native steering uses the active invocation's configured provider; after
    /// a NextTurn model change this can differ from
    /// [`Settings::approval_mode`](crate::handles::Settings::approval_mode).
    /// A new queued invocation uses the current configured provider instead.
    /// A mismatch returns
    /// [`AgentError::ApprovalModeChanged`](crate::agent_execution::agents::AgentError::ApprovalModeChanged).
    /// Fresh admission refuses before saving. If native steering explicitly
    /// requires an independent prompt, the attempted steering record can already
    /// be saved, but the current preset is checked before queue ownership or its
    /// admission audit. Exact saved retries recover their original receipt first.
    pub fn with_approval_mode(mut self, mode: ApprovalMode) -> Self {
        self.approval_mode = Some(mode);
        self
    }

    /// Run `notice` once when this submission is freshly queued.
    ///
    /// Replaces a notice already attached. The call happens on the admission
    /// task, still holding the scheduler lock, before
    /// [`Agent::send`](crate::handles::Agent::send)
    /// starts the runner, so a reader cannot observe the turn's reply before
    /// the notice has returned. A recovered retry does not call it. The notice
    /// is not part of retry identity.
    pub fn when_admitted(mut self, notice: Arc<dyn AdmissionNotice>) -> Self {
        self.admission = Some(notice);
        self
    }

    /// Whether a turn the agent would run at `mode` is one this submitter
    /// may be admitted for.
    pub(crate) fn admits(&self, mode: Option<ApprovalMode>) -> Result<(), AgentError> {
        match self.approval_mode {
            Some(required) if mode != Some(required) => Err(AgentError::ApprovalModeChanged),
            _ => Ok(()),
        }
    }
}

impl PartialEq for Submitter {
    fn eq(&self, other: &Self) -> bool {
        self.context == other.context && self.initiation == other.initiation
    }
}

impl Eq for Submitter {}

impl fmt::Debug for Submitter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Submitter")
            .field("context", &self.context)
            .field("initiation", &self.initiation)
            .field("after_save", &self.after_save.is_some())
            .field("approval_mode", &self.approval_mode)
            .field("admission", &self.admission.is_some())
            .finish()
    }
}
