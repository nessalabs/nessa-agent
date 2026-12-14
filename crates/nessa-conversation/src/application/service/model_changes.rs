//! A native acknowledgement and a correlated metadata commit select one model.
use super::{
    agent_question_entries, agent_review_entries, contain_mode_terminal, initiator_may_act,
    lifecycle_view, load_conversation, provider_approval_mode, supervised, ActionContext,
    AgentError, AttachmentPhase, Conversation, ConversationCaller, ConversationError,
    ConversationId, ConversationModelId, ConversationService, LiveConversation, ModelBudget,
    OwnerAccess, Reopen, SessionSnapshot,
};
use super::{handoffs::switch_answer, records::SelectionHeld, team_profiles::ChangedBy};
use crate::application::{
    error_code, ConversationAgentSwitch, ConversationAgentSwitchState,
    ConversationModelApplication, ConversationModelRequest, ConversationModelRequestState,
    ConversationModelSelection, ModelRecovery, ScheduleActor, SelectionChange, SelectionRecord,
    SwitchOrigin,
};
use nessa_conversation_core::selection::{next_step, Cause, Evidence, Facts, Reason, Step};
use nessa_projection::IntoView;
use nessa_projection::{bound_view, CommittedCursor};
use nessa_protocol::conversation::domain::ConversationApprovalMode;
use nessa_protocol::conversation::view::{
    ConversationModelChangeEffect, ConversationModelChangeStatus, ConversationModelChangeView,
    ConversationSelectionView, ConversationView,
};
use nessa_protocol::{agents::AgentId, product_contract::generated::ConversationErrorCode};
use nessa_sdk::application::agent_execution::providers::{
    ApprovalMode, ModelChange, ModelChangeCause, ModelChangeTiming, ProviderOperationStage,
};
use std::sync::Arc;
use uuid::Uuid;

impl ConversationService {
    /// Change the model live or carry an idle conversation to the selected model.
    /// The native harness determines when an active turn sees the choice. The
    /// admitted task finishes after caller loss; retries read its original
    /// request rather than sending a second native control.
    pub async fn set_model(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        expected_agent: Option<AgentId>,
        model: ConversationModelId,
    ) -> Result<ConversationModelSelection, ConversationError> {
        let service = self.clone();
        let changed = (self.inner.live_changes.clone(), id.clone());
        supervised(async move {
            let result = service
                .change_model_as(&id, &caller, expected_agent, model, ChangedBy::Person)
                .await;
            changed.0.publish(&changed.1);
            result
        })
        .await
    }

    pub async fn change_model(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        model: ConversationModelId,
    ) -> Result<ConversationModelSelection, ConversationError> {
        self.change_model_as(id, caller, None, model, ChangedBy::Person)
            .await
    }

    pub(super) async fn change_model_as(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        expected_agent: Option<AgentId>,
        model: ConversationModelId,
        by: ChangedBy,
    ) -> Result<ConversationModelSelection, ConversationError> {
        let hold = self.hold_selection(id, by).await?;
        self.select_model(hold.held(), id, caller, expected_agent, model, by)
            .await
    }

