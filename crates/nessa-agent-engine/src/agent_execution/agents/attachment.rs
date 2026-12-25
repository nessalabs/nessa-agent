//! Public provider-attachment commands and read-only lifecycle projections.

use super::{lifecycle::SessionLifecycle, AgentError};
use crate::agent_execution::caller_wake::{contain_caller_wake, CallerWaiter};
use crate::agent_execution::permissions::ActionContext;
use nessa_agent_domain::agent_execution::sessions::AttachmentCause;
use std::sync::Weak;
use tokio::sync::watch;

/// Who may authorize a provider attachment attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttachmentRequest {
    /// A host-verified caller requested initial attachment or restoration.
    CallerRequested(ActionContext),
    /// The existing lifecycle requested recovery after an automatic stop.
    AutomaticRecovery,
}

/// Single-use authority to start one lifecycle generation's attachment.
#[must_use = "an attachment authorization must be started or deliberately dropped"]
pub struct AttachmentAuthorization {
    pub(super) id: u64,
    pub(super) work_generation: u64,
    pub(super) attachment_generation: u64,
    pub(super) cause: AttachmentCause,
    pub(super) actor: Option<ActionContext>,
    pub(super) owner: Weak<SessionLifecycle>,
    pub(super) cancelled: watch::Receiver<bool>,
    pub(super) consumed: bool,
}
impl AttachmentAuthorization {
    /// Observe invalidation of this exact authorization without consuming it.
    ///
    /// A readiness gate may select this future against its own completion and
    /// still pass the authorization to [`Agent::start_attachment`](super::Agent::start_attachment)
    /// when readiness wins. Closing another lifecycle generation cannot wake it.
    pub fn cancellation(&self) -> AttachmentCancellation {
        AttachmentCancellation {
            generation: self.attachment_generation,
            cancelled: self.cancelled.clone(),
        }
    }
}
impl Drop for AttachmentAuthorization {
    fn drop(&mut self) {
        if !self.consumed {
            if let Some(owner) = self.owner.upgrade() {
                owner.abandon_attachment_authorization(self);
            }
        }
    }
}

/// Generation-bound invalidation wait for an attachment authorization.
pub struct AttachmentCancellation {
    generation: u64,
    cancelled: watch::Receiver<bool>,
}
impl AttachmentCancellation {
    /// Complete when the exact authorization is fenced by close or abandonment.
    ///
    /// The fence is published by the close or abandonment itself. A panic
    /// raised by the polling task's `Waker` is logged and loses that one wake;
    /// it does not interrupt that close. See "Caller wakers" in
    /// docs/agent_execution/lifecycle.md.
    pub async fn wait(self) {
        let Self {
            generation,
            mut cancelled,
        } = self;
        let waiter = CallerWaiter::AttachmentCancellation { generation };
        contain_caller_wake(waiter, async move {
            while !*cancelled.borrow() {
                if cancelled.changed().await.is_err() {
                    break;
                }
            }
        })
        .await
    }
}

/// Join handle for one Agent-owned attachment attempt.
#[derive(Clone)]
#[must_use = "inspect attachment settlement or intentionally leave it Agent-owned"]
pub struct AttachmentWait {
    pub(super) generation: u64,
    pub(super) result: watch::Receiver<Option<Result<(), AgentError>>>,
}
impl AttachmentWait {
    /// Wait for attachment publication or its typed failure.
    ///
    /// Dropping this wait does not cancel provider startup or cleanup. The
    /// result is published by the Agent's attachment task. A panic raised by
    /// the polling task's `Waker` is logged and loses that one wake; the
    /// result stays retained for the next poll. See "Caller wakers" in
    /// docs/agent_execution/lifecycle.md.
    pub async fn wait(self) -> Result<(), AgentError> {
        let Self {
            generation,
            mut result,
        } = self;
        contain_caller_wake(CallerWaiter::Attachment { generation }, async move {
            loop {
                if let Some(settled) = result.borrow().clone() {
                    return settled;
                }
                if result.changed().await.is_err() {
                    return Err(AgentError::CleanupUncertain);
                }
            }
        })
        .await
    }
}
