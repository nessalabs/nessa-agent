use super::super::{ConversationService, ExportAdmission, ExportHoldFailure, Halt, Submissions};
use crate::application::ConversationError;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use std::time::Duration;
use tokio::sync::RwLockReadGuard;
use uuid::Uuid;

const APP_CALLS_SETTLE: Duration = Duration::from_secs(10);
const SERVICE_TASKS_DRAIN: Duration = Duration::from_millis(250);

impl ConversationService {
    pub(in crate::application::service) async fn retired(&self) {
        let mut retired = self.inner.retired.subscribe();
        let _ = retired.wait_for(|retired| *retired).await;
    }

    pub(in crate::application::service) async fn admit(
        &self,
    ) -> Result<RwLockReadGuard<'_, ()>, Halt> {
        let permit = self.inner.admission.read().await;
        if self.inner.retirement.get().is_some() {
            return Err(Halt::Retired);
        }
        Ok(permit)
    }

    pub async fn hold_for_export(&self) -> Result<ExportAdmission, ExportHoldFailure> {
        if self.inner.retirement.get().is_some() {
            return Err(ExportHoldFailure::Retired);
        }
        let guard = self.inner.admission.clone().write_owned().await;
        if self.inner.retirement.get().is_some() || *self.inner.retired.borrow() {
            drop(guard);
            return Err(ExportHoldFailure::Retired);
        }
        Ok(ExportAdmission {
            _guard: guard,
            retired: self.inner.retired.subscribe(),
        })
    }

    pub async fn shutdown(&self) -> Result<(), ConversationError> {
        self.retire("server_shutdown", &Uuid::new_v4().to_string())
            .await?;
        self.close_store().await
    }

    pub async fn close_store(&self) -> Result<(), ConversationError> {
        self.inner
            .storage
            .shutdown()
            .await
            .map_err(ConversationError::Storage)
    }

    pub async fn stop_active_agents(&self) -> Result<(), ConversationError> {
        let actor = self.inner.retirement.get().cloned().unwrap_or_else(|| {
            ActionContext::new("gateway", "desktop_quit", Uuid::new_v4().to_string())
                .expect("gateway attribution")
        });
        self.inner.stops.send_modify(|count| *count += 1);
        self.close_agents(&actor, Submissions::Admitted).await
    }

    pub async fn retire(&self, reason: &str, request_id: &str) -> Result<(), ConversationError> {
        let proposed = ActionContext::new("gateway", reason, request_id)
            .map_err(|_| ConversationError::InvalidInput)?;
        self.retire_with_context(proposed).await
    }

    pub async fn retire_with_context(
        &self,
        proposed: ActionContext,
    ) -> Result<(), ConversationError> {
        let actor = self.inner.retirement.get_or_init(|| proposed);
        self.inner.retired.send_replace(true);
        self.inner.stops.send_modify(|count| *count += 1);
        let admission = nessa_timer::clock::timeout(
            std::time::Duration::from_secs(10),
            self.inner.admission.write(),
        )
        .await;
        let retired = match admission {
            Ok(_exclusive) => self.close_agents(actor, Submissions::Drained).await,
            Err(_) => {
                let cleanup_error = self
                    .close_agents(actor, Submissions::Drained)
                    .await
                    .err()
                    .map(Box::new);
                Err(ConversationError::RetirementAdmission { cleanup_error })
            }
        };
        let gateway = super::super::sending::background_tasks::CommandStop::Gateway;
        let (are_app_calls_finished, (), background) = tokio::join!(
            self.app_calls_finished(APP_CALLS_SETTLE),
            self.inner.ending.provider_sessions.settled(),
            self.stop_background_tasks(gateway, actor),
        );
        if !are_app_calls_finished {
            tracing::warn!("MCP App calls were still running when the gateway stopped");
        }
        let _ = self.inner.tasks.drain(SERVICE_TASKS_DRAIN).await;
        if let Err(error) = background {
            tracing::error!(?error, "background task cleanup remains unconfirmed");
            return retired.and(Err(ConversationError::Unavailable));
        }
        retired
    }

    #[cfg(any(target_os = "macos", target_os = "linux", test))]
    pub async fn owns_unreleased_resources(&self) -> bool {
        let slots: Vec<_> = self
            .inner
            .conversations
            .lock()
            .await
            .values()
            .cloned()
            .collect();
        for slot in slots {
            let holds = match slot.value.get() {
                None => true,
                Some(Ok(live)) => {
                    live.agent.state().may_hold_program() || live.lease.cleanup().is_none()
                }
                Some(Err(_)) => !slot.acquisition.can_retire(),
            };
            if holds {
                return true;
            }
        }
        self.inner.ending.provider_sessions.cleanup_outstanding()
            || self.background_resources_unreleased().await
    }

    pub fn is_retiring(&self) -> bool {
        self.inner.retirement.get().is_some()
    }

    #[cfg(any(target_os = "macos", target_os = "linux", test))]
    pub fn retirement_cause(&self) -> Option<ActionContext> {
        self.inner.retirement.get().cloned()
    }
}
