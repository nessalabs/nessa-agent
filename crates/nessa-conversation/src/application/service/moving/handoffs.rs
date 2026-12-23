//! Switching a conversation to another agent, and forking one into a new
//! conversation (issue #1080, `docs/design/conversation-handoffs.md`). Both
//! are one SDK record, a handoff, after which the agent runs in a native
//! session that has not seen the turns before it and is given them as text.
use super::super::{
    contain_mode_terminal, load_conversation, supervised, ActionContext, AgentEnd,
    ConversationCaller, ConversationError, ConversationId, ConversationService, McpAppInitiator,
    RequestedAgent, RequestedConversation, Slot,
};
use super::super::{records::SelectionHeld, sharing::team_profiles::ChangedBy};
use crate::application::{
    error_code, ConversationAgentSwitch, ConversationAgentSwitchState,
    ConversationModelApplication, ScheduleActor, SelectionChange, SelectionRecord,
    SwitchAuditPhase, SwitchOrigin,
};
use crate::domain::Conversation;
use nessa_agent_domain::agent_execution::leases::LeaseEndCause;
use nessa_agent_ports::agent_execution::{
    agents::{AttachmentFailureCode, AttachmentPhase},
    commands::{CreationFailure, CreationReceipt, CreationStorage, CreationStorageError},
    providers::ProviderIdentity,
    sessions::{HandoffIntent, HandoffKind, StorageError},
};
use nessa_session_view::domain::{
    ConversationApprovalMode, ConversationModelId, ConversationSummary, ConversationTitle,
};
use nessa_types::agents::AgentId;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Tells one fork seeding from another of the same request.
static NEXT_SEED: AtomicU64 = AtomicU64::new(0);

pub(in crate::application::service) struct SwitchOpening(ConversationAgentSwitch);

impl SwitchOpening {
    pub(in crate::application::service) fn actor(
        &self,
    ) -> Result<ActionContext, ConversationError> {
        ConversationService::switch_actor(&self.0)
    }
}

/// What one opening of a conversation runs, and what its history is told to
/// expect besides opening.
pub(in crate::application::service) struct OpeningPlan {
    pub(in crate::application::service) agent: AgentId,
    pub(in crate::application::service) model: ConversationModelId,
    pub(in crate::application::service) approval_mode: ConversationApprovalMode,
    pub(in crate::application::service) handoff: Option<HandoffIntent>,
    /// The pending switch this opening carries on, settled once it ends.
    pub(in crate::application::service) switch: Option<ConversationAgentSwitch>,
}

/// A fork waiting for the opening its creation runs: the request that
/// asked for it, so only that request's creation takes it and only that
/// request lets it go.
pub(in crate::application::service) struct ForkSeed {
    /// This seeding's own, so only the call that placed it lets it go.
    token: u64,
    request: String,
    surface: String,
    intent: HandoffIntent,
}

/// Whether `caller`'s request made `record`: the only conversation a fork
/// may open again, after a stop or as a retry.
pub(in crate::application::service) fn created_by(
    record: &Conversation,
    caller: &ConversationCaller,
) -> bool {
    record.creation().action() == caller.action_id
        && record.creation().surface() == caller.surface_id
}

impl ConversationService {
    pub async fn switch_agent(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        agent: AgentId,
        model: ConversationModelId,
    ) -> Result<Option<ConversationApprovalMode>, ConversationError> {
        let service = self.clone();
        let changed = (self.inner.live_changes.clone(), id.clone());
        supervised(async move {
            let result = service
                .switch(&id, &caller, agent, model, ChangedBy::Person)
                .await;
            changed.0.publish(&changed.1);
            service.selection_failure(&id, &caller, result).await
        })
        .await
    }

    pub(in crate::application::service) async fn selection_failure<T>(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        result: Result<T, ConversationError>,
    ) -> Result<T, ConversationError> {
        match result {
            Err(
                error @ (ConversationError::SelectionNotApplied { .. }
                | ConversationError::ModelChangeNotApplied),
            ) => Err(error),
            Err(error) => {
                let begun = self.inner.metadata.selection(id, &caller.action_id).await;
                Err(match begun {
                    Ok(None) => error,
                    Ok(Some(_)) | Err(_) => error.after_it_began(),
                })
            }
            done => done,
        }
    }

    pub(in crate::application::service) async fn switch(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        agent: AgentId,
        model: ConversationModelId,
        by: ChangedBy,
    ) -> Result<Option<ConversationApprovalMode>, ConversationError> {
        let hold = self.hold_selection(id, by).await?;
        self.select_agent(hold.held(), id, caller, agent, model, by)
            .await
    }

