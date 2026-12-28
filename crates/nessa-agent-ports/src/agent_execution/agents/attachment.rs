//! What is known about a provider attachment: its phase, and why it failed.

use super::AgentError;
use nessa_agent_domain::agent_execution::sessions::AttachmentCause;

/// Stable failure category for product lifecycle projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentFailureCode {
    /// Mandatory attachment-attempt audit was not acknowledged.
    Audit,
    /// The provider could not open or restore its context.
    Provider,
    /// Durable provider-context publication failed.
    Storage,
    /// Provider resource release could not be confirmed.
    Cleanup,
    /// The agent is not offered where the conversation runs, so it was never
    /// started (see [`AgentError::AgentUnavailable`]).
    AgentUnavailable,
    /// The provider refused to restore the conversation's saved native
    /// session (see [`AgentError::ContextNotRestored`]). It stays failed until
    /// an opening succeeds or the person starts fresh.
    ContextNotRestored,
    /// The agent's process ended before it answered `initialize`, with the
    /// exit status the host read (see [`AgentError::AgentExited`]).
    AgentExited(AgentExit),
}

/// How an agent's process ended, as the operating system reported it. At
/// most one of the two is known: a process that exited has a code, one that
/// a signal ended has the signal's number, and either may be unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgentExit {
    /// The process's exit code, when it exited on its own.
    pub code: Option<i32>,
    /// The number of the signal that ended it, on Unix.
    pub signal: Option<i32>,
}

impl AgentExit {
    /// The exit the operating system reported for a finished process.
    pub fn from_status(status: std::process::ExitStatus) -> Self {
        #[cfg(unix)]
        let signal = std::os::unix::process::ExitStatusExt::signal(&status);
        #[cfg(not(unix))]
        let signal = None;
        Self {
            code: status.code(),
            signal,
        }
    }
}

/// Current provider attachment phase. This grants no operation authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentPhase {
    /// No provider attachment is active or starting.
    Absent,
    /// A generation-bound authorization is waiting for the host readiness gate.
    Waiting,
    /// One Agent-owned attachment task is running.
    Starting,
    /// The current lifecycle generation has a usable provider attachment.
    Attached,
    /// The most recent attempt failed with the supplied stable category.
    Failed(AttachmentFailureCode),
}

/// Atomic read projection of attachment phase and its matching diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachmentStatus {
    phase: AttachmentPhase,
    failure: Option<AttachmentFailure>,
    evidence_failure: Option<AttachmentFailure>,
}
impl AttachmentStatus {
    pub(crate) fn new(
        phase: AttachmentPhase,
        failure: Option<AttachmentFailure>,
        evidence_failure: Option<AttachmentFailure>,
    ) -> Self {
        debug_assert_eq!(
            matches!(phase, AttachmentPhase::Failed(_)),
            failure.is_some()
        );
        Self {
            phase,
            failure,
            evidence_failure,
        }
    }
    /// Current lifecycle phase.
    pub fn phase(&self) -> AttachmentPhase {
        self.phase
    }
    /// Matching bounded diagnostic, present exactly for [`AttachmentPhase::Failed`].
    pub fn failure(&self) -> Option<&AttachmentFailure> {
        self.failure.as_ref()
    }
    /// Late mandatory-evidence failure retained independently of current authority.
    pub fn evidence_failure(&self) -> Option<&AttachmentFailure> {
        self.evidence_failure.as_ref()
    }
}

/// Bounded diagnostic retained for the failed attachment phase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachmentFailure {
    code: AttachmentFailureCode,
    generation: u64,
    cause: AttachmentCause,
    error: AgentError,
}
impl AttachmentFailure {
    pub(crate) fn new(
        code: AttachmentFailureCode,
        generation: u64,
        cause: AttachmentCause,
        error: AgentError,
    ) -> Self {
        Self {
            code,
            generation,
            cause,
            error: error.bounded(),
        }
    }
    /// Stable category suitable for protocol projection.
    pub fn code(&self) -> AttachmentFailureCode {
        self.code
    }
    /// Attachment generation whose outcome failed.
    pub fn generation(&self) -> u64 {
        self.generation
    }
    /// Authorized lifecycle cause retained with this failure.
    pub fn cause(&self) -> AttachmentCause {
        self.cause
    }
    /// Bounded diagnostic. It carries no admission or cleanup authority.
    pub fn error(&self) -> &AgentError {
        &self.error
    }
}
