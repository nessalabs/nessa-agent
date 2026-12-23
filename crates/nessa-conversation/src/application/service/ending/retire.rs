use super::super::ConversationService;
use super::super::ExportAdmission;
use super::super::ExportHoldFailure;
use super::super::Halt;
use super::super::Submissions;
use crate::application::ConversationError;
use futures_util::FutureExt;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_projection::IntoView;
use std::time::Duration;
use tokio::sync::RwLockReadGuard;
use uuid::Uuid;

/// How long a stopping gateway waits for every MCP App call to record its
/// last step.
const APP_CALLS_SETTLE: Duration = Duration::from_secs(10);

impl ConversationService {
    /// Resolves once this service is retired, at once if it already is.
    pub(in crate::application::service) async fn retired(&self) {
        let mut retired = self.inner.retired.subscribe();
        // The sender lives in `inner`, which `self` holds, so this cannot close.
        let _ = retired.wait_for(|retired| *retired).await;
    }

    /// Admission, refused only when the gateway is retiring.
    pub(in crate::application::service) async fn admit(
        &self,
    ) -> Result<RwLockReadGuard<'_, ()>, Halt> {
        let permit = self.inner.admission.read().await;
        if self.inner.retirement.get().is_some() {
            return Err(Halt::Retired);
        }
        Ok(permit)
    }

    /// Join admitted commands and hold admission until the returned guard
    /// drops. Retirement before the hold, or signaled while waiting for it,
    /// aborts and releases. This is the export cut's lease: reversible,
    /// unlike [`Self::retire`].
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

    /// Stop admission and join every initialized or initializing owner before process exit.
    pub async fn shutdown(&self) -> Result<(), ConversationError> {
        self.retire("server_shutdown", &Uuid::new_v4().to_string())
            .await?;
        self.inner
            .storage
            .shutdown()
            .await
            .map_err(ConversationError::Storage)
    }

    /// Local desktop policy: stop work without stopping admission or the gateway.
    pub async fn stop_active_agents(&self) -> Result<(), ConversationError> {
        let actor = self.inner.retirement.get().cloned().unwrap_or_else(|| {
            ActionContext::new("gateway", "desktop_quit", Uuid::new_v4().to_string())
                .expect("gateway attribution")
        });
        // Same signal as retirement, for the same reason: an opening parked on
        // the runtime would otherwise hold this pass for its full per-owner
        // budget and then launch a provider nothing is left to close. Admission
        // stays open, so the count is bumped and nothing is fenced — a
        // conversation stopped this way can be opened again.
        self.inner.stops.send_modify(|count| *count += 1);
        // Admission stays open, so a submission can be between its last check
        // and its enqueue when this pass comes: each owner's stop waits for the
        // conversation's submission lock first (#528).
        self.close_agents(&actor, Submissions::Admitted).await
    }

    /// Permanently fence new operations, join admitted commands, then stop owned agents.
    /// The caller supplies the automatic lifecycle cause and stable transaction correlation.
    pub async fn retire(&self, reason: &str, request_id: &str) -> Result<(), ConversationError> {
        let proposed = ActionContext::new("gateway", reason, request_id)
            .map_err(|_| ConversationError::InvalidInput)?;
        self.retire_with_context(proposed).await
    }

    /// Restore an already validated lifecycle fence with its original attribution.
    pub async fn retire_with_context(
        &self,
        proposed: ActionContext,
    ) -> Result<(), ConversationError> {
        let actor = self.inner.retirement.get_or_init(|| proposed);
        self.inner.retired.send_replace(true);
        // Before waiting for exclusive admission, not after: a request parked
        // waiting for the runtime holds a shared admission guard, and this is
        // what tells it to stop so that guard can be released. The fence itself
        // is `retirement`, set above; this only wakes the waiters.
        self.inner.stops.send_modify(|count| *count += 1);
        // Close can interrupt an admitted provider control. If admission cannot
        // drain, still attempt every owner, but retain that uncertainty and never
        // acknowledge retirement. A later request joins the retained ownership.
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
        // Each app call runs on a task of its own, and records its last step
        // there: a review withdrawn as its conversation ended, a call sent
        // that its server's stop ended. The runtime that ends after this
        // would cut those records short.
        if !self.app_calls_finished(APP_CALLS_SETTLE).await {
            tracing::warn!("MCP App calls were still running when the gateway stopped");
        }
        // Deletions whose agents were being asked when retirement ended them
        // are still stopping those agents on tasks of their own; the runtime
        // that ends after this would cut them short and leave what they made
        // behind. Each binding bounds its own wait
        // (`retirement_waits_for_abandoned_agent_deletions_to_settle`).
        self.inner.provider_sessions.settled().await;
        let background = self
            .stop_background_tasks(
                super::super::sending::background_tasks::CommandStop::Gateway,
                actor,
            )
            .await;
        if let Err(error) = background {
            tracing::error!(?error, "background task cleanup remains unconfirmed");
            return retired.and(Err(ConversationError::Unavailable));
        }
        retired
    }

    /// Whether any conversation this service opened may still hold provider or
    /// storage resources: an agent whose release the SDK has not confirmed, an
    /// agent whose provider open is still in flight, whoever started it (the
    /// SDK arms its cleanup fact only once an open returns), an opening that
    /// has not settled, a failed opening that holds what it launched, or a
    /// deletion whose process is still being stopped. A successful stop
    /// releases its slot, so it is not counted.
    ///
    /// It joins the SDK's `Agent::may_hold_provider_resources` fact with the
    /// actual environment cleanup owner, including failed preparation. A stop
    /// error variant alone cannot establish resource release (ADR 221).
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
                    live.agent.may_hold_provider_resources() || live.lease.cleanup().is_none()
                }
                Some(Err(_)) => !slot.acquisition.can_retire(),
            };
            if holds {
                return true;
            }
        }
        // A deletion abandoned during retirement stops its own process on a
        // task of its own, past `settled`'s bound if it must.
        self.inner.provider_sessions.cleanup_outstanding()
            || self.background_resources_unreleased().await
    }

    #[cfg(any(target_os = "macos", target_os = "linux", test))]
    pub fn retirement_cause(&self) -> Option<ActionContext> {
        self.inner.retirement.get().cloned()
    }
}
