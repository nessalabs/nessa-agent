use crate::application::{ConversationError, RevisionHold, ShareGrants};
use nessa_agent_ports::agent_execution::executions::{AfterSaveCheck, AfterSaveRefusal};
use nessa_conversation_core::ConversationId;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::OwnedMutexGuard;

pub(super) struct ReleaseAnswer(pub(super) std::sync::Mutex<Option<OwnedMutexGuard<()>>>);

impl AfterSaveCheck for ReleaseAnswer {
    fn after_save(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + '_>> {
        Box::pin(async move {
            drop(
                self.0
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take(),
            );
            Ok(())
        })
    }

    fn provider_operation_started(&self) {}
}

pub(super) struct ConfirmSavedGrant {
    pub(super) hold: std::sync::Mutex<Option<RevisionHold>>,
    pub(super) grants: Arc<dyn ShareGrants>,
    pub(super) id: ConversationId,
    pub(super) receiver: String,
    pub(super) revision: u64,
}

impl AfterSaveCheck for ConfirmSavedGrant {
    fn after_save<'a>(
        &'a self,
    ) -> Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + 'a>> {
        Box::pin(async move {
            drop(
                self.hold
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take(),
            );
            match self
                .grants
                .hold_revision(&self.id, &self.receiver, self.revision)
                .await
            {
                Ok(again) => {
                    *self
                        .hold
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(again);
                    Ok(())
                }
                Err(ConversationError::Revoked) => Err(AfterSaveRefusal::Refused),
                Err(_) => Err(AfterSaveRefusal::Unavailable),
            }
        })
    }

    fn provider_operation_started(&self) {
        drop(
            self.hold
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take(),
        );
    }
}
