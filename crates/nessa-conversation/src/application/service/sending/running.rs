//! The conversation open here now, and the turn it is running.
use super::super::{ConversationError, ConversationService, LiveConversation};
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, Initiation, Initiator, InvocationStage,
};
use nessa_agent_domain::agent_execution::leases::{LeaseId, LeasePhase};
use nessa_agent_domain::agent_execution::prompts::MessageSender;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{CurrentLease, InvocationRecord, SessionSnapshot, SubmissionEffect},
};
use nessa_conversation_core::ConversationId;
use std::{collections::HashSet, sync::Arc};

impl ConversationService {
    /// Conversation `id`, open here now; `None` when it is not.
    pub(in crate::application::service) async fn live(
        &self,
        id: &ConversationId,
    ) -> Option<Arc<LiveConversation>> {
        let slot = self.inner.conversations.lock().await.get(id).cloned()?;
        slot.value.get()?.as_ref().ok().cloned()
    }

    pub(in crate::application::service) async fn owner_alone_asked(
        &self,
        thread: &ConversationId,
        snapshot: &SessionSnapshot,
        turn: &ExecutionId,
        acting: &str,
        initiator: &Initiator,
    ) -> Result<bool, ConversationError> {
        if !matches!(initiator, Initiator::Owner) {
            return Ok(false);
        }
        let mut seen = HashSet::new();
        let mut next = Some(turn.clone());
        while let Some(turn) = next {
            if another_plugin_reached(snapshot, &turn, acting)? {
                return Ok(false);
            }
            next = self.carried_on_from(thread, snapshot, &turn).await?;
            if !seen.insert(turn) {
                return Err(ConversationError::Unavailable);
            }
        }
        Ok(true)
    }

    async fn carried_on_from(
        &self,
        thread: &ConversationId,
        snapshot: &SessionSnapshot,
        turn: &ExecutionId,
    ) -> Result<Option<ExecutionId>, ConversationError> {
        let resumed = snapshot
            .invocations
            .iter()
            .find(|record| &record.request.execution_id == turn)
            .and_then(|record| record.resumed_from.clone());
        if resumed.is_some() {
            return Ok(resumed);
        }
        let Some(store) = self.scheduled_messages() else {
            return Ok(None);
        };
        store
            .continued_from(&thread.to_string(), turn.as_str())
            .await?
            .map(|id| ExecutionId::new(id).map_err(|_| ConversationError::Unavailable))
            .transpose()
    }
}

/// The conversation's Live agent lease, the running turn, the person it is
/// for with `call` as their request, and who started it; `None` with no
/// turn running or no Live lease to run under.
pub(in crate::application::service) fn running_turn(
    snapshot: &SessionSnapshot,
    call: &str,
) -> Option<(LeaseId, ExecutionId, ActionContext, Initiation)> {
    let parent = snapshot
        .lease
        .as_ref()
        .and_then(CurrentLease::held)
        .filter(|lease| lease.phase() == LeasePhase::Live)?
        .id()
        .clone();
    let turn = running_invocation(snapshot)?;
    let actor = &turn.actor;
    let actor = ActionContext::new(actor.principal_id(), actor.surface_id(), call).ok()?;
    Some((
        parent,
        turn.request.execution_id.clone(),
        actor,
        turn.initiation.clone(),
    ))
}

/// The conversation's running turn, if one is.
pub(in crate::application::service) fn running_invocation(
    snapshot: &SessionSnapshot,
) -> Option<&InvocationRecord> {
    snapshot.invocations.iter().rev().find(|record| {
        record.result.is_none()
            && record
                .scheduling
                .last()
                .is_some_and(|event| event.stage == InvocationStage::Running)
    })
}

fn another_plugin_reached(
    snapshot: &SessionSnapshot,
    turn: &ExecutionId,
    acting: &str,
) -> Result<bool, ConversationError> {
    for record in &snapshot.invocations {
        if !matches!(
            record.request.user_message.sender(),
            MessageSender::Plugin(_)
        ) || record.actor.principal_id() == acting
        {
            continue;
        }
        let id = &record.request.execution_id;
        if !record
            .scheduling
            .iter()
            .any(|event| event.target.as_ref() == Some(turn))
        {
            continue;
        }
        let effect = snapshot
            .submission_effect(id)
            .map_err(|_| ConversationError::Unavailable)?;
        if matches!(
            effect,
            Some((
                _,
                SubmissionEffect::Injected { .. } | SubmissionEffect::Unconfirmed
            ))
        ) {
            return Ok(true);
        }
    }
    Ok(false)
}