    pub(in crate::application::service) async fn select_agent(
        &self,
        held: SelectionHeld<'_>,
        id: &ConversationId,
        caller: &ConversationCaller,
        agent: AgentId,
        model: ConversationModelId,
        by: ChangedBy,
    ) -> Result<Option<ConversationApprovalMode>, ConversationError> {
        let record = self.selection_owner(id, caller, by).await?;
        if let Some(saved) = self.inner.metadata.selection(id, &caller.action_id).await? {
            let saved = saved.switch().ok_or(ConversationError::RequestConflict)?;
            if saved.origin != SwitchOrigin::SwitchAgent
                || saved.requested_agent != agent
                || saved.requested_model != model
                || saved.conversation_id != *id
                || saved.request_id != caller.action_id
                || saved.organization_id != *record.organization()
                || saved.initiator_principal_id != caller.principal_id
                || saved.initiator_surface_id != caller.surface_id
            {
                return Err(ConversationError::RequestConflict);
            }
            let settled = self.carry_switch(held, caller, &saved).await?;
            return switch_answer(&settled);
        }
        let record = self.settle_before_selection(held, id, caller, by).await?;
        let prior_agent = record.agent().ok_or(ConversationError::AgentUnsupported)?;
        if prior_agent == agent {
            return Err(ConversationError::InvalidInput);
        }
        let settled = self
            .begin_choice_handoff(held, caller, &record, agent, model)
            .await?;
        switch_answer(&settled)
    }

    pub(in crate::application::service) async fn begin_choice_handoff(
        &self,
        held: SelectionHeld<'_>,
        caller: &ConversationCaller,
        record: &Conversation,
        agent: AgentId,
        model: ConversationModelId,
    ) -> Result<ConversationAgentSwitch, ConversationError> {
        let id = record.id();
        let prior_agent = record.agent().ok_or(ConversationError::AgentUnsupported)?;
        let (target_mode, requested_identity) = self
            .switch_target(caller, id, agent, &model, record.approval_mode())
            .await?;
        let prior_identity = self
            .committed_history(id)
            .await?
            .and_then(|history| history.snapshot().map(|snapshot| snapshot.provider.clone()))
            .ok_or(ConversationError::ModelChangeNotApplied)?;
        let request = ConversationAgentSwitch {
            conversation_id: id.clone(),
            organization_id: caller.organization_id.clone(),
            request_id: caller.action_id.clone(),
            initiator_principal_id: caller.principal_id.clone(),
            initiator_surface_id: caller.surface_id.clone(),
            prior_identity,
            catalog_identity: requested_identity,
            requested_identity: None,
            prior_agent,
            prior_model: record.model().clone(),
            prior_mode: record.approval_mode(),
            target_mode,
            requested_agent: agent,
            requested_model: model,
            origin: if prior_agent == agent {
                SwitchOrigin::SetModelDirect
            } else {
                SwitchOrigin::SwitchAgent
            },
            failure_code: None,
            state: ConversationAgentSwitchState::Pending,
            requested_at_ms: self.inner.clock.unix_milliseconds(),
        };
        self.begin_selection_handoff(held, caller, request).await
    }

