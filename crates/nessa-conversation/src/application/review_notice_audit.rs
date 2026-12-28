use super::AccessDecision;
use crate::domain::Conversation;
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::{executions::ExecutionId, permissions::PermissionId};
use nessa_auth_ports::{
    application::ports::AccessSnapshot, domain::AuthContext, domain::MembershipRole, domain::Owner,
};
use nessa_conversation_core::ConversationId;
use std::{
    future::Future,
    panic::AssertUnwindSafe,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::{oneshot, Notify, OwnedSemaphorePermit, Semaphore};

const MAX_ATTEMPTS: usize = 32;
const ATTEMPT_BUDGET_MS: u64 = 5_000;

#[derive(Debug, PartialEq, Eq)]
pub struct ReviewNoticeAuditRecord {
    conversation_id: ConversationId,
    owner: Owner,
    deleted: bool,
    execution_id: ExecutionId,
    permission_id: PermissionId,
    recipient: AuthContext,
    membership: MembershipRole,
    authority_revision: u64,
    cause: ReviewNoticeAuditCause,
    decision: AccessDecision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewNoticeAuditCause {
    SnapshotRefresh,
}

impl ReviewNoticeAuditRecord {
    pub(super) fn new(
        conversation: &Conversation,
        execution_id: ExecutionId,
        permission_id: PermissionId,
        recipient: &AuthContext,
        current: &AccessSnapshot,
        cause: ReviewNoticeAuditCause,
        decision: AccessDecision,
    ) -> Self {
        Self {
            conversation_id: conversation.id().clone(),
            owner: conversation.owner().clone(),
            deleted: conversation.deletion().is_some(),
            execution_id,
            permission_id,
            recipient: recipient.clone(),
            membership: current.membership.role(),
            authority_revision: current.revision,
            cause,
            decision,
        }
    }

    pub fn conversation_id(&self) -> &ConversationId {
        &self.conversation_id
    }
    pub fn owner(&self) -> &Owner {
        &self.owner
    }
    pub fn deleted(&self) -> bool {
        self.deleted
    }
    pub fn execution_id(&self) -> &ExecutionId {
        &self.execution_id
    }
    pub fn permission_id(&self) -> &PermissionId {
        &self.permission_id
    }
    pub fn recipient(&self) -> &AuthContext {
        &self.recipient
    }
    pub fn membership(&self) -> MembershipRole {
        self.membership
    }
    pub fn authority_revision(&self) -> u64 {
        self.authority_revision
    }
    pub fn cause(&self) -> ReviewNoticeAuditCause {
        self.cause
    }
    pub fn decision(&self) -> &AccessDecision {
        &self.decision
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewNoticeAuditFailure {
    Unavailable,
    TimedOut,
    Panicked,
}

pub trait ReviewNoticeAudit: Send + Sync {
    fn record(
        &self,
        record: Arc<ReviewNoticeAuditRecord>,
    ) -> Pin<Box<dyn Future<Output = Result<(), ReviewNoticeAuditFailure>> + Send + '_>>;
}

pub type ReviewNoticeSleep = Pin<Box<dyn Future<Output = ()> + Send>>;

pub trait ReviewNoticeClock: Send + Sync {
    fn now(&self) -> u64;
    fn sleep_until(&self, deadline: u64) -> ReviewNoticeSleep;
}

pub struct ReviewNoticeAuditor {
    audit: Arc<dyn ReviewNoticeAudit>,
    clock: Arc<dyn ReviewNoticeClock>,
    attempts: Arc<Semaphore>,
    pending: Arc<PendingAudits>,
}

impl ReviewNoticeAuditor {
    pub fn new(audit: Arc<dyn ReviewNoticeAudit>, clock: Arc<dyn ReviewNoticeClock>) -> Self {
        Self {
            audit,
            clock,
            attempts: Arc::new(Semaphore::new(MAX_ATTEMPTS)),
            pending: Arc::new(PendingAudits::default()),
        }
    }

    pub async fn admit(&self) -> Result<ReviewNoticeAuditAdmission, ReviewNoticeAuditFailure> {
        let attempt = async {
            let deadline = self.clock.now().saturating_add(ATTEMPT_BUDGET_MS);
            let permit = tokio::select! { biased;
                permit = self.attempts.clone().acquire_owned() => permit.map_err(|_| ReviewNoticeAuditFailure::Unavailable)?,
                () = self.clock.sleep_until(deadline) => return Err(ReviewNoticeAuditFailure::TimedOut),
            };
            let mut state = self
                .pending
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if state.closed {
                return Err(ReviewNoticeAuditFailure::Unavailable);
            }
            state.active += 1;
            Ok(ReviewNoticeAuditAdmission {
                audit: self.audit.clone(),
                clock: self.clock.clone(),
                attempt: PendingAudit {
                    pending: self.pending.clone(),
                    unacknowledged: false,
                    _permit: permit,
                },
            })
        };
        contain_failure(attempt).await
    }
    pub fn close(&self) {
        self.pending
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .closed = true;
        self.attempts.close();
        self.pending.changed.notify_waiters();
    }

    pub async fn drain(&self) -> Result<(), ReviewNoticeAuditFailure> {
        loop {
            let changed = self.pending.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            {
                let state = self
                    .pending
                    .state
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if state.closed && state.active == 0 {
                    return state.failure.map_or(Ok(()), Err);
                }
            }
            changed.await;
        }
    }

    pub fn expire(&self) -> ReviewNoticeAuditFailure {
        let mut state = self
            .pending
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *state
            .failure
            .get_or_insert(ReviewNoticeAuditFailure::TimedOut)
    }
}

pub struct ReviewNoticeAuditAdmission {
    audit: Arc<dyn ReviewNoticeAudit>,
    clock: Arc<dyn ReviewNoticeClock>,
    attempt: PendingAudit,
}

impl ReviewNoticeAuditAdmission {
    pub fn record(
        mut self,
        record: Arc<ReviewNoticeAuditRecord>,
    ) -> impl Future<Output = Result<(), ReviewNoticeAuditFailure>> + Send {
        let (send, receive) = oneshot::channel();
        self.attempt.unacknowledged = true;
        tokio::spawn(async move {
            let attempt = async {
                let deadline = self.clock.now().saturating_add(ATTEMPT_BUDGET_MS);
                tokio::select! { biased;
                    result = self.audit.record(record) => result,
                    () = self.clock.sleep_until(deadline) => Err(ReviewNoticeAuditFailure::TimedOut),
                }
            };
            let result = contain_failure(attempt).await;
            self.attempt.finish(result);
            if let Err(failure) = result {
                tracing::error!(?failure, "review-notice policy audit was not acknowledged");
            }
            let _ = send.send(result);
        });
        async move {
            receive
                .await
                .unwrap_or(Err(ReviewNoticeAuditFailure::Unavailable))
        }
    }
}

#[derive(Default)]
struct PendingAudits {
    state: Mutex<PendingAuditState>,
    changed: Notify,
}

#[derive(Default)]
struct PendingAuditState {
    closed: bool,
    active: usize,
    failure: Option<ReviewNoticeAuditFailure>,
}

struct PendingAudit {
    pending: Arc<PendingAudits>,
    unacknowledged: bool,
    _permit: OwnedSemaphorePermit,
}
impl PendingAudit {
    fn finish(mut self, result: Result<(), ReviewNoticeAuditFailure>) {
        if let Err(failure) = result {
            self.pending
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .failure
                .get_or_insert(failure);
        }
        self.unacknowledged = false;
    }
}
impl Drop for PendingAudit {
    fn drop(&mut self) {
        {
            let mut state = self
                .pending
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if self.unacknowledged {
                state
                    .failure
                    .get_or_insert(ReviewNoticeAuditFailure::Unavailable);
            }
            state.active -= 1;
        }
        self.pending.changed.notify_waiters();
    }
}

async fn contain_failure<T>(
    attempt: impl Future<Output = Result<T, ReviewNoticeAuditFailure>>,
) -> Result<T, ReviewNoticeAuditFailure> {
    match AssertUnwindSafe(attempt).catch_unwind().await {
        Ok(result) => result,
        Err(payload) => {
            std::mem::forget(payload);
            Err(ReviewNoticeAuditFailure::Panicked)
        }
    }
}