    pub(super) async fn select_model(
        &self,
        held: SelectionHeld<'_>,
        id: &ConversationId,
        caller: &ConversationCaller,
        expected_agent: Option<AgentId>,
        model: ConversationModelId,
        by: ChangedBy,
    ) -> Result<ConversationModelSelection, ConversationError> {
        self.selection_owner(id, caller, by).await?;
        let actor = caller.actor()?;
        if let Some(saved) = self.inner.metadata.selection(id, &caller.action_id).await? {
            validate_request(&saved, id, caller, expected_agent, &model)?;
            match saved {
                SelectionRecord::Switch(s, _) => {
                    return handoff_selection(&self.carry_switch(held, caller, &s).await?)
                }
                SelectionRecord::Native(m) if m.state == ConversationModelRequestState::Pending => {
                    self.recover_model_change(held, id, caller).await?;
                    return self.replay_model(&m).await;
                }
                SelectionRecord::Native(m) => return saved_selection(&m),
            }
        }
        let record = self.settle_before_selection(held, id, caller, by).await?;
        let agent = record.agent().ok_or(ConversationError::AgentUnsupported)?;
        if expected_agent.is_some_and(|expected| expected != agent) {
            return Err(ConversationError::SelectionChanged);
        }
        if record.model() == &model {
            return Err(ConversationError::ModelChangeNotApplied);
        }
        if by != ChangedBy::Person && self.holds_work(id).await? {
            return Err(ConversationError::TurnRunning);
        }
        let place = self.agent_brief(id).await?;
        let configured = self
            .inner
            .agents
            .resolve_model(
                record.agent().ok_or(ConversationError::AgentUnsupported)?,
                model.as_str(),
                &place,
            )
            .await?;
        let prior = self
            .inner
            .agents
            .resolve_for(
                agent,
                record.model().as_str(),
                record.approval_mode(),
                &place,
            )
            .await?;
        if let Err(refusal) =
            ModelChange::between(prior.provider.as_ref(), configured.provider.as_ref())
        {
            let cause = native_cause(refusal.cause());
            let step = self
                .refused_step(id, cause, Evidence::RefusedBeforeEffect)
                .await?;
            match step {
                Step::Handoff => {
                    let request = ConversationAgentSwitch {
                        conversation_id: id.clone(),
                        organization_id: caller.organization_id.clone(),
                        request_id: caller.action_id.clone(),
                        initiator_principal_id: caller.principal_id.clone(),
                        initiator_surface_id: caller.surface_id.clone(),
                        origin: SwitchOrigin::SetModelDirect,
                        prior_agent: agent,
                        prior_model: record.model().clone(),
                        prior_mode: record.approval_mode(),
                        target_mode: record.approval_mode(),
                        failure_code: None,
                        requested_agent: agent,
                        requested_model: model,
                        state: ConversationAgentSwitchState::Pending,
                        requested_at_ms: self.inner.clock.unix_milliseconds(),
                    };
                    return handoff_selection(
                        &self.begin_selection_handoff(held, caller, request).await?,
                    );
                }
                Step::NotApplied(Reason::TurnRunning) => {
                    return Err(ConversationError::TurnRunning)
                }
                Step::NotApplied(_) => return Err(ConversationError::ModelChangeNotApplied),
                _ => return Err(ConversationError::ModelChangeUncertain),
            }
        }
        let (slot, mut live) = self.resolve_opening(id, caller, true).await?;
        let _ = live.join_attachment_owner().await;
        if live.agent.attachment_status().phase() == AttachmentPhase::Absent
            && live.attachment_failure.get().is_none()
            && !slot.stopping.load(std::sync::atomic::Ordering::SeqCst)
            && !self.holds_work(id).await?
        {
            drop(live);
            self.reopen_ended(id, slot, Reopen::Ended).await;
            live = self.resolve(id, caller).await?;
            let _ = live.join_attachment_owner().await;
        } else {
            drop(slot);
        }
        if let Some((error, _)) = live.attachment_failure.get() {
            return Err(ConversationError::Agent(error.clone()));
        }
        if live.agent.attachment_status().phase() != AttachmentPhase::Attached
            || live.agent.provider_identity().model_id() != record.model().as_str()
            || live.agent.approval_mode() != Some(provider_approval_mode(record.approval_mode()))
        {
            return Err(ConversationError::ModelChangeUncertain);
        }
        let target = live
            .lease
            .model_provider(configured.provider.clone())
            .map_err(ConversationError::Agent)?;
        if target.identity().model_id() != model.as_str() {
            return Err(ConversationError::ModelChangeNotApplied);
        }
        let intent = ConversationModelRequest {
            agent,
            recovery: None,
            terminal_failure_code: None,
            conversation_id: id.clone(),
            organization_id: caller.organization_id.clone(),
            request_id: caller.action_id.clone(),
            initiator_principal_id: caller.principal_id.clone(),
            initiator_surface_id: caller.surface_id.clone(),
            prior_identity: live.agent.provider_identity(),
            requested_identity: target.identity(),
            prior_model: record.model().clone(),
            prior_approval_mode: record.approval_mode(),
            requested_model: model,
            state: ConversationModelRequestState::Pending,
            application: None,
            requested_at_ms: self.inner.clock.unix_milliseconds(),
        };
        let begun = match self.inner.metadata.begin_model_change(intent.clone()).await {
            Ok(request) => request,
            Err(error) => {
                return match self.inner.metadata.selection(id, &intent.request_id).await {
                    Ok(None) => Err(error),
                    Ok(Some(_)) | Err(_) => Err(ConversationError::ModelChangeUncertain),
                };
            }
        };
        if begun != intent {
            return Err(ConversationError::ModelChangeUncertain);
        }
        // Readers may show Changing while this native control is pending. No
        // requested model is published as the committed selection here.
        self.inner.live_changes.publish(id);
        let application = match live.agent.set_model(target, actor).await {
            Ok(effect) => {
                let mode = match effect.approval_mode() {
                    Some(ApprovalMode::Ask) => Some(ConversationApprovalMode::Ask),
                    Some(ApprovalMode::Auto) => Some(ConversationApprovalMode::Auto),
                    Some(ApprovalMode::Full) => Some(ConversationApprovalMode::Full),
                    None => None,
                };
                if effect.identity() != &intent.requested_identity
                    || effect.capabilities() != &live.agent.capabilities()
                    || effect.identity() != &live.agent.provider_identity()
                {
                    ConversationModelApplication::Uncertain(Cause::ProviderAnswer)
                } else if let Some(approval_mode) = mode {
                    ConversationModelApplication::Applied(ConversationModelSelection {
                        model: intent.requested_model.clone(),
                        approval_mode,
                        effect: match effect.timing() {
                            ModelChangeTiming::SubsequentResponses => {
                                ConversationModelChangeEffect::SubsequentResponses
                            }
                            ModelChangeTiming::NextTurn => ConversationModelChangeEffect::NextTurn,
                        },
                    })
                } else {
                    ConversationModelApplication::Uncertain(Cause::ProviderAnswer)
                }
            }
            Err(failure) => {
                let cause = native_cause(
                    failure
                        .model_change_cause()
                        .unwrap_or(ModelChangeCause::Interrupted),
                );
                let evidence = match failure.stage() {
                    ProviderOperationStage::BeforeEffect => Evidence::RefusedBeforeEffect,
                    ProviderOperationStage::EffectUncertain => Evidence::Unverified,
                };
                if next_step(Facts {
                    cause,
                    evidence,
                    idle: true,
                    history: true,
                }) == Step::Recover
                {
                    ConversationModelApplication::Uncertain(cause)
                } else {
                    ConversationModelApplication::Refused(cause)
                }
            }
        };
        let observed = intent.observed(application.clone())?;
        let observation = contain_mode_terminal(async {
            self.inner
                .metadata
                .observe_model_application(id, &observed.request_id, application.clone())
                .await
        })
        .await;
        if !matches!(observation, Ok(Ok(ref request)) if request == &observed) {
            return Err(ConversationError::ModelChangeUncertain);
        }
        let selection = match application {
            ConversationModelApplication::Applied(selection) => selection,
            ConversationModelApplication::Refused(_) => {
                drop(live);
                self.settle_refusal(held, caller, &observed).await?;
                return self.replay_model(&observed).await;
            }
            ConversationModelApplication::Uncertain(_) => {
                drop(live);
                if let Err(error) = self.recover_model_change(held, id, caller).await {
                    tracing::warn!(conversation_id=%id,%error,"model recovery remains pending");
                    self.schedule_retry(id, true).await;
                    return Err(ConversationError::ModelChangeUncertain);
                }
                return self.replay_model(&observed).await;
            }
        };
        self.finish_native(&observed, None).await?;
        // Submission holds this same selection lock. Publish the matching
        // admission reservation before allowing the next message through.
        *live.model_budget.lock().await = ModelBudget {
            identity: live.agent.provider_identity(),
            reserved_output_tokens: configured.reserved_output_tokens,
        };
        live.projection.lock().await.model_selection(
            selection.model.as_str().into(),
            selection.approval_mode,
            selection.effect,
        );
        // Metadata already holds this model. The selection is not complete
        // until the open continuation is reconciled: changing away and back
        // before the due time would otherwise hide the mismatch until
        // delivery, when the model matches again.
        self.commit_applied_model_plan(id, &intent.request_id)
            .await?;
        Ok(selection)
    }