    pub(in crate::application::service) async fn selection_owner(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        by: ChangedBy,
    ) -> Result<Conversation, ConversationError> {
        caller.actor()?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, caller)?;
        if by == ChangedBy::Person {
            self.may_choose_runtime(caller, &record)?;
        }
        Ok(record)
    }

    pub(in crate::application::service) async fn settle_before_selection(
        &self,
        held: SelectionHeld<'_>,
        id: &ConversationId,
        caller: &ConversationCaller,
        by: ChangedBy,
    ) -> Result<Conversation, ConversationError> {
        self.recover_model_change(held, id, caller).await?;
        if let Some(pending) = self.inner.metadata.pending_agent_switch(id).await? {
            self.carry_switch(held, caller, &pending)
                .await
                .map_err(|_| ConversationError::ModelChangeUncertain)?;
        }
        let record = self.selection_owner(id, caller, by).await?;
        self.refuse_pending_model_change(id, caller).await?;
        if self.inner.metadata.pending_mode_change(id).await?.is_some() {
            return Err(ConversationError::ApprovalModeUncertain);
        }
        Ok(record)
    }

    pub(in crate::application::service) async fn switch_target(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        agent: AgentId,
        model: &ConversationModelId,
        prior_mode: ConversationApprovalMode,
    ) -> Result<(ConversationApprovalMode, ProviderIdentity), ConversationError> {
        if self.holds_work(id).await? {
            return Err(ConversationError::TurnRunning);
        }
        let place = self.agent_brief(id).await?.by(caller);
        let resolve = |mode| {
            self.inner
                .agents
                .resolve_for(agent, model.as_str(), mode, &place)
        };
        let (mode, configured) = match resolve(prior_mode).await {
            Ok(configured) => (prior_mode, configured),
            Err(error) => {
                let probe = if matches!(error, ConversationError::ApprovalModeUnavailable) {
                    nessa_conversation_core::approval_mode::PriorModeProbe::ApprovalModeUnavailable
                } else {
                    nessa_conversation_core::approval_mode::PriorModeProbe::OtherError
                };
                match nessa_conversation_core::approval_mode::resolve_step_down(
                    crate::application::agent_switches::to_core_approval_mode(prior_mode),
                    probe,
                ) {
                    nessa_conversation_core::approval_mode::ModeStep::StepDownToAsk => (
                        ConversationApprovalMode::Ask,
                        resolve(ConversationApprovalMode::Ask).await?,
                    ),
                    nessa_conversation_core::approval_mode::ModeStep::Preserve(_)
                    | nessa_conversation_core::approval_mode::ModeStep::PropagateError => {
                        return Err(error);
                    }
                }
            }
        };
        Ok((mode, configured.provider.identity()))
    }

    pub(in crate::application::service) async fn begin_selection_handoff(
        &self,
        held: SelectionHeld<'_>,
        caller: &ConversationCaller,
        request: ConversationAgentSwitch,
    ) -> Result<ConversationAgentSwitch, ConversationError> {
        let id = &request.conversation_id.clone();
        let slots = self.inner.conversations.lock().await;
        let slot = slots.get(id).cloned();
        let begun = if request.origin == SwitchOrigin::SetModelFallback {
            self.inner
                .metadata
                .hand_off_model_request(request.clone())
                .await?
        } else {
            self.inner
                .metadata
                .begin_agent_switch(request.clone())
                .await?
        };
        drop(slots);
        if begun != request {
            return Err(ConversationError::Metadata);
        }
        let actor = Self::switch_actor(&begun)?;
        if let Err(error) = self.audit_switch(&begun, SwitchAuditPhase::Requested).await {
            self.note_switch_failure(&begun, &error).await?;
            return self.settle_switch(id, &begun, &actor, slot.as_ref()).await;
        }
        self.open_requested_switch(held, caller, &begun, &actor, slot)
            .await
    }

    pub(in crate::application::service) async fn audit_switch(
        &self,
        switch: &ConversationAgentSwitch,
        phase: SwitchAuditPhase,
    ) -> Result<(), ConversationError> {
        let cause = if switch.origin == SwitchOrigin::SetModelFallback {
            let Some(SelectionRecord::Switch(saved, Some(m))) = self
                .inner
                .metadata
                .selection(&switch.conversation_id, &switch.request_id)
                .await?
            else {
                return Err(ConversationError::Metadata);
            };
            if !saved.same_request(switch) {
                return Err(ConversationError::Metadata);
            }
            let Some(ConversationModelApplication::Refused(cause)) = m.application else {
                return Err(ConversationError::Metadata);
            };
            Some(cause)
        } else {
            None
        };
        self.inner
            .mode_audit
            .record_switch(switch.clone(), phase, cause)
            .await
    }

    fn switch_actor(switch: &ConversationAgentSwitch) -> Result<ActionContext, ConversationError> {
        ActionContext::new(
            switch.initiator_principal_id.as_str(),
            &switch.initiator_surface_id,
            &switch.request_id,
        )
        .map_err(|_| ConversationError::Metadata)
    }

    pub(in crate::application::service) async fn note_switch_failure(
        &self,
        switch: &ConversationAgentSwitch,
        error: &ConversationError,
    ) -> Result<(), ConversationError> {
        contain_mode_terminal(async {
            self.inner
                .metadata
                .note_switch_failure(
                    &switch.conversation_id,
                    &switch.request_id,
                    error_code(error),
                )
                .await
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
        .map_err(|_| ConversationError::Unavailable)
    }

    pub async fn start_fresh(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        let changed = (self.inner.live_changes.clone(), id.clone());
        supervised(async move {
            let result = service.restart(&id, &caller).await;
            changed.0.publish(&changed.1);
            result
        })
        .await
    }

    async fn restart(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<bool, ConversationError> {
        let _admission = self.admit().await?;
        let _submissions = self.inner.records.mode_changes().lock(id).await;
        let actor = caller.actor()?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, caller)?;
        if self.holds_handoff_of(id, caller).await? {
            return Ok(true);
        }
        let slot = self
            .inner
            .conversations
            .lock()
            .await
            .get(id)
            .cloned()
            .ok_or(ConversationError::InvalidInput)?;
        let live = self
            .wait_for_slot(id, slot.clone())
            .await
            .map_err(|_| ConversationError::InvalidInput)?;
        let refused = live.agent.attachment_status().phase()
            == AttachmentPhase::Failed(AttachmentFailureCode::ContextNotRestored);
        drop(live);
        if !refused
            || self
                .inner
                .metadata
                .pending_agent_switch(id)
                .await?
                .is_some()
        {
            return Err(ConversationError::InvalidInput);
        }
        let at_ms = self.inner.clock.unix_milliseconds();
        self.inner.records.with(id, |kept| {
            kept.restart = Some(HandoffIntent::Restart {
                actor: actor.clone(),
                at_ms,
            });
        });
        if let Err(stop) = self
            .stop_and_release(
                id,
                slot,
                &actor,
                &McpAppInitiator::System,
                LeaseEndCause::Stopped,
                AgentEnd::Suspend,
            )
            .await
        {
            let unused = self.inner.records.with(id, |kept| kept.restart.take());
            drop(unused);
            tracing::warn!(conversation_id = %id, ?stop, "the agent that refused its saved session did not confirm its stop; nothing was restarted");
            return Err(ConversationError::Unavailable);
        }
        let opened = self.resolve(id, caller).await;
        if let Ok(live) = &opened {
            let _ = live.join_attachment_owner().await;
        }
        let unused = self.inner.records.with(id, |kept| kept.restart.take());
        drop(unused);
        let held = self
            .holds_handoff_of(id, caller)
            .await
            .map_err(ConversationError::after_it_began)?;
        if !held {
            opened.map_err(ConversationError::after_it_began)?;
        }
        tracing::info!(conversation_id = %id, applied = held, "a start fresh settled");
        Ok(held)
    }

    async fn holds_handoff_of(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<bool, ConversationError> {
        Ok(self
            .committed_history(id)
            .await?
            .and_then(|committed| {
                committed.snapshot().map(|snapshot| {
                    snapshot
                        .handoff(caller.principal_id.as_str(), &caller.action_id)
                        .is_some_and(|handoff| matches!(handoff.kind, HandoffKind::Restart { .. }))
                })
            })
            .unwrap_or(false))
    }

    pub(in crate::application::service) async fn holds_work(
        &self,
        id: &ConversationId,
    ) -> Result<bool, ConversationError> {
        if self.owes_turns(id).await? {
            return Ok(true);
        }
        let slot = self.inner.conversations.lock().await.get(id).cloned();
        if let Some(slot) = slot {
            if let Ok(live) = self.wait_for_slot(id, slot).await {
                return Ok(!live.agent.is_idle().await || !live.app_reviews.entries().is_empty());
            }
        }
        Ok(false)
    }

    /// Open the conversation on `pending`'s agent, wait for it to attach, and
    /// settle the switch as its history decided. One that was not made
    /// leaves no agent of the requested provider behind.
    pub(in crate::application::service) async fn carry_switch(
        &self,
        held: SelectionHeld<'_>,
        caller: &ConversationCaller,
        pending: &ConversationAgentSwitch,
    ) -> Result<ConversationAgentSwitch, ConversationError> {
        if pending.state != ConversationAgentSwitchState::Pending {
            return Ok(pending.clone());
        }
        let id = &pending.conversation_id;
        let actor = Self::switch_actor(pending)?;
        if let Some(saved) = self.settle_if_saved(id, pending).await? {
            return Ok(saved);
        }
        if pending.failure_code.is_some() {
            return self.settle_switch(id, pending, &actor, None).await;
        }
        let slot = self.inner.conversations.lock().await.get(id).cloned();
        if let Some(slot) = &slot {
            if let Some(Err(failure)) = slot.value.get() {
                if let Some(switch) = &failure.pending_diagnostic {
                    if !pending.same_request(switch) {
                        return Err(ConversationError::Metadata);
                    }
                    if failure.holds {
                        self.note_switch_failure(switch, &failure.cause).await?;
                    }
                    return self.settle_switch(id, pending, &actor, None).await;
                }
            }
        }
        self.audit_switch(pending, SwitchAuditPhase::Requested)
            .await?;
        self.open_requested_switch(held, caller, pending, &actor, slot)
            .await
    }

    async fn open_requested_switch(
        &self,
        _held: SelectionHeld<'_>,
        caller: &ConversationCaller,
        pending: &ConversationAgentSwitch,
        actor: &ActionContext,
        slot: Option<Arc<Slot>>,
    ) -> Result<ConversationAgentSwitch, ConversationError> {
        let id = &pending.conversation_id;
        if let Some(slot) = slot {
            if let Err(stop) = self
                .stop_and_release(
                    id,
                    slot.clone(),
                    actor,
                    &McpAppInitiator::System,
                    LeaseEndCause::Stopped,
                    AgentEnd::Suspend,
                )
                .await
            {
                tracing::warn!(conversation_id=%id,?stop,"the previous agent did not confirm its stop");
                self.note_switch_failure(pending, &ConversationError::Unavailable)
                    .await?;
                return self.settle_switch(id, pending, actor, Some(&slot)).await;
            }
        }
        self.audit_switch(pending, SwitchAuditPhase::PriorStopped)
            .await?;
        let authorization = SwitchOpening(pending.clone());
        let opened = self
            .resolve_unchecked_opening(id, caller, true, Some(authorization))
            .await;
        let persisted = match &opened {
            Ok((_, live)) => {
                let joined = live.join_attachment_owner().await;
                joined.is_ok() && live.diagnostic_persisted()
            }
            Err(_) => self
                .inner
                .metadata
                .selection(id, &pending.request_id)
                .await?
                .and_then(SelectionRecord::switch)
                .is_some_and(|s| {
                    s.failure_code.is_some() || s.state == ConversationAgentSwitchState::Applied
                }),
        };
        if !persisted {
            if let Some(saved) = self.settle_if_saved(id, pending).await? {
                return Ok(saved);
            }
            if let Ok((slot, live)) = opened {
                drop(live);
                self.retire_selection_slot(id, slot, actor)
                    .await
                    .map_err(|_| ConversationError::Unavailable)?;
            }
            return Err(ConversationError::Unavailable);
        }
        self.settle_switch(id, pending, actor, None).await
    }

    /// Settle `pending` once the opening that carried it has ended. Every
    /// settling of a switch comes here, and any number may run at once.
    ///
    /// A history holding the switch settles it applied: a saved switch is
    /// never taken back. One that does not is settled not made only while no
    /// agent of the requested provider runs and none can start: under the
    /// lock an opening takes to place its slot, with no such slot there. Until
    /// then an attach of the requested agent could still save the switch, and
    /// a switch settled not made but saved after would leave the history on
    /// one agent and the conversation on another. So each such slot found is
    /// stopped first, and the question asked again. `prior` is the slot of
    /// the agent being left, when it could not be stopped: while it is still
    /// in place no opening of the requested agent can have run. A switch
    /// another settling already decided answers as it was decided.
    pub(in crate::application::service) async fn settle_switch(
        &self,
        id: &ConversationId,
        pending: &ConversationAgentSwitch,
        actor: &ActionContext,
        prior: Option<&Arc<Slot>>,
    ) -> Result<ConversationAgentSwitch, ConversationError> {
        loop {
            // Read before the lock, which every conversation's opening
            // needs: a saved switch stays saved, so this answer holds.
            if self.holds_switch(id, pending).await? {
                return self.finish_switch(id, pending, true).await;
            }
            let slots = self.inner.conversations.lock().await;
            let journal = self
                .inner
                .metadata
                .selection(id, &pending.request_id)
                .await?
                .and_then(SelectionRecord::switch)
                .ok_or(ConversationError::Metadata)?;
            if journal.state != ConversationAgentSwitchState::Pending {
                return Ok(journal);
            }
            let slot = slots
                .get(id)
                .filter(|slot| !prior.is_some_and(|prior| Arc::ptr_eq(prior, slot)))
                .cloned();
            let Some(slot) = slot else {
                // Nothing runs that could save it, and nothing starts while
                // the lock is held; asked once more for a save that landed
                // since the read above, by a slot gone since. Settled before
                // the lock goes, so an opening after it reads a settled
                // journal and runs the agent it decided.
                let held = self.holds_switch(id, pending).await?;
                let settled = self.finish_switch(id, &journal, held).await;
                drop(slots);
                return settled;
            };
            drop(slots);
            // While the switch is pending every opening runs the requested
            // agent, so this slot is one. Stopped by this slot alone: one
            // placed after it is not touched.
            if let Err(stop) = self
                .stop_and_release(
                    id,
                    slot,
                    actor,
                    &McpAppInitiator::System,
                    LeaseEndCause::Stopped,
                    AgentEnd::Suspend,
                )
                .await
            {
                tracing::warn!(conversation_id = %id, ?stop, "an agent of a switch not yet saved did not confirm its stop; the next opening carries the switch on");
                return Err(ConversationError::Unavailable);
            }
        }
    }

    /// Settle `pending` applied when the committed history already holds it;
    /// `None`, leaving it pending, when it does not yet.
    pub(in crate::application::service) async fn settle_if_saved(
        &self,
        id: &ConversationId,
        pending: &ConversationAgentSwitch,
    ) -> Result<Option<ConversationAgentSwitch>, ConversationError> {
        if !self.holds_switch(id, pending).await? {
            return Ok(None);
        }
        self.finish_switch(id, pending, true).await.map(Some)
    }

    /// Whether the conversation has turns a restart or a failure left owed,
    /// which the next opening resumes. Asked of the durable marks, not of
    /// the copy resumption keeps, which is filled only after start.
    async fn owes_turns(&self, id: &ConversationId) -> Result<bool, ConversationError> {
        let Some(marks) = self.inner.unfinished_turns.get() else {
            return Ok(false);
        };
        Ok(marks
            .marked()
            .await?
            .iter()
            .any(|mark| mark.conversation_id == *id))
    }

    /// Whether the committed history holds `pending`'s handoff.
    async fn holds_switch(
        &self,
        id: &ConversationId,
        pending: &ConversationAgentSwitch,
    ) -> Result<bool, ConversationError> {
        let Some(committed) = self.committed_history(id).await? else {
            return Ok(false);
        };
        let Some(snapshot) = committed.snapshot() else {
            return Ok(false);
        };
        let Some(saved) = snapshot.correlate_handoff(
            pending.initiator_principal_id.as_str(),
            &pending.initiator_surface_id,
            &pending.request_id,
        ) else {
            if snapshot.provider != pending.prior_identity {
                return Err(ConversationError::Storage(StorageError::IdentityMismatch));
            }
            return Ok(false);
        };
        let journal = self
            .inner
            .metadata
            .selection(id, &pending.request_id)
            .await?
            .and_then(SelectionRecord::switch)
            .filter(|journal| journal.same_request(pending))
            .ok_or(ConversationError::Metadata)?;
        match saved.kind {
            HandoffKind::Switch { before, after }
                if before == &journal.prior_identity
                    && Some(after) == journal.requested_identity.as_ref()
                    && after == &snapshot.provider =>
            {
                Ok(true)
            }
            _ => Err(ConversationError::Storage(StorageError::IdentityMismatch)),
        }
    }

    /// Settle `pending` as the committed history decided: applied when it
    /// holds the switch's handoff, not applied when it does not. Asked only
    /// once nothing running can save it any more.
    async fn finish_switch(
        &self,
        id: &ConversationId,
        pending: &ConversationAgentSwitch,
        held: bool,
    ) -> Result<ConversationAgentSwitch, ConversationError> {
        if held {
            self.audit_switch(pending, SwitchAuditPhase::HistorySaved)
                .await?;
            self.invalidate_selection_usage_limit(
                SelectionChange::Agent,
                id,
                &pending.request_id,
                ScheduleActor {
                    person: true,
                    organization_id: Some(pending.organization_id.as_str().to_owned()),
                    principal_id: Some(pending.initiator_principal_id.as_str().to_owned()),
                    surface_id: Some(pending.initiator_surface_id.clone()),
                    action_id: Some(pending.request_id.clone()),
                },
            )
            .await?;
        }
        let state = if held {
            ConversationAgentSwitchState::Applied
        } else {
            ConversationAgentSwitchState::NotApplied
        };
        self.audit_switch(
            pending,
            if held {
                SwitchAuditPhase::Applied
            } else {
                SwitchAuditPhase::NotApplied
            },
        )
        .await?;
        let settled = self
            .inner
            .metadata
            .finish_agent_switch(id, &pending.request_id, state)
            .await?;
        tracing::info!(conversation_id = %id, agent = settled.requested_agent.name(), applied = held, "an agent switch settled");
        self.inner.live_changes.publish(id);
        Ok(settled)
    }

    /// The caller holds the submission lock. Opening can leave a saved switch
    /// pending when its durable selection invalidation failed; no new turn may
    /// become that old request's causal limit during its later recovery.
    pub(in crate::application::service) async fn finish_agent_switch_before_submission(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        if let Some(pending) = self.inner.metadata.pending_agent_switch(id).await? {
            if self.settle_if_saved(id, &pending).await?.is_none() {
                return Err(ConversationError::RequestConflict);
            }
        }
        Ok(())
    }

    /// What the next opening of `record` runs: a pending switch's agent and
    /// model, with the switch for its history to record; otherwise the
    /// record's own, with the fork this conversation was created as, when
    /// one is waiting for it.
    pub(in crate::application::service) async fn opening_plan(
        &self,
        record: &Conversation,
        authorized: Option<SwitchOpening>,
    ) -> Result<OpeningPlan, ConversationError> {
        let pending = self
            .inner
            .metadata
            .pending_agent_switch(record.id())
            .await?;
        if pending.as_ref() != authorized.as_ref().map(|opening| &opening.0) {
            return Err(ConversationError::RequestConflict);
        }
        if let Some(switch) = pending {
            let actor = Self::switch_actor(&switch)?;
            return Ok(OpeningPlan {
                agent: switch.requested_agent,
                model: switch.requested_model.clone(),
                approval_mode: switch.target_mode,
                handoff: Some(HandoffIntent::Switch {
                    before: switch.prior_identity.clone(),
                    actor,
                    at_ms: switch.requested_at_ms,
                }),
                switch: Some(switch),
            });
        }
        if let Some(restart) = self
            .inner
            .records
            .with(record.id(), |kept| kept.restart.take())
        {
            return Ok(OpeningPlan {
                agent: record.agent().ok_or(ConversationError::AgentUnsupported)?,
                model: record.model().clone(),
                approval_mode: record.approval_mode(),
                handoff: Some(restart),
                switch: None,
            });
        }
        // Only the creation that asked for the fork takes its seed: another
        // request's creation of the same id records no copy it never asked for.
        let handoff = self.inner.records.with(record.id(), |kept| {
            let asked = kept.fork.as_ref().is_some_and(|seed| {
                seed.request == record.creation().action()
                    && seed.surface == record.creation().surface()
            });
            if asked {
                kept.fork.take().map(|seed| seed.intent)
            } else {
                None
            }
        });
        Ok(OpeningPlan {
            agent: record.agent().ok_or(ConversationError::AgentUnsupported)?,
            model: record.model().clone(),
            approval_mode: record.approval_mode(),
            handoff,
            switch: None,
        })
    }

    /// Create `id` as a fork of `source`: a copy of its turns, on its agent,
    /// model, approval preset and environment, listed as it is. Through the
    /// creation command, so a retry of this request answers as the first did.
    pub async fn fork(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        source: ConversationId,
        title: Option<ConversationTitle>,
        side: bool,
    ) -> Result<CreationReceipt, CreationFailure<ConversationError>> {
        let asking = caller.clone();
        let created = self
            .fork_conversation(storage, id.clone(), caller, source.clone(), title, side)
            .await?;
        self.inherit_profile(&asking, &source, &id)
            .await
            .map_err(|error| CreationFailure::Target(error.after_it_began()))?;
        Ok(created)
    }

    async fn fork_conversation(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        source: ConversationId,
        title: Option<ConversationTitle>,
        side: bool,
    ) -> Result<CreationReceipt, CreationFailure<ConversationError>> {
        let target = CreationFailure::Target;
        if id == source {
            return Err(target(ConversationError::InvalidInput));
        }
        // A fork's target is a conversation this request creates: a new one,
        // or this request's own after a stop. Any other conversation is
        // refused, never reopened as if it were the fork. This request's own
        // is seeded again only while it has said nothing, so an opening after
        // its fork was saved is never given a second one.
        match load_conversation(self.inner.metadata.as_ref(), &id)
            .await
            .map_err(target)?
        {
            None => {}
            // Refused early, before the source's history is copied. A fork
            // that makes this id after this read is refused by the creation
            // that would reopen it, which holds the creation gate.
            Some(existing) if !created_by(&existing, &caller) => {
                return Err(CreationFailure::Conflict);
            }
            Some(existing) => {
                let said = self
                    .committed_history(&id)
                    .await
                    .map_err(target)?
                    .and_then(|committed| {
                        committed.snapshot().map(|snapshot| {
                            !snapshot.invocations.is_empty() || !snapshot.handoffs.is_empty()
                        })
                    })
                    .unwrap_or(false);
                if said {
                    // Its fork is saved: a retry is answered by the creation
                    // it made, asked for as it was then. The source is not
                    // read again, so a source deleted, closed to the caller
                    // or moved to another model since cannot change it.
                    let channel = self.channel_id_of(&id).await.map_err(target)?;
                    let created = self
                        .create_command(
                            storage,
                            id.clone(),
                            caller,
                            RequestedConversation {
                                agent: existing.agent().map(RequestedAgent::Known),
                                model: Some(existing.model().as_str().into()),
                                approval_mode: Some(existing.approval_mode()),
                                environment: None,
                                channel,
                                fork: true,
                            },
                        )
                        .await?;
                    let at_ms = self.inner.clock.unix_milliseconds();
                    self.list_fork(&id, None, title, side, at_ms).await;
                    return Ok(created);
                }
            }
        }
        let record = load_conversation(self.inner.metadata.as_ref(), &source)
            .await
            .map_err(target)?
            .ok_or(target(ConversationError::NotFound))?;
        self.access()
            .admit(&record, &caller)
            .map_err(|error| target(error.into()))?;
        // A deferred source has no serving history until it is fetched.
        // Copying before that fetch records an empty fork, and fetching the
        // source later does not put those turns into the fork.
        self.prepare_restored_history(&source)
            .await
            .map_err(target)?;
        let agent = record
            .agent()
            .ok_or(target(ConversationError::AgentUnsupported))?;
        let (history, root) = self
            .committed_history(&source)
            .await
            .map_err(target)?
            .and_then(|committed| {
                committed.snapshot().map(|snapshot| {
                    (
                        snapshot.carried_history(),
                        snapshot.root_conversation().clone(),
                    )
                })
            })
            .unwrap_or_else(|| {
                (
                    Default::default(),
                    super::super::conversation_session(&source),
                )
            });
        // A source an earlier build placed on another machine has its
        // agent's session there: no fork of it can run here.
        if self
            .inner
            .environment
            .elsewhere(&source)
            .await
            .map_err(target)?
        {
            return Err(target(ConversationError::EnvironmentNotConfigured));
        }
        // A fork stays in its source's channel.
        let channel = self.channel_id_of(&source).await.map_err(target)?;
        let actor = caller.actor().map_err(target)?;
        let at_ms = self.inner.clock.unix_milliseconds();
        let request = caller.action_id.clone();
        // The seed this call places: only it is let go below.
        let seeded = NEXT_SEED.fetch_add(1, Ordering::Relaxed);
        // One fork into an id at a time: another request's seed is never
        // replaced, so an opening records the fork its creation asked for.
        // Made, and let go of when it is not placed, outside the records'
        // lock: it holds the source's whole copied history.
        let mut seed = Some(ForkSeed {
            token: seeded,
            request: request.clone(),
            surface: caller.surface_id.clone(),
            intent: HandoffIntent::Fork {
                source: super::super::conversation_session(&source),
                root,
                history,
                side,
                actor,
                at_ms,
            },
        });
        let placed = self.inner.records.with(&id, |kept| match &kept.fork {
            // This request's own, still waiting, is a retry while the
            // first runs: answered as a request still running is, never
            // a creation of its own that could open the target without
            // the seed once the first has let it go.
            Some(waiting) => {
                let own = waiting.request == request && waiting.surface == caller.surface_id;
                Err(if own {
                    CreationFailure::Storage(CreationStorageError::Storage(StorageError::Busy))
                } else {
                    CreationFailure::Conflict
                })
            }
            None => {
                kept.fork = seed.take();
                Ok(())
            }
        });
        drop(seed);
        placed?;
        let created = self
            .create_command(
                storage,
                id.clone(),
                caller,
                RequestedConversation {
                    agent: Some(RequestedAgent::Known(agent)),
                    model: Some(record.model().as_str().into()),
                    approval_mode: Some(record.approval_mode()),
                    environment: None,
                    channel,
                    fork: true,
                },
            )
            .await;
        // An opening that did not take it, refused or another's, leaves no
        // seed for a later one: a retry of this fork seeds it again.
        // Only this call's own: once an opening took it, a retry may have
        // placed another, which is that retry's to let go.
        // Taken out and let go of after the records' lock, like the seed above.
        let unused = self.inner.records.with(&id, |kept| {
            if kept.fork.as_ref().is_some_and(|seed| seed.token == seeded) {
                kept.fork.take()
            } else {
                None
            }
        });
        drop(unused);
        let created = created?;
        self.copy_summary(&source, &id, title, side, at_ms).await;
        Ok(created)
    }

    async fn copy_summary(
        &self,
        source: &ConversationId,
        id: &ConversationId,
        title: Option<ConversationTitle>,
        side: bool,
        at_ms: u64,
    ) {
        let copied = match self.inner.summaries.load(source).await {
            Ok(copied) => copied,
            Err(error) => {
                tracing::warn!(conversation_id = %id, %error, "a fork's source summary could not be read; it is listed by the title it was given, or once something is said");
                None
            }
        };
        self.list_fork(id, copied.as_ref(), title, side, at_ms)
            .await;
    }

    async fn list_fork(
        &self,
        id: &ConversationId,
        copied: Option<&ConversationSummary>,
        title: Option<ConversationTitle>,
        side: bool,
        at_ms: u64,
    ) {
        self.change_summary(id, None, |previous| {
            if previous.is_some() {
                return None;
            }
            ConversationSummary::after_forking(copied, title, side, at_ms)
        })
        .await;
    }
}

pub(in crate::application::service) fn switch_answer(
    switch: &ConversationAgentSwitch,
) -> Result<Option<ConversationApprovalMode>, ConversationError> {
    match switch.state {
        ConversationAgentSwitchState::Applied => Ok(Some(switch.target_mode)),
        ConversationAgentSwitchState::NotApplied => match switch.failure_code {
            Some(code) => Err(ConversationError::SelectionNotApplied { code }),
            None => Ok(None),
        },
        ConversationAgentSwitchState::Pending => Err(ConversationError::ModelChangeUncertain),
    }
}
