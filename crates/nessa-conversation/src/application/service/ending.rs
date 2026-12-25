pub(super) mod close;
pub(super) mod delete;
pub(super) mod parent_stop;
pub(super) mod parking;
pub(super) mod retire;

use super::MAX_AGENTS_ASKED_AT_ONCE;
use crate::application::provider_sessions::ProviderSessionErasers;
use crate::application::retries::DeletionRetries;
use crate::application::ConversationDeletionAudit;
use nessa_session_view::fence_capture::FenceCapture;
use std::sync::{Arc, OnceLock};
use tokio::sync::Semaphore;

pub(super) struct EndingState {
    deletion_audit: Arc<dyn ConversationDeletionAudit>,
    /// Who is asked to delete an agent's own record of a provider session.
    provider_sessions: ProviderSessionErasers,
    /// Deletions this run left unfinished for a reason that can change while
    /// it runs, carried on by it.
    retries: Arc<DeletionRetries>,
    /// Permits for asking agents about their own record of a session.
    agents_asked: Arc<Semaphore>,
    /// The deletion inventory, asked after a tombstone commits. Unbound, a
    /// delete still fences and finishes; the inventory is unchanged.
    fence_capture: Arc<OnceLock<Arc<dyn FenceCapture>>>,
}

impl EndingState {
    pub(super) fn new(
        deletion_audit: Arc<dyn ConversationDeletionAudit>,
        provider_sessions: ProviderSessionErasers,
    ) -> Self {
        Self {
            deletion_audit,
            provider_sessions,
            retries: Arc::new(DeletionRetries::default()),
            agents_asked: Arc::new(Semaphore::new(MAX_AGENTS_ASKED_AT_ONCE)),
            fence_capture: Arc::new(OnceLock::new()),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/deletion.rs"]
mod deletion_tests;