    async fn refused_step(
        &self,
        id: &ConversationId,
        cause: Cause,
        evidence: Evidence,
    ) -> Result<Step, ConversationError> {
        let mut facts = Facts {
            cause,
            evidence,
            idle: true,
            history: true,
        };
        if next_step(facts) == Step::Handoff {
            facts.idle = !self.holds_work(id).await?;
            facts.history = facts.idle
                && self
                    .committed_history(id)
                    .await?
                    .is_some_and(|history| history.snapshot().is_some());
        }
        Ok(next_step(facts))
    }

    async fn settle_refusal(
        &self,
        held: SelectionHeld<'_>,
        caller: &ConversationCaller,
        m: &ConversationModelRequest,
    ) -> Result<(), ConversationError> {
        let Some(ConversationModelApplication::Refused(cause)) = m.application else {
            return Err(ConversationError::Metadata);
        };
        let evidence = if m.recovery == Some(ModelRecovery::PriorVerified) {
            Evidence::PriorVerified
        } else {
            Evidence::RefusedBeforeEffect
        };
        let code = match self
            .refused_step(&m.conversation_id, cause, evidence)
            .await?
        {
            Step::Handoff => {
                let request = ConversationAgentSwitch {
                    conversation_id: m.conversation_id.clone(),
                    organization_id: m.organization_id.clone(),
                    request_id: m.request_id.clone(),
                    initiator_principal_id: m.initiator_principal_id.clone(),
                    initiator_surface_id: m.initiator_surface_id.clone(),
                    prior_agent: m.agent,
                    prior_model: m.prior_model.clone(),
                    prior_mode: m.prior_approval_mode,
                    requested_agent: m.agent,
                    requested_model: m.requested_model.clone(),
                    target_mode: m.prior_approval_mode,
                    origin: SwitchOrigin::SetModelFallback,
                    failure_code: None,
                    state: ConversationAgentSwitchState::Pending,
                    requested_at_ms: m.requested_at_ms,
                };
                match self.begin_selection_handoff(held, caller, request).await {
                    Ok(_) => return Ok(()),
                    Err(
                        error @ (ConversationError::ModelUnavailable
                        | ConversationError::ApprovalModeUnavailable
                        | ConversationError::AgentUnsupported),
                    ) => error_code(&error),
                    Err(ConversationError::TurnRunning) => {
                        ConversationErrorCode::ModelChangeNotApplied
                    }
                    Err(error) => return Err(error),
                }
            }
            Step::NotApplied(_) => ConversationErrorCode::ModelChangeNotApplied,
            _ => return Err(ConversationError::ModelChangeUncertain),
        };
        self.finish_native(m, Some(code)).await
    }

