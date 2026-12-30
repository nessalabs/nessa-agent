pub(super) mod close;
pub(super) mod delete;
pub(super) mod parent_stop;
pub(super) mod parking;
pub(super) mod retire;
mod running_work;

use super::MAX_AGENTS_ASKED_AT_ONCE;
use crate::application::provider_sessions::ProviderSessionErasers;
use crate::application::retries::DeletionRetries;
use crate::application::ConversationDeletionAudit;
use nessa_session_view::fence_capture::FenceCapture;
use std::sync::Arc;
use tokio::sync::Semaphore;

pub(super) struct EndingState {
    deletion_audit: Arc<dyn ConversationDeletionAudit>,
    provider_sessions: ProviderSessionErasers,
    retries: Arc<DeletionRetries>,
    agents_asked: Arc<Semaphore>,
    fence_capture: Option<Arc<dyn FenceCapture>>,
}

impl EndingState {
    pub(super) fn new(
        deletion_audit: Arc<dyn ConversationDeletionAudit>,
        provider_sessions: ProviderSessionErasers,
        fence_capture: Option<Arc<dyn FenceCapture>>,
    ) -> Self {
        Self {
            deletion_audit,
            provider_sessions,
            retries: Arc::new(DeletionRetries::default()),
            agents_asked: Arc::new(Semaphore::new(MAX_AGENTS_ASKED_AT_ONCE)),
            fence_capture,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/deletion.rs"]
mod deletion_tests;
