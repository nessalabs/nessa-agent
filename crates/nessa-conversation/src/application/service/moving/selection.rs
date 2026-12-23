use super::super::pending_for;
use super::super::ConversationCaller;
use super::super::ConversationService;
use super::super::Slot;
use crate::application::environment::confirmed_despite;
use crate::application::environment::AgentEnd;
use crate::application::mcp_apps::McpAppInitiator;
use crate::application::metadata_target::load_conversation;
use crate::application::ConversationError;
use crate::application::StopFailure;
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::leases::LeaseEndCause;
use nessa_agent_engine::agent_execution::agents::Agent;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_conversation_core::ConversationId;
use nessa_projection::CommittedCursor;
use nessa_projection::IntoView;
use nessa_projection::Projection;
use nessa_session_view::view::ConversationApprovalModeChangeStatus;
use nessa_session_view::view::ConversationApprovalModeChangeView;
use nessa_session_view::view::ConversationCapabilities;
use nessa_session_view::view::ConversationView;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use uuid::Uuid;

impl ConversationService {
    pub(in crate::application::service) async fn retire_mode_session(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let actor = ActionContext::new(
            "gateway",
            "mode_recovery",
            format!("recovery-{}", Uuid::new_v4()),
        )
        .map_err(|_| ConversationError::ApprovalModeUncertain)?;
        self.retire_selection_session(id, &actor).await
    }

    pub(in crate::application::service) async fn retire_selection_session(
        &self,
        id: &ConversationId,
        actor: &ActionContext,
    ) -> Result<(), ConversationError> {
        let slot = self.inner.conversations.lock().await.get(id).cloned();
        if let Some(slot) = slot {
            self.retire_selection_slot(id, slot, actor).await?;
        }
        Ok(())
    }

    pub(in crate::application::service) async fn retire_selection_slot(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        actor: &ActionContext,
    ) -> Result<(), ConversationError> {
        self.stop_and_release(
            id,
            slot.clone(),
            actor,
            &McpAppInitiator::System,
            LeaseEndCause::Stopped,
            AgentEnd::Suspend,
        )
        .await
        .map_err(|stop| match stop {
            StopFailure::Failed(error)
                if confirmed_despite(&error, slot.resource_cleanup()).is_some() =>
            {
                ConversationError::Agent(error)
            }
            _ => ConversationError::ApprovalModeUncertain,
        })
    }

    /// Recovery may retry a retained stop; publication may not read it.
    /// Capture the stopped slot before awaiting so cleanup cannot retarget a
    /// replacement owner. Healthy attached owners are not retired here.
    pub(in crate::application::service) async fn finish_stopped_selection(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let stopped = self
            .inner
            .conversations
            .lock()
            .await
            .get(id)
            .cloned()
            .filter(|slot| slot.stopping.load(Ordering::SeqCst));
        let Some(slot) = stopped else {
            return Ok(());
        };
        let actor = ActionContext::new(
            "gateway",
            "selection_recovery",
            format!("recovery-{}", Uuid::new_v4()),
        )
        .map_err(|_| ConversationError::Unavailable)?;
        self.retire_selection_slot(id, slot, &actor).await
    }

    /// Whether `id` has an opening that has ended, opened or failed: one a
    /// read would not wait for.
    /// Whether a send or change holds `id`'s selection lock now.
    #[cfg(test)]
    pub(crate) fn selection_held(&self, id: &ConversationId) -> bool {
        self.inner.records.mode_changes().try_lock(id).is_none()
    }

    /// Both journals exclude each other; this is the one pending-view lookup
    /// used before waiting for a control and after explicit recovery.
    pub(in crate::application::service) async fn pending_change_view(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<(ConversationView, Option<CommittedCursor>)>, ConversationError> {
        if let Some(read) = self.read_pending_model_change(id, caller).await? {
            return Ok(Some(read));
        }
        self.read_pending_mode_change(id, caller).await
    }

    pub(in crate::application::service) async fn read_pending_mode_change(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<(ConversationView, Option<CommittedCursor>)>, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_reader(&record, caller)?;
        let Some(request) = self.inner.metadata.pending_mode_change(id).await? else {
            return Ok(None);
        };
        let request = pending_for(self.access(), id, &record, request)?;
        let change =
            (request.prior != request.requested).then(|| ConversationApprovalModeChangeView {
                request_id: request.request_id,
                requested_mode: request.requested.as_str().into(),
                status: if request.application.is_some() {
                    ConversationApprovalModeChangeStatus::RecoveryRequired
                } else {
                    ConversationApprovalModeChangeStatus::Changing
                },
            });
        let slot = self.readable_slot(id).await?;
        let live = slot
            .as_ref()
            .and_then(|slot| slot.value.get())
            .and_then(|result| result.as_ref().ok())
            .cloned();
        let committed = self.committed_if_present_with_order(id).await?;
        let read = if let Some((committed, order)) = &committed {
            if let Some(live) = &live {
                let active = live.agent.active_execution_id();
                let mut projection = live.projection.lock().await;
                let accepted = projection.replace_committed(committed, order, active.as_ref());
                if accepted {
                    projection.transcript_state(committed.state().into_view());
                }
                (
                    projection.read_with_mode_change(change.clone()),
                    projection.committed_cursor(),
                )
            } else {
                let projection = self.detached(id, committed, order);
                (
                    projection.read_with_mode_change(change),
                    projection.committed_cursor(),
                )
            }
        } else {
            if live.is_some() {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            let projection =
                Projection::new(id.to_string(), ConversationCapabilities::read_only(), None);
            (projection.read_with_mode_change(change), None)
        };
        self.pending_selection_read(
            read,
            &record,
            id,
            caller,
            live.as_ref(),
            committed
                .as_ref()
                .and_then(|(committed, _)| committed.snapshot()),
        )
        .await
        .map(Some)
    }
}