    async fn finish_native(
        &self,
        observed: &ConversationModelRequest,
        terminal_failure_code: Option<ConversationErrorCode>,
    ) -> Result<(), ConversationError> {
        let id = &observed.conversation_id;
        let state = if terminal_failure_code.is_some() {
            ConversationModelRequestState::NotApplied
        } else {
            self.invalidate_selection_usage_limit(
                SelectionChange::Model,
                id,
                &observed.request_id,
                ScheduleActor::model_request(observed),
            )
            .await?;
            ConversationModelRequestState::Applied
        };
        let expected = ConversationModelRequest {
            state,
            terminal_failure_code,
            ..observed.clone()
        };
        let write = contain_mode_terminal(async {
            self.inner
                .metadata
                .finish_model_change(id, &observed.request_id, state, terminal_failure_code)
                .await
        })
        .await;
        let terminal = match write {
            Ok(Ok(saved)) => Some(saved),
            _ => contain_mode_terminal(async {
                self.inner
                    .metadata
                    .selection(id, &observed.request_id)
                    .await
            })
            .await
            .ok()
            .and_then(Result::ok)
            .flatten()
            .and_then(SelectionRecord::native),
        };
        if terminal.as_ref() != Some(&expected) {
            if terminal.as_ref() != Some(observed) {
                let _ = self.retire_uncertain_model(id).await;
            }
            return Err(ConversationError::ModelChangeUncertain);
        }
        Ok(())
    }

    async fn replay_model(
        &self,
        original: &ConversationModelRequest,
    ) -> Result<ConversationModelSelection, ConversationError> {
        let saved = self
            .inner
            .metadata
            .selection(&original.conversation_id, &original.request_id)
            .await?
            .ok_or(ConversationError::ModelChangeUncertain)?;
        let (m, s) = match &saved {
            SelectionRecord::Native(m) => (m, None),
            SelectionRecord::Switch(s, Some(m)) => (m.as_ref(), Some(s)),
            _ => return Err(ConversationError::Metadata),
        };
        let expected = ConversationModelRequest {
            state: m.state,
            application: m.application.clone(),
            recovery: m.recovery,
            terminal_failure_code: m.terminal_failure_code,
            ..original.clone()
        };
        if &expected != m {
            return Err(ConversationError::ModelChangeUncertain);
        }
        if let Some(s) = s {
            handoff_selection(s)
        } else {
            saved_selection(m)
        }
    }

