use super::super::records::SelectionHeld;
use super::super::{
    contain_mode_terminal, pending_for, provider_approval_mode, supervised, ConversationCaller,
    ConversationService,
};
use crate::application::metadata_target::load_conversation;
use crate::application::{
    ConversationError, ConversationModeApplication, ConversationModeAuditPhase,
    ConversationModeRequest, ConversationModeRequestState,
};
use nessa_agent_engine::handles::{Applied, Phase};
use nessa_agent_ports::agent_execution::providers::SessionConfigurationKind;
use nessa_agent_ports::agent_execution::sessions::CommittedSession;
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::ConversationApprovalMode;

impl ConversationService {
    pub(in crate::application::service) async fn recover_mode_change(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, caller)?;
        let Some(request) = self.inner.metadata.pending_mode_change(id).await? else {
            return Ok(());
        };
        let mut request = pending_for(self.access(), id, &record, request)?;
        if request.prior == request.requested {
            match request.application {
                None
                | Some(
                    ConversationModeApplication::Applied | ConversationModeApplication::Deferred,
                ) => {}
                Some(
                    ConversationModeApplication::Refused | ConversationModeApplication::Uncertain,
                ) => return Err(ConversationError::ApprovalModeUncertain),
            }
        }
        if request.prior != request.requested {
            self.finish_stopped_selection(id).await?;
        }
        let committed = self.committed_history(id).await?;
        let configuration = committed
            .as_ref()
            .and_then(CommittedSession::snapshot)
            .and_then(|snapshot| snapshot.current_configuration.as_ref());
        if request.prior == request.requested
            || configuration.is_some_and(|configuration| {
                configuration.kind() == SessionConfigurationKind::ApprovalMode
                    && configuration.actor().principal_id()
                        == request.initiator_principal_id.as_str()
                    && configuration.actor().surface_id() == request.initiator_surface_id
                    && configuration.actor().request_id() == request.request_id
                    && configuration.after().approval_mode()
                        == Some(provider_approval_mode(request.requested))
                    && configuration.before().is_some_and(|prior| {
                        prior.approval_mode() == Some(provider_approval_mode(request.prior))
                    })
            })
        {
            let application = if request.prior == request.requested {
                request
                    .application
                    .unwrap_or(ConversationModeApplication::Applied)
            } else {
                ConversationModeApplication::Applied
            };
            let observed = ConversationModeRequest {
                application: Some(application),
                ..request
            };
            let saved = self
                .inner
                .metadata
                .observe_mode_application(id, &observed.request_id, application)
                .await?;
            if saved != observed {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            self.inner
                .mode_audit
                .record(
                    observed.clone(),
                    ConversationModeAuditPhase::RecoveryApplied,
                )
                .await
                .map_err(|_| ConversationError::Audit)?;
            if let Some(live) = self.live_now(id, caller).await? {
                if live.agent.settings().approval_mode()
                    != Some(provider_approval_mode(observed.requested))
                {
                    if observed.prior == observed.requested {
                        return Err(ConversationError::ApprovalModeUncertain);
                    }
                    self.retire_mode_session(id).await?;
                }
            }
            let expected = ConversationModeRequest {
                state: ConversationModeRequestState::Applied,
                ..observed
            };
            let written = contain_mode_terminal(async {
                self.inner
                    .metadata
                    .finish_mode_change(
                        id,
                        &expected.request_id,
                        ConversationModeRequestState::Applied,
                    )
                    .await
            })
            .await;
            let terminal = match written {
                Ok(Ok(request)) => Some(request),
                _ => contain_mode_terminal(async {
                    self.inner
                        .metadata
                        .mode_change(id, &expected.request_id)
                        .await
                })
                .await
                .ok()
                .and_then(Result::ok)
                .flatten(),
            };
            if terminal.as_ref() != Some(&expected) {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            if let Some(live) = self.live_now(id, caller).await? {
                live.projection
                    .lock()
                    .await
                    .approval_mode(expected.requested);
            }
            return Ok(());
        }
        if configuration.is_some_and(|configuration| {
            configuration.after().approval_mode() != Some(provider_approval_mode(request.prior))
        }) {
            return Err(ConversationError::ApprovalModeUncertain);
        }
        self.retire_mode_session(id).await?;
        if request.application.is_none() {
            self.inner
                .metadata
                .observe_mode_application(
                    id,
                    &request.request_id,
                    ConversationModeApplication::Uncertain,
                )
                .await?;
            request = ConversationModeRequest {
                application: Some(ConversationModeApplication::Uncertain),
                ..request
            };
        }
        self.inner
            .mode_audit
            .record(request.clone(), ConversationModeAuditPhase::Application)
            .await
            .map_err(|_| ConversationError::Audit)?;
        let live = self.resolve_unchecked(id, caller).await?;
        let _ = live.join_attachment_owner().await;
        if live.agent.state().phase() != Phase::Ready
            || live.agent.settings().approval_mode() != Some(provider_approval_mode(request.prior))
        {
            return Err(ConversationError::ApprovalModeUncertain);
        }
        self.inner
            .mode_audit
            .record(
                request.clone(),
                ConversationModeAuditPhase::RecoveryRestored,
            )
            .await
            .map_err(|_| ConversationError::Audit)?;
        self.inner
            .metadata
            .finish_mode_change(
                id,
                &request.request_id,
                ConversationModeRequestState::NotApplied,
            )
            .await?;
        Ok(())
    }

    pub async fn set_approval_mode(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        mode: ConversationApprovalMode,
    ) -> Result<ConversationApprovalMode, ConversationError> {
        let service = self.clone();
        let changed = (self.inner.live_changes.clone(), id.clone());
        let asked = (self.clone(), id.clone(), caller.action_id.clone());
        supervised(async move {
            let result = async move {
            let _admission = service.admit().await?;
            let _mode = service.inner.records.mode_changes().lock(&id).await;
            let actor = caller.actor()?;
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            service.inner.environment.has_not_moved(&id).await?;
            let matches_call = |request: &ConversationModeRequest| {
                request.conversation_id == id
                    && request.request_id == caller.action_id
                    && request.requested == mode
                    && request.organization_id == caller.organization_id
                    && request.initiator_principal_id == caller.principal_id
                    && request.initiator_surface_id == caller.surface_id
            };
            let saved_result = |request: &ConversationModeRequest| match request.state {
                ConversationModeRequestState::Applied if matches!(request.application, Some(ConversationModeApplication::Applied | ConversationModeApplication::Deferred)) => Ok(request.requested),
                ConversationModeRequestState::Applied | ConversationModeRequestState::Pending => Err(ConversationError::ApprovalModeUncertain),
                ConversationModeRequestState::NotApplied if request.application.is_some() => Err(ConversationError::ApprovalModeNotApplied),
                ConversationModeRequestState::NotApplied => Err(ConversationError::ApprovalModeUncertain),
            };
            if let Some(existing) = service
                .inner
                .metadata
                .mode_change(&id, &caller.action_id)
                .await?
            {
                if !matches_call(&existing) {
                    return Err(ConversationError::RequestConflict);
                }
                let saved = saved_result(&existing);
                if matches!(saved, Ok(ConversationApprovalMode::Full))
                    && existing.prior != ConversationApprovalMode::Full
                    && record.approval_mode() == ConversationApprovalMode::Full
                {
                    let slot = service.inner.conversations.lock().await.get(&id).cloned();
                    if let Some(slot) = slot {
                        if let Ok(live) = service.wait_for_slot(&id, slot).await {
                            let allowed = super::raised_access::replay_unsettled(
                                &id,
                                &live,
                                &actor,
                                &existing.request_id,
                            )
                            .await;
                            service.inner.live_changes.publish(&id);
                            allowed?;
                        }
                    }
                }
                return saved;
            }
            if service.inner.metadata.pending_agent_switch(&id).await?.is_some() {
                return Err(ConversationError::RequestConflict);
            }
            service.recover_model_change(SelectionHeld::of_guard(&_mode), &id, &caller).await?;
            service.refuse_pending_model_change(&id, &caller).await?;
            if service.inner.metadata.pending_mode_change(&id).await?.is_some() {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            let agent = record.agent().ok_or(ConversationError::AgentUnsupported)?;
            let place = service.agent_brief(&id).await?.by(&caller);
            service
                .inner
                .agents
                .resolve_for(agent, record.model().as_str(), mode, &place)
                .await?;
            let live_slot = service.inner.conversations.lock().await.get(&id).cloned();
            let live = if let Some(slot) = live_slot {
                Some(service.wait_for_slot(&id, slot).await?)
            } else if mode != record.approval_mode()
                && service.committed_history(&id).await?.is_some_and(|committed| {
                    committed.snapshot().is_some_and(|snapshot| snapshot.current_configuration.is_some())
                })
            {
                Some(service.resolve(&id, &caller).await?)
            } else {
                None
            };
            if let Some(live) = &live {
                let _ = live.join_attachment_owner().await;
                if live.agent.state().phase() != Phase::Ready {
                    return Err(ConversationError::ApprovalModeUncertain);
                }
                if live.agent.settings().approval_mode()
                    != Some(provider_approval_mode(record.approval_mode()))
                {
                    return Err(ConversationError::ApprovalModeNotApplied);
                }
            }
            let intent = ConversationModeRequest {
                conversation_id: id.clone(),
                organization_id: caller.organization_id.clone(),
                    request_id: caller.action_id.clone(),
                    initiator_principal_id: caller.principal_id.clone(),
                    initiator_surface_id: caller.surface_id.clone(),
                    prior: record.approval_mode(),
                    requested: mode,
                    state: ConversationModeRequestState::Pending,
                application: None,
                requested_at_ms: service.inner.clock.unix_milliseconds(),
            };
            let request = match service.inner.metadata.begin_mode_change(intent.clone()).await {
                Ok(request) => request,
                Err(error) => {
                    return match service.inner.metadata.mode_change(&id, &caller.action_id).await {
                        Ok(Some(_)) | Err(_) => Err(ConversationError::ApprovalModeUncertain),
                        Ok(None) => Err(error),
                    };
                }
            };
            if request.state != ConversationModeRequestState::Pending {
                if !matches_call(&request) {
                    return Err(ConversationError::RequestConflict);
                }
                return saved_result(&request);
            }
            if request != intent {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            if intent.prior != intent.requested {
                service.inner.live_changes.publish(&id);
            }
            let application = match &live {
                None => ConversationModeApplication::Deferred,
                Some(_) if mode == intent.prior => ConversationModeApplication::Applied,
                Some(live) => match live
                    .agent
                    .acting_as(actor.clone().into())
                    .settings()
                    .set_approval_mode(provider_approval_mode(mode))
                    .await
                {
                    Ok(_) => ConversationModeApplication::Applied,
                    Err(failure) => match failure.applied() {
                        Applied::No => ConversationModeApplication::Refused,
                        Applied::Unknown => ConversationModeApplication::Uncertain,
                    },
                },
            };
            match service
                .inner
                .metadata
                .observe_mode_application(&id, &intent.request_id, application)
                .await {
                    Ok(_) => {},
                    Err(error) => {
                        drop(live);
                        if intent.prior != intent.requested {
                            let _ = service.retire_mode_session(&id).await;
                        }
                        return Err(error);
                    }
                };
            let request = ConversationModeRequest {
                application: Some(application),
                ..intent
            };
            if service
                .inner
                .mode_audit
                .record(request.clone(), ConversationModeAuditPhase::Application)
                .await
                .is_err()
            {
                drop(live);
                let _ = service.recover_mode_change(&id, &caller).await;
                return Err(ConversationError::Audit);
            }
            if application == ConversationModeApplication::Uncertain {
                drop(live);
                if let Err(error) = service.recover_mode_change(&id, &caller).await {
                    tracing::warn!(conversation_id = %id, %error, "approval-mode recovery remains pending");
                }
                return Err(ConversationError::ApprovalModeUncertain);
            }
            let state = if application == ConversationModeApplication::Refused {
                ConversationModeRequestState::NotApplied
            } else { ConversationModeRequestState::Applied };
            let expected = ConversationModeRequest {state, ..request};
            let write = contain_mode_terminal(async {
                service.inner.metadata.finish_mode_change(
                    &id, &expected.request_id, state,
                ).await
            }).await;
            let terminal = match write {
                Ok(Ok(terminal)) => Some(terminal),
                Ok(Err(_)) | Err(_) => contain_mode_terminal(async {
                    service.inner.metadata.mode_change(&id, &expected.request_id).await
                }).await.ok().and_then(Result::ok).flatten(),
            }.filter(|terminal| terminal == &expected);
            let Some(terminal) = terminal else {
                drop(live);
                if expected.prior == expected.requested
                    || service.retire_mode_session(&id).await.is_ok()
                {
                    let _ = service.recover_mode_change(&id, &caller).await;
                }
                return Err(ConversationError::ApprovalModeUncertain);
            };
            if terminal.state == ConversationModeRequestState::NotApplied {
                return Err(ConversationError::ApprovalModeNotApplied);
            }
            if let Some(live) = live {
                live.projection.lock().await.approval_mode(terminal.requested);
                if terminal.requested == ConversationApprovalMode::Full
                    && terminal.prior != ConversationApprovalMode::Full
                {
                    let allowed = super::raised_access::allow_waiting_reviews(
                        &id,
                        &live,
                        &actor,
                        &terminal.request_id,
                    )
                    .await;
                    service.inner.live_changes.publish(&id);
                    allowed?;
                }
            }
            Ok(terminal.requested)
            }
            .await;
            changed.0.publish(&changed.1);
            match result {
                Err(error) => {
                    let begun = asked.0.inner.metadata.mode_change(&asked.1, &asked.2).await;
                    Err(match begun {
                        Ok(None) => error,
                        Ok(Some(_)) | Err(_) => error.after_it_began(),
                    })
                }
                done => done,
            }
        })
        .await
    }
}