    async fn commit_applied_model_plan(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> Result<(), ConversationError> {
        self.inner.records.with(id, |kept| {
            kept.model_reconcile_owed = Some(request_id.to_owned());
        });
        self.reconcile_usage_limit_schedule(id).await?;
        self.inner.records.with(id, |kept| {
            if kept.model_reconcile_owed.as_deref() == Some(request_id) {
                kept.model_reconcile_owed = None;
            }
        });
        Ok(())
    }

    async fn retry_applied_model_plan(&self, id: &ConversationId) -> Result<(), ConversationError> {
        let owed = self.inner.records.read(id, |kept| {
            kept.and_then(|kept| kept.model_reconcile_owed.clone())
        });
        if let Some(request_id) = owed {
            self.commit_applied_model_plan(id, &request_id).await?;
        }
        Ok(())
    }

    pub(super) async fn reserved_for_submission(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
    ) -> Result<u32, ConversationError> {
        let identity = live.agent.provider_identity();
        let mut budget = live.model_budget.lock().await;
        if budget.identity != identity {
            let record = load_conversation(self.inner.metadata.as_ref(), id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            if record.model().as_str() != identity.model_id()
                || live.agent.approval_mode()
                    != Some(provider_approval_mode(record.approval_mode()))
            {
                return Err(ConversationError::ModelChangeUncertain);
            }
            let target = self
                .inner
                .agents
                .resolve_for(
                    record.agent().ok_or(ConversationError::AgentUnsupported)?,
                    record.model().as_str(),
                    record.approval_mode(),
                    &self.agent_brief(id).await?,
                )
                .await?;
            *budget = ModelBudget {
                identity,
                reserved_output_tokens: target.reserved_output_tokens,
            };
        }
        Ok(budget.reserved_output_tokens)
    }

    async fn retire_uncertain_model(&self, id: &ConversationId) -> Result<(), ConversationError> {
        let actor = ActionContext::new(
            "gateway",
            "model_recovery",
            format!("recovery-{}", Uuid::new_v4()),
        )
        .map_err(|_| ConversationError::ModelChangeUncertain)?;
        self.retire_selection_session(id, &actor)
            .await
            .map_err(|_| ConversationError::ModelChangeUncertain)
    }

    /// Settle a stopped request from its attributed SDK fact. No setting call
    /// is replayed. An unrecorded native result requires retiring that generation
    /// and verifying the committed prior configuration on a fresh attachment.
    pub(super) async fn recover_model_change(
        &self,
        held: SelectionHeld<'_>,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, caller)?;
        let Some(request) = self.inner.metadata.pending_model_change(id).await? else {
            return self.retry_applied_model_plan(id).await;
        };
        pending_model_for(self.access(), id, &record, &request)?;
        if matches!(
            request.application,
            Some(ConversationModelApplication::Refused(_))
        ) {
            return self.settle_refusal(held, caller, &request).await;
        }
        let request = if request.application.is_none() {
            let observation = ConversationModelApplication::Uncertain(Cause::Interrupted);
            let saved = self
                .inner
                .metadata
                .observe_model_application(id, &request.request_id, observation.clone())
                .await?;
            if saved != request.observed(observation)? {
                return Err(ConversationError::ModelChangeUncertain);
            }
            saved
        } else {
            request
        };
        self.finish_stopped_selection(id)
            .await
            .map_err(|_| ConversationError::ModelChangeUncertain)?;
        let committed = self
            .committed_history(id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let matching = committed
            .snapshot()
            .map(|snapshot| acknowledged_model_selection(&request, snapshot))
            .transpose()?
            .flatten();
        let (application, identity) = if let Some(selection) = matching {
            if let Some(ConversationModelApplication::Uncertain(cause)) = request.application {
                let facts = Facts {
                    cause,
                    evidence: Evidence::RequestedCommitted,
                    idle: false,
                    history: true,
                };
                if next_step(facts) != Step::Applied {
                    return Err(ConversationError::ModelChangeUncertain);
                }
            }
            (
                ConversationModelApplication::Applied(selection),
                request.requested_identity.clone(),
            )
        } else {
            if committed
                .snapshot()
                .is_some_and(|snapshot| snapshot.provider != request.prior_identity)
            {
                return Err(ConversationError::ModelChangeUncertain);
            }
            let Some(ConversationModelApplication::Uncertain(cause)) = request.application else {
                return Err(ConversationError::ModelChangeUncertain);
            };
            self.retire_uncertain_model(id).await?;
            let restored = self.resolve_unchecked(id, caller).await?;
            let _ = restored.join_attachment_owner().await;
            if restored.agent.attachment_status().phase() != AttachmentPhase::Attached
                || restored.agent.provider_identity() != request.prior_identity
                || restored.agent.approval_mode()
                    != Some(provider_approval_mode(request.prior_approval_mode))
            {
                return Err(ConversationError::ModelChangeUncertain);
            }
            drop(restored);
            let refused = ConversationModelApplication::Refused(cause);
            let saved = self
                .inner
                .metadata
                .observe_model_application(id, &request.request_id, refused.clone())
                .await?;
            if saved != request.observed(refused)? {
                return Err(ConversationError::ModelChangeUncertain);
            }
            self.settle_refusal(held, caller, &saved).await?;
            self.inner.live_changes.publish(id);
            return Ok(());
        };
        if let Some(live) = self.live_now(id, caller).await? {
            if live.agent.provider_identity() != identity
                || live.agent.attachment_status().phase() != AttachmentPhase::Attached
            {
                self.retire_uncertain_model(id).await?;
            }
        }
        let observed = request.observed(application.clone())?;
        let saved = self
            .inner
            .metadata
            .observe_model_application(id, &observed.request_id, application.clone())
            .await?;
        if saved != observed {
            return Err(ConversationError::ModelChangeUncertain);
        }
        self.finish_native(&observed, None).await?;
        let ConversationModelApplication::Applied(applied) = application else {
            return Err(ConversationError::ModelChangeUncertain);
        };

        if let Some(live) = self.live_now(id, caller).await? {
            if live.agent.provider_identity() != identity {
                return Err(ConversationError::ModelChangeUncertain);
            }
            {
                let selection = applied;
                live.projection.lock().await.model_selection(
                    selection.model.as_str().into(),
                    selection.approval_mode,
                    selection.effect,
                );
            }
        }
        self.commit_applied_model_plan(id, &request.request_id)
            .await?;
        self.inner.live_changes.publish(id);
        Ok(())
    }

    /// Restore presentation only from the same native/request relationship
    /// recovery uses, plus a matching terminal metadata commit. The preset in
    /// that historical application may precede an independent preset choice.
    pub(super) async fn confirmed_model_effect(
        &self,
        record: &Conversation,
        snapshot: Option<&SessionSnapshot>,
    ) -> Result<Option<ConversationModelChangeEffect>, ConversationError> {
        let Some(snapshot) = snapshot else {
            return Ok(None);
        };
        let Some(saved) = snapshot.model_change.as_ref() else {
            return Ok(None);
        };
        let Some(request) = self
            .inner
            .metadata
            .selection(record.id(), saved.actor().request_id())
            .await?
            .and_then(SelectionRecord::native)
        else {
            return Ok(None);
        };
        let Ok(committed) = saved_selection(&request) else {
            return Ok(None);
        };
        if request.conversation_id != *record.id()
            || request.organization_id != *record.organization()
            || Some(request.agent) != record.agent()
            || committed.model != *record.model()
        {
            return Ok(None);
        }
        let Ok(Some(acknowledged)) = acknowledged_model_selection(&request, snapshot) else {
            return Ok(None);
        };
        Ok((acknowledged == committed).then_some(committed.effect))
    }

    pub(super) async fn read_pending_model_change(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<(ConversationView, Option<CommittedCursor>)>, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_reader(&record, caller)?;
        let Some(request) = self.inner.metadata.pending_model_change(id).await? else {
            return Ok(None);
        };
        pending_model_for(self.access(), id, &record, &request)?;
        let change = ConversationModelChangeView {
            request_id: request.request_id,
            requested_model: request.requested_model.as_str().into(),
            status: if request.application.is_none() {
                ConversationModelChangeStatus::Changing
            } else {
                ConversationModelChangeStatus::RecoveryRequired
            },
        };
        let slot = self.readable_slot(id).await?;
        let live = slot
            .as_ref()
            .and_then(|slot| slot.value.get())
            .and_then(|value| value.as_ref().ok())
            .cloned();
        let (committed, order) = self.committed_with_order(id).await?;
        let (view, cursor) = if let Some(live) = &live {
            let active = live.agent.active_execution_id();
            let mut projection = live.projection.lock().await;
            if projection.replace_committed(&committed, &order, active.as_ref()) {
                projection.transcript_state(committed.state().into_view());
            }
            projection.lifecycle(lifecycle_view(&live.agent));
            (
                projection.read_with_model_change(Some(change)),
                projection.committed_cursor(),
            )
        } else {
            let projection = self.detached(id, &committed, &order);
            (
                projection.read_with_model_change(Some(change)),
                projection.committed_cursor(),
            )
        };
        let read = self
            .pending_selection_read(
                (view, cursor),
                &record,
                id,
                caller,
                live.as_ref(),
                committed.snapshot(),
            )
            .await?;
        Ok(Some(read))
    }

    /// A pending selection disables new work, while reviews keep the exact
    /// live invocation that still owns them. A detached record answers none.
    pub(super) async fn pending_selection_read(
        &self,
        (mut view, cursor): (ConversationView, Option<CommittedCursor>),
        record: &Conversation,
        id: &ConversationId,
        caller: &ConversationCaller,
        live: Option<&Arc<LiveConversation>>,
        snapshot: Option<&SessionSnapshot>,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        view.selection = Some(ConversationSelectionView {
            agent: record.agent().ok_or(ConversationError::AgentUnsupported)?,
            model: record.model().as_str().into(),
            approval_mode: record.approval_mode(),
        });
        if view.approval_mode_change.is_some() || view.model_change.is_some() {
            view.capabilities.queue = false;
            view.capabilities.steer = false;
            view.capabilities.resume = false;
        }
        if live.is_none() {
            view.capabilities.permissions = false;
            view.permissions.clear();
            view.questions.clear();
        }
        view.title = self.title(id).await;
        view.sandbox = self.sandbox_view(id);
        self.check_view_access(id, caller).await?;
        if let Some(live) = live {
            let current = self.readable_slot(id).await?;
            if !current
                .as_ref()
                .and_then(|slot| slot.value.get())
                .and_then(|value| value.as_ref().ok())
                .is_some_and(|known| Arc::ptr_eq(known, live))
            {
                return Err(ConversationError::Agent(AgentError::Closed));
            }
        }

        let view = if let Some(live) = live {
            super::app_calls::with_reviews(
                view,
                agent_review_entries(&live.agent, snapshot),
                live.app_reviews.entries(),
                agent_question_entries(&live.agent, snapshot, &|initiator| {
                    self.ask_is_for(record, initiator, caller)
                }),
            )
        } else {
            bound_view(view)
        };
        let view = self.with_background_tasks(id, view).await?;
        self.check_view_access(id, caller).await?;
        Ok((view, cursor))
    }

    pub(super) async fn refuse_pending_model_change(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, caller)?;
        if self
            .inner
            .metadata
            .pending_model_change(id)
            .await?
            .is_some()
        {
            Err(ConversationError::ModelChangeUncertain)
        } else {
            Ok(())
        }
    }
}

/// The SDK owns the validated native fact; the metadata request owns its
/// original actor and intent. Recovery and publication join them here.
fn acknowledged_model_selection(
    request: &ConversationModelRequest,
    snapshot: &SessionSnapshot,
) -> Result<Option<ConversationModelSelection>, ConversationError> {
    let Some(saved) = snapshot.model_change.as_ref().filter(|saved| {
        saved.actor().principal_id() == request.initiator_principal_id.as_str()
            && saved.actor().surface_id() == request.initiator_surface_id
            && saved.actor().request_id() == request.request_id
            && saved.change().before() == &request.prior_identity
            && saved.change().after() == &request.requested_identity
    }) else {
        return Ok(None);
    };
    if &snapshot.provider != saved.change().after() {
        return Err(ConversationError::ModelChangeUncertain);
    }
    let approval_mode = match saved.configuration().approval_mode() {
        Some(ApprovalMode::Ask) => ConversationApprovalMode::Ask,
        Some(ApprovalMode::Auto) => ConversationApprovalMode::Auto,
        Some(ApprovalMode::Full) => ConversationApprovalMode::Full,
        None => return Err(ConversationError::ModelChangeUncertain),
    };
    let effect = match saved.timing() {
        Some(ModelChangeTiming::SubsequentResponses) => {
            ConversationModelChangeEffect::SubsequentResponses
        }
        Some(ModelChangeTiming::NextTurn) => ConversationModelChangeEffect::NextTurn,
        None => return Err(ConversationError::ModelChangeUncertain),
    };
    Ok(Some(ConversationModelSelection {
        model: request.requested_model.clone(),
        approval_mode,
        effect,
    }))
}

fn saved_selection(
    request: &ConversationModelRequest,
) -> Result<ConversationModelSelection, ConversationError> {
    match (&request.state, &request.application) {
        (
            ConversationModelRequestState::Applied,
            Some(ConversationModelApplication::Applied(selection)),
        ) => Ok(selection.clone()),
        (
            ConversationModelRequestState::NotApplied,
            Some(ConversationModelApplication::Refused(_)),
        ) => match request.terminal_failure_code {
            Some(code) if code != ConversationErrorCode::ModelChangeNotApplied => {
                Err(ConversationError::SelectionNotApplied { code })
            }
            _ => Err(ConversationError::ModelChangeNotApplied),
        },
        _ => Err(ConversationError::ModelChangeUncertain),
    }
}

/// Correlate adapter-returned pending intent before it authorizes retirement
/// or is joined into a publication. Ownership is the loaded record's.
fn pending_model_for(
    access: OwnerAccess<'_>,
    id: &ConversationId,
    record: &Conversation,
    request: &ConversationModelRequest,
) -> Result<(), ConversationError> {
    if request.conversation_id != *id
        || request.organization_id != *record.organization()
        || Some(request.agent) != record.agent()
        || request.prior_model != *record.model()
        || request.prior_approval_mode != record.approval_mode()
        || request.prior_identity.model_id() != request.prior_model.as_str()
        || request.requested_identity.model_id() != request.requested_model.as_str()
        || request.prior_identity.name() != request.requested_identity.name()
        || request.state != ConversationModelRequestState::Pending
        || request.prior_model == request.requested_model
    {
        return Err(ConversationError::ModelChangeUncertain);
    }
    ActionContext::new(
        request.initiator_principal_id.as_str(),
        request.initiator_surface_id.as_str(),
        request.request_id.as_str(),
    )
    .map_err(|_| ConversationError::ModelChangeUncertain)?;
    initiator_may_act(
        access,
        record,
        &request.initiator_principal_id,
        ConversationError::ModelChangeUncertain,
    )
}

fn native_cause(cause: ModelChangeCause) -> Cause {
    match cause {
        ModelChangeCause::LiveChangeUnsupported => Cause::LiveChangeUnsupported,
        ModelChangeCause::ProviderDeclined => Cause::ProviderDeclined,
        ModelChangeCause::ProviderAnswer => Cause::ProviderAnswer,
        ModelChangeCause::Audit => Cause::Audit,
        ModelChangeCause::UnstartedWork => Cause::UnstartedWork,
        ModelChangeCause::InvalidConfiguration => Cause::InvalidConfiguration,
        ModelChangeCause::OtherContext => Cause::OtherContext,
        ModelChangeCause::ToolsUnsupported => Cause::ToolsUnsupported,
        ModelChangeCause::Persistence => Cause::Persistence,
        ModelChangeCause::Interrupted => Cause::Interrupted,
    }
}

fn handoff_selection(
    s: &ConversationAgentSwitch,
) -> Result<ConversationModelSelection, ConversationError> {
    let approval_mode = switch_answer(s)?.ok_or(ConversationError::ModelChangeNotApplied)?;
    Ok(ConversationModelSelection {
        model: s.requested_model.clone(),
        approval_mode,
        effect: ConversationModelChangeEffect::NextTurn,
    })
}

fn validate_request(
    saved: &SelectionRecord,
    id: &ConversationId,
    caller: &ConversationCaller,
    expected_agent: Option<AgentId>,
    model: &ConversationModelId,
) -> Result<(), ConversationError> {
    let (conversation, organization, principal, surface, request, agent, target) = match saved {
        SelectionRecord::Native(m) => (
            &m.conversation_id,
            &m.organization_id,
            &m.initiator_principal_id,
            &m.initiator_surface_id,
            &m.request_id,
            m.agent,
            &m.requested_model,
        ),
        SelectionRecord::Switch(s, _) if s.origin != SwitchOrigin::SwitchAgent => (
            &s.conversation_id,
            &s.organization_id,
            &s.initiator_principal_id,
            &s.initiator_surface_id,
            &s.request_id,
            s.requested_agent,
            &s.requested_model,
        ),
        _ => return Err(ConversationError::RequestConflict),
    };
    if conversation != id
        || organization != &caller.organization_id
        || principal != &caller.principal_id
        || surface != &caller.surface_id
        || request != &caller.action_id
        || expected_agent.is_some_and(|a| a != agent)
        || target != model
    {
        return Err(ConversationError::RequestConflict);
    }
    Ok(())
}
