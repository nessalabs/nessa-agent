use super::super::reviewing::decision_log::FollowUp;
use super::super::sharing::team_models::Running;
use super::super::{
    conversation_session, load_conversation, ConversationCaller, ConversationDisposition,
    ConversationError, ConversationId, ConversationService, SubmissionMode, SubmissionReceipt,
    SubmitFailure, SubmittedMessage, Writer,
};
use crate::application::{error_code, TeamTurnStart};
use crate::domain::{Conversation, ConversationRefusal};
use crate::timer::clock;
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::executions::{
    AgentSource, ExecutionId, Initiation, Initiator, InvocationStage,
};
use nessa_agent_engine::agent_execution::commands::MutationCoordinator;
use nessa_agent_engine::handles::{Phase, RecoveryError, Stage, StopError, Stopped, Turn};
use nessa_agent_ports::agent_execution::commands::{
    CreationFuture, CreationInitializationFailure, CreationStorage, CreationTaskFault,
    MutationBinding, MutationFailure, MutationOperation, MutationOutcome, MutationPlan,
    MutationReceipt, MutationStage, MutationTarget,
};
use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_view::view::is_interaction_key;
use nessa_telemetry::Run;
use nessa_types::app_identity::ExtensionAppId;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use tokio::sync::{OwnedMutexGuard, OwnedRwLockReadGuard};

impl ConversationService {
    pub(in crate::application::service) async fn recover_submission_selection(
        &self,
        held: super::super::SelectionHeld<'_>,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        self.recover_mode_change(id, caller).await?;
        self.recover_model_change(held, id, caller).await?;
        self.refuse_pending_model_change(id, caller).await?;
        if let Some(pending) = self.inner.metadata.pending_agent_switch(id).await? {
            self.carry_switch(held, caller, &pending).await?;
        }
        Ok(())
    }

    pub(in crate::application::service) async fn classify_selection(
        &self,
        id: &ConversationId,
        expected: &(super::super::AgentId, super::super::ConversationModelId),
    ) -> Result<MutationPlan, ConversationError> {
        let current = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        Ok(if current.agent() != Some(expected.0) {
            MutationPlan::AgentChanged
        } else if current.model() != &expected.1 {
            MutationPlan::ModelChanged
        } else {
            MutationPlan::Effect
        })
    }

    pub async fn may_submit(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        ensure_live(self, id, caller).await
    }

    pub fn commands(&self) -> Option<Arc<dyn CreationStorage>> {
        self.inner.sending.commands.clone()
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn submit_command(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        initiation: Initiation,
        offers_remember: bool,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
    ) -> Result<SubmittedCommand, MutationFailure<ConversationError>> {
        self.submit_command_notifying(
            storage,
            id,
            caller,
            initiation,
            offers_remember,
            execution_id,
            message,
            mode,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn submit_command_notifying(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        initiation: Initiation,
        offers_remember: bool,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        on_admission: Option<Arc<dyn AdmissionNotice>>,
    ) -> Result<SubmittedCommand, MutationFailure<ConversationError>> {
        self.submit_command_for(
            storage,
            id,
            caller.clone(),
            caller,
            initiation,
            offers_remember,
            execution_id,
            message,
            mode,
            on_admission,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn submit_command_for(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        access: ConversationCaller,
        command: ConversationCaller,
        initiation: Initiation,
        offers_remember: bool,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        on_admission: Option<Arc<dyn AdmissionNotice>>,
    ) -> Result<SubmittedCommand, MutationFailure<ConversationError>> {
        let steered =
            matches!(mode, SubmissionMode::Steer).then(|| (id.clone(), execution_id.clone()));
        let service = self.clone();
        let submitted = nessa_telemetry::spawn(async move {
            let _threads = service.thread_admission(&id).await;
            service
                .submit_command_origin(
                    storage,
                    id,
                    access,
                    command,
                    initiation,
                    offers_remember,
                    execution_id,
                    message,
                    mode,
                    false,
                    on_admission,
                )
                .await
        })
        .await
        .map_err(|error| MutationFailure::TaskFault(CreationTaskFault::from_join_error(error)))?;
        match (submitted, steered) {
            (Err(MutationFailure::Target(error)), Some((id, execution)))
                if error.sounds_early() =>
            {
                Err(MutationFailure::Target(
                    if self.keeps_turn(&id, &execution).await {
                        error.after_it_began()
                    } else {
                        error
                    },
                ))
            }
            (done, _) => done,
        }
    }

    async fn keeps_turn(&self, id: &ConversationId, execution: &str) -> bool {
        let Ok(execution) = ExecutionId::new(execution) else {
            return false;
        };
        match self.has_submission(id, &execution).await {
            Ok(kept) => kept,
            Err(error) => error_code(&error) != SessionErrorCode::SessionUnreadable,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::application::service) async fn submit_command_origin(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        access: ConversationCaller,
        command: ConversationCaller,
        initiation: Initiation,
        offers_remember: bool,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        from_agent: bool,
        on_admission: Option<Arc<dyn AdmissionNotice>>,
    ) -> Result<SubmittedCommand, MutationFailure<ConversationError>> {
        self.submit_command_permitted(
            storage,
            id,
            access,
            command,
            initiation,
            offers_remember,
            execution_id,
            message,
            mode,
            from_agent,
            None,
            on_admission,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::application::service) async fn submit_command_permitted(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        access: ConversationCaller,
        command: ConversationCaller,
        initiation: Initiation,
        offers_remember: bool,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        from_agent: bool,
        selection: Option<Arc<SubmissionPermit>>,
        on_admission: Option<Arc<dyn AdmissionNotice>>,
    ) -> Result<SubmittedCommand, MutationFailure<ConversationError>> {
        let agent_source = match initiation.initiator() {
            Initiator::Agent(source) => Some(source),
            _ => None,
        };
        let binding = submit_binding(&id, &command, &execution_id, &message, mode, agent_source)
            .map_err(MutationFailure::Target)?;
        let binding = if from_agent {
            let mut digest = Sha256::new();
            digest.update(b"nessa.gateway.agent-submit\0");
            digest.update(binding.fingerprint());
            MutationBinding::new(
                binding.actor().clone(),
                binding.operation(),
                binding.target().clone(),
                binding.turn_id().as_str(),
                digest.finalize().into(),
            )
            .map_err(|_| MutationFailure::Target(ConversationError::InvalidInput))?
        } else {
            binding
        };
        Self::canonical_user_message(
            self.inner.limits.max_input_bytes,
            &execution_id,
            message.clone(),
        )
        .map_err(MutationFailure::Target)?;
        refuse_deleted(self, &id, &access)
            .await
            .map_err(MutationFailure::Target)?;
        if let Some(ask) = &message.follow_up_of {
            self.admit_follow_up(&id, &access, initiation.initiator(), ask, &execution_id)
                .await
                .map_err(MutationFailure::Target)?;
        }
        let follow_up = message.follow_up_of.clone().map(|ask| FollowUp {
            conversation: id.clone(),
            ask_id: ask,
            caller: access.clone(),
            execution: execution_id.clone(),
            text: message.text.clone(),
        });
        let service = self.clone();
        let delivery = Arc::new(Mutex::new(None));
        let captured = delivery.clone();
        let answer = message.expected_ask_id.clone().map(|ask| (id.clone(), ask));
        let progress = nessa_telemetry::spawn(async move {
            let _admission = if selection.is_some() {
                None
            } else {
                Some(
                    service
                        .admit()
                        .await
                        .map_err(ConversationError::from)
                        .map_err(MutationFailure::Target)?,
                )
            };
            let guarded = message.expected_selection.is_some() || message.expected_ask_id.is_some();
            let coordinator = MutationCoordinator::new(storage);
            let plugin = service
                .sending_plugin(&access)
                .map_err(MutationFailure::Target)?;
            let mut target = SubmitTarget {
                run: Run::here(),
                plugin,
                service: service.clone(),
                id,
                caller: access,
                initiation,
                offers_remember,
                execution_id,
                message: Mutex::new(Some(message)),
                mode,
                delivery: captured,
                selection,
                on_admission,
            };
            if guarded && target.selection.is_none() {
                let locks = service.inner.records.mode_changes();
                let guard = match locks.try_lock(&target.id) {
                    Some(guard) => guard,
                    None => {
                        if let Some(receipt) = coordinator.lookup(&binding, &target).await? {
                            if receipt.stage() == MutationStage::Settled {
                                return Ok(receipt);
                            }
                        }
                        locks.lock(&target.id).await
                    }
                };
                target.selection = Some(Arc::new(SubmissionPermit {
                    profile: Default::default(),
                    _outer: None,
                    _selection: guard,
                }));
            }
            let taken = target.delivery.clone();
            coordinator
                .execute(binding, Arc::new(target))
                .await
                .map_err(|failure| match failure {
                    MutationFailure::Target(error)
                        if taken.lock().map_or(true, |taken| taken.is_some()) =>
                    {
                        MutationFailure::Target(error.after_it_began())
                    }
                    failure => failure,
                })
        })
        .await
        .map_err(|error| MutationFailure::TaskFault(CreationTaskFault::from_join_error(error)))??;
        if let (Some((id, ask)), Some(MutationOutcome::Dispatched)) = (answer, progress.outcome()) {
            if let Err(error) = self.repair_decision(&id, Some(&ask)).await {
                tracing::warn!(%id, ?error, "the dispatched answer still needs its decision recorded");
            }
        }
        if let (Some(follow_up), Some(MutationOutcome::Dispatched)) =
            (follow_up, progress.outcome())
        {
            self.keep_follow_up(follow_up).await;
        }
        match progress.outcome() {
            Some(MutationOutcome::NoEffect | MutationOutcome::RefusedBeforeAttempt) => {
                return Err(MutationFailure::Target(ConversationError::Revoked));
            }
            Some(
                MutationOutcome::ModelChangedBeforeAttempt
                | MutationOutcome::AgentChangedBeforeAttempt,
            ) => {
                return Err(MutationFailure::Target(ConversationError::SelectionChanged));
            }
            Some(MutationOutcome::AskChanged) => {
                return Err(MutationFailure::Target(ConversationError::AskChanged));
            }
            Some(MutationOutcome::RefusedAfterSave) => {
                return Err(MutationFailure::Target(ConversationError::RevokedAfterSave));
            }
            Some(MutationOutcome::UnavailableAfterSave) => {
                return Err(MutationFailure::Target(
                    ConversationError::UnavailableAfterSave,
                ));
            }
            _ => {}
        }
        let delivery = delivery
            .lock()
            .map_err(|_| MutationFailure::Target(ConversationError::Unavailable))?
            .take();
        Ok(SubmittedCommand { progress, delivery })
    }

    pub async fn current_submission(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
    ) -> Result<SubmissionReceipt, ConversationError> {
        let execution =
            ExecutionId::new(&execution_id).map_err(|_| ConversationError::InvalidInput)?;
        ensure_live(self, &id, &caller).await?;
        let committed = self
            .committed_history(&id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let snapshot = committed.snapshot().ok_or(ConversationError::NotFound)?;
        let record = snapshot
            .invocations
            .iter()
            .find(|record| record.request.execution_id == execution)
            .ok_or(ConversationError::NotFound)?;
        let stage = record.scheduling.last().map(|event| event.stage);
        let disposition = if record.result.is_some()
            || matches!(
                stage,
                Some(InvocationStage::Settled | InvocationStage::Cancelled)
            ) {
            ConversationDisposition::Settled
        } else if matches!(stage, Some(InvocationStage::Injected)) {
            ConversationDisposition::Injected
        } else {
            ConversationDisposition::Queued
        };
        Ok(SubmissionReceipt {
            execution_id,
            disposition,
        })
    }

    pub async fn stop_command(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
    ) -> Result<MutationReceipt, MutationFailure<ConversationError>> {
        self.stop_command_as(storage, id, caller.clone(), caller, execution_id)
            .await
    }

    pub async fn stop_command_as(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        access: ConversationCaller,
        command: ConversationCaller,
        execution_id: String,
    ) -> Result<MutationReceipt, MutationFailure<ConversationError>> {
        if self.inner.ownership.as_ref().is_some() {
            return self
                .stop_owned_command(storage, id, access, command, execution_id)
                .await;
        }
        let binding =
            stop_binding(&id, &command, &execution_id).map_err(MutationFailure::Target)?;
        ExecutionId::new(&execution_id)
            .map_err(|_| MutationFailure::Target(ConversationError::InvalidInput))?;
        refuse_deleted(self, &id, &access)
            .await
            .map_err(MutationFailure::Target)?;
        let service = self.clone();
        nessa_telemetry::spawn(async move {
            let _admission = service
                .admit()
                .await
                .map_err(ConversationError::from)
                .map_err(MutationFailure::Target)?;
            let target = Arc::new(StopTarget {
                service: service.clone(),
                id,
                caller: access,
                execution_id,
            });
            MutationCoordinator::new(storage)
                .execute(binding, target)
                .await
                .map_err(|failure| match failure {
                    MutationFailure::Target(error) => {
                        MutationFailure::Target(error.after_it_began())
                    }
                    failure => failure,
                })
        })
        .await
        .map_err(|error| MutationFailure::TaskFault(CreationTaskFault::from_join_error(error)))?
    }

    pub async fn lookup_command(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        binding: MutationBinding,
    ) -> Result<Option<MutationReceipt>, MutationFailure<ConversationError>> {
        let binding = if binding.operation() == MutationOperation::Stop
            && self.inner.ownership.as_ref().is_some()
        {
            ensure_live(self, &id, &caller)
                .await
                .map_err(MutationFailure::Target)?;
            self.selected_stop_lookup(storage.clone(), &binding).await?
        } else {
            binding
        };
        let target = LookupTarget {
            service: self.clone(),
            id,
            caller,
        };
        MutationCoordinator::new(storage)
            .lookup(&binding, &target)
            .await
    }

    pub fn submit_lookup(
        id: &ConversationId,
        caller: &ConversationCaller,
        execution_id: &str,
        message: &SubmittedMessage,
        mode: SubmissionMode,
    ) -> Result<MutationBinding, ConversationError> {
        submit_lookup_binding(id, caller, execution_id, message, mode)
    }

    pub fn stop_lookup(
        id: &ConversationId,
        caller: &ConversationCaller,
        execution_id: &str,
    ) -> Result<MutationBinding, ConversationError> {
        stop_lookup_binding(id, caller, execution_id)
    }
}

pub struct SubmittedCommand {
    pub progress: MutationReceipt,
    pub delivery: Option<SubmissionReceipt>,
}

pub(in crate::application::service) struct SubmissionPermit {
    pub(in crate::application::service) profile:
        std::sync::OnceLock<crate::application::TeamTurnStart>,
    pub(in crate::application::service) _outer:
        Option<(OwnedMutexGuard<()>, OwnedRwLockReadGuard<()>)>,
    pub(in crate::application::service) _selection: OwnedMutexGuard<()>,
}

struct SubmitTarget {
    run: Run,
    plugin: Option<ExtensionAppId>,
    service: ConversationService,
    id: ConversationId,
    caller: ConversationCaller,
    initiation: Initiation,
    offers_remember: bool,
    execution_id: String,
    message: Mutex<Option<SubmittedMessage>>,
    mode: SubmissionMode,
    delivery: Arc<Mutex<Option<SubmissionReceipt>>>,
    selection: Option<Arc<SubmissionPermit>>,
    on_admission: Option<Arc<dyn AdmissionNotice>>,
}
impl SubmitTarget {
    fn writer(&self) -> Writer {
        if let Some(plugin) = &self.plugin {
            return Writer::Plugin(plugin.clone());
        }
        match self.initiation.initiator() {
            Initiator::Agent(source) => Writer::Agent(source.clone()),
            _ => Writer::Person(self.initiation.clone(), self.offers_remember),
        }
    }

    async fn team_start(&self) -> Result<Option<(Conversation, TeamTurnStart)>, ConversationError> {
        if self.service.team_profiles().is_none() {
            return Ok(None);
        }
        let record = load_conversation(self.service.inner.metadata.as_ref(), &self.id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let start = self.service.turn_profile(&record).await?;
        Ok(start.map(|start| (record, start)))
    }

    async fn admit_team_start(
        &self,
        record: &Conversation,
        start: &TeamTurnStart,
    ) -> Result<(), ConversationError> {
        let running = Running::of(&start.profile, record.organization());
        let asked_by = self.caller.acting_for(self.initiation.initiator())?;
        self.service
            .admit_team_model(start, running, &self.id, &asked_by)
            .await
    }
}

impl MutationTarget for SubmitTarget {
    type Error = ConversationError;
    fn check(
        &self,
        _: &MutationBinding,
        _: Option<MutationStage>,
    ) -> CreationFuture<'_, (), Self::Error> {
        let service = self.service.clone();
        let id = self.id.clone();
        let caller = self.caller.clone();
        Box::pin(async move { ensure_live(&service, &id, &caller).await })
    }
    fn classify(&self, _: &MutationBinding) -> CreationFuture<'_, MutationPlan, Self::Error> {
        Box::pin(async move {
            let (expected, ask, spoken, returns_ask, text, voice_grant_id) = self
                .message
                .lock()
                .map_err(|_| ConversationError::Unavailable)?
                .as_ref()
                .map(|message| {
                    (
                        message.expected_selection.clone(),
                        message.expected_ask_id.clone(),
                        message.sent_from.as_ref().is_some_and(|from| from.spoken),
                        message.returns_ask,
                        message.text.clone(),
                        message.voice_grant_id.clone(),
                    )
                })
                .ok_or(ConversationError::RequestConflict)?;
            if let Some(ask) = ask {
                let origin = self
                    .service
                    .submission_origin(
                        &self.id,
                        &self.execution_id,
                        &self.writer().sender(),
                        &self.caller.surface_id,
                        self.initiation.initiator(),
                    )
                    .await?;
                let Some(settler) = super::super::reviewing::settle::settlement_of(
                    Some(&origin),
                    Some(&ask),
                    spoken,
                    returns_ask,
                ) else {
                    return Ok(MutationPlan::AskChanged);
                };
                let answer = self
                    .service
                    .settle_waiting_ask(
                        &self.id,
                        super::super::reviewing::settle::SettleAttempt {
                            settlement: settler,
                            caller: &self.caller,
                            initiator: self.initiation.initiator(),
                            expected: Some(&ask),
                            text: &text,
                            voice_grant_id: voice_grant_id.as_deref(),
                        },
                    )
                    .await?;
                if answer.is_none() {
                    return Ok(MutationPlan::AskChanged);
                }
            }
            let Some(expected) = expected else {
                let execution = ExecutionId::new(&self.execution_id)
                    .map_err(|_| ConversationError::InvalidInput)?;
                if !self.service.has_submission(&self.id, &execution).await? {
                    if let Some((record, start)) = self.team_start().await? {
                        self.admit_team_start(&record, &start).await?;
                    }
                }
                return Ok(MutationPlan::Effect);
            };
            let permit = self
                .selection
                .as_ref()
                .ok_or(ConversationError::Unavailable)?;
            let held = super::super::SelectionHeld::of_permit(permit);
            let execution = ExecutionId::new(&self.execution_id)
                .map_err(|_| ConversationError::InvalidInput)?;
            self.service
                .recover_submission_selection(held, &self.id, &self.caller)
                .await?;
            if self.service.has_submission(&self.id, &execution).await? {
                return Ok(MutationPlan::Effect);
            }
            if let Some((record, start)) = self.team_start().await? {
                if start.profile.agent != expected.0 {
                    return Ok(MutationPlan::AgentChanged);
                }
                if start.profile.model != expected.1 {
                    return Ok(MutationPlan::ModelChanged);
                }
                self.admit_team_start(&record, &start).await?;
                self.service
                    .align_profile_held(held, &record, &self.caller, &execution, &start)
                    .await?;
                permit
                    .profile
                    .set(start)
                    .map_err(|_| ConversationError::RequestConflict)?;
            }
            self.service.classify_selection(&self.id, &expected).await
        })
    }
    fn effect(
        &self,
        _: &MutationBinding,
    ) -> CreationFuture<'_, MutationOutcome, CreationInitializationFailure<Self::Error>> {
        let message = self
            .message
            .lock()
            .map_err(|_| ConversationError::Unavailable)
            .and_then(|mut message| message.take().ok_or(ConversationError::RequestConflict));
        let service = self.service.clone();
        let id = self.id.clone();
        let caller = self.caller.clone();
        let writer = self.writer();
        let execution_id = self.execution_id.clone();
        let mode = self.mode;
        let delivery = self.delivery.clone();
        let selection = self.selection.clone();
        let on_admission = self.on_admission.clone();
        Box::pin(self.run.carry(async move {
            let submitted = service
                .submit_admitted_as_permitted(
                    id,
                    caller,
                    execution_id,
                    message.map_err(CreationInitializationFailure::Target)?,
                    mode,
                    writer,
                    true,
                    selection,
                    on_admission,
                )
                .await
                .map_err(SubmitFailure::into_error);
            let receipt = match submitted {
                Err(ConversationError::AskChanged) => return Ok(MutationOutcome::AskChanged),
                Err(ConversationError::Revoked) => return Ok(MutationOutcome::NoEffect),
                Err(ConversationError::RevokedAfterSave) => {
                    return Ok(MutationOutcome::RefusedAfterSave)
                }
                Err(ConversationError::UnavailableAfterSave) => {
                    return Ok(MutationOutcome::UnavailableAfterSave)
                }
                Err(error) => return Err(CreationInitializationFailure::Target(error)),
                Ok(receipt) => receipt,
            };
            delivery
                .lock()
                .map_err(|_| ConversationError::Unavailable)
                .map_err(CreationInitializationFailure::Target)?
                .replace(receipt);
            Ok(MutationOutcome::Dispatched)
        }))
    }
}

pub(in crate::application::service) struct StopTarget {
    pub(in crate::application::service) service: ConversationService,
    pub(in crate::application::service) id: ConversationId,
    pub(in crate::application::service) caller: ConversationCaller,
    pub(in crate::application::service) execution_id: String,
}
impl MutationTarget for StopTarget {
    type Error = ConversationError;
    fn check(
        &self,
        _: &MutationBinding,
        _: Option<MutationStage>,
    ) -> CreationFuture<'_, (), Self::Error> {
        let service = self.service.clone();
        let id = self.id.clone();
        let caller = self.caller.clone();
        Box::pin(async move { ensure_live(&service, &id, &caller).await })
    }
    fn classify(&self, binding: &MutationBinding) -> CreationFuture<'_, MutationPlan, Self::Error> {
        let service = self.service.clone();
        let id = self.id.clone();
        let caller = self.caller.clone();
        let turn = binding.turn_id().clone();
        Box::pin(async move {
            if self.execution_id != turn.as_str() {
                return Err(ConversationError::RequestConflict);
            }
            let live = service.resolve(&id, &caller).await?;
            let agent = &live.agent;
            let message = agent.turn(turn.as_str()).await;
            let message = message.ok_or(ConversationError::NotFound)?;
            if is_over(&message).now_or_never().unwrap_or(false) {
                return Ok(MutationPlan::AlreadyFinal);
            }
            let state = agent.state();
            let runs = state.unfinished().iter().any(|unfinished| {
                unfinished.id() == message.id() && unfinished.stage() == Stage::Runs
            });
            if runs && state.phase() == Phase::Ready && !agent.about().stops_turns() {
                return Err(StopError::Unsupported.into());
            }
            Ok(MutationPlan::Effect)
        })
    }
    fn effect(
        &self,
        binding: &MutationBinding,
    ) -> CreationFuture<'_, MutationOutcome, CreationInitializationFailure<Self::Error>> {
        let service = self.service.clone();
        let id = self.id.clone();
        let caller = self.caller.clone();
        let turn = binding.turn_id().clone();
        let actor = binding.actor().clone();
        Box::pin(async move {
            let failed = CreationInitializationFailure::Target;
            let live = service.resolve(&id, &caller).await.map_err(failed)?;
            let _shared = service.shared_effect(&id, &caller).await.map_err(failed)?;
            let agent = live.agent.acting_as(actor.into());
            let message = agent.turn(turn.as_str()).await;
            let message = message.ok_or(failed(ConversationError::NotFound))?;
            let deadline = clock::now() + STOP_WAIT;
            loop {
                let error = match message.stop().await {
                    Ok(Stopped::Withdrawn) => {
                        service.turns_ended(&id);
                        return Ok(MutationOutcome::Withdrawn);
                    }
                    Ok(Stopped::Cut) => return Ok(MutationOutcome::Cancelled),
                    Err(StopError::Ended) => return Ok(MutationOutcome::AlreadyFinal),
                    Err(error) => error,
                };
                if !matches!(error, StopError::Closed | StopError::Undelivered(_)) {
                    return Err(failed(error.into()));
                }
                match clock::timeout(STOP_AGAIN, is_over(&message)).await {
                    Ok(true) => return Ok(MutationOutcome::AlreadyFinal),
                    Ok(false) => match agent.recovery().decline(message.id()).await {
                        Ok(()) => {
                            service.turns_ended(&id);
                            return Ok(MutationOutcome::Withdrawn);
                        }
                        Err(RecoveryError::NotOwed) => clock::sleep(STOP_AGAIN).await,
                        Err(error) => return Err(failed(error.into())),
                    },
                    Err(_) => {}
                }
                if clock::now() >= deadline {
                    return Err(failed(error.into()));
                }
            }
        })
    }
}

struct LookupTarget {
    service: ConversationService,
    id: ConversationId,
    caller: ConversationCaller,
}
impl MutationTarget for LookupTarget {
    type Error = ConversationError;
    fn check(
        &self,
        _: &MutationBinding,
        _: Option<MutationStage>,
    ) -> CreationFuture<'_, (), Self::Error> {
        let service = self.service.clone();
        let id = self.id.clone();
        let caller = self.caller.clone();
        Box::pin(async move { ensure_live(&service, &id, &caller).await })
    }
    fn classify(&self, _: &MutationBinding) -> CreationFuture<'_, MutationPlan, Self::Error> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn effect(
        &self,
        _: &MutationBinding,
    ) -> CreationFuture<'_, MutationOutcome, CreationInitializationFailure<Self::Error>> {
        Box::pin(async {
            Err(CreationInitializationFailure::Target(
                ConversationError::Unavailable,
            ))
        })
    }
}

async fn refuse_deleted(
    service: &ConversationService,
    id: &ConversationId,
    caller: &ConversationCaller,
) -> Result<(), ConversationError> {
    let Some(record) = load_conversation(service.inner.metadata.as_ref(), id).await? else {
        return Ok(());
    };
    match service.access().admit(&record, caller) {
        Err(ConversationRefusal::Deleted) => Err(ConversationError::Deleted),
        Err(ConversationRefusal::Unavailable) => Err(ConversationError::Metadata),
        Ok(()) | Err(ConversationRefusal::NotFound) => Ok(()),
    }
}

pub(in crate::application::service) async fn ensure_live(
    service: &ConversationService,
    id: &ConversationId,
    caller: &ConversationCaller,
) -> Result<(), ConversationError> {
    let record = load_conversation(service.inner.metadata.as_ref(), id)
        .await?
        .ok_or(ConversationError::NotFound)?;
    service.access().admit(&record, caller)?;
    Ok(())
}

const STOP_WAIT: std::time::Duration = std::time::Duration::from_secs(2);
const STOP_AGAIN: std::time::Duration = std::time::Duration::from_millis(100);

async fn is_over(message: &Turn) -> bool {
    match message.result().await {
        Ok(_) => true,
        Err(error) => !error.owed(),
    }
}

pub(in crate::application::service) fn submit_binding(
    id: &ConversationId,
    caller: &ConversationCaller,
    execution_id: &str,
    message: &SubmittedMessage,
    mode: SubmissionMode,
    agent_source: Option<&AgentSource>,
) -> Result<MutationBinding, ConversationError> {
    let fingerprint = submission_fingerprint(execution_id, message, mode)?;
    let fingerprint = match agent_source {
        None => fingerprint,
        Some(source) => {
            let origin = serde_json::to_vec(&(source.conversation(), source.execution().as_str()))
                .map_err(|_| ConversationError::InvalidInput)?;
            let mut digest = Sha256::new();
            digest.update(b"nessa.conversation.agent-submit\0");
            digest.update(fingerprint);
            digest.update(origin);
            digest.finalize().into()
        }
    };
    MutationBinding::new(
        caller.actor()?,
        MutationOperation::Submit,
        conversation_session(id),
        execution_id,
        fingerprint,
    )
    .map_err(|_| ConversationError::InvalidInput)
}

pub(in crate::application::service) fn submission_fingerprint(
    execution_id: &str,
    message: &SubmittedMessage,
    mode: SubmissionMode,
) -> Result<[u8; 32], ConversationError> {
    let mut canonical = serde_json::to_value(&(
        execution_id,
        match mode {
            SubmissionMode::Queue => "queue",
            SubmissionMode::Steer => "steer",
        },
        message.text.as_str(),
        message
            .images
            .iter()
            .map(|image| (image.digest.as_str(), image.media_type.as_str(), image.size))
            .collect::<Vec<_>>(),
        message
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
    ))
    .map_err(|_| ConversationError::InvalidInput)?;
    if !message.uploads.is_empty() {
        let uploads = serde_json::to_value(
            message
                .uploads
                .iter()
                .map(|file| {
                    (
                        file.digest.as_str(),
                        file.media_type.as_str(),
                        file.size,
                        file.name.as_str(),
                    )
                })
                .collect::<Vec<_>>(),
        )
        .map_err(|_| ConversationError::InvalidInput)?;
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(uploads);
    }
    if let Some(artifact) = &message.artifact {
        let artifact = serde_json::to_value((
            "artifact",
            artifact.artifact.as_str(),
            artifact.version,
            artifact.quote.as_deref(),
            artifact.comment.as_deref(),
        ))
        .map_err(|_| ConversationError::InvalidInput)?;
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(artifact);
    }
    if let Some(press) = &message.press {
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(serde_json::json!([
                "press",
                press.view().to_string(),
                press.version().to_string(),
                press.action()
            ]));
    }
    if !message.person_words.is_empty() {
        let words = message
            .person_words
            .iter()
            .map(|words| (words.turn.as_str(), words.text.as_str()))
            .collect::<Vec<_>>();
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(serde_json::json!(["person_words", words]));
    }
    if let Some(ask_id) = &message.expected_ask_id {
        if !is_interaction_key(ask_id) {
            return Err(ConversationError::InvalidInput);
        }
        let ask = if message.returns_ask {
            serde_json::json!(["return", ask_id])
        } else {
            serde_json::json!(["ask", ask_id])
        };
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(ask);
    } else if message.returns_ask {
        return Err(ConversationError::InvalidInput);
    }
    if let Some(ask_id) = &message.follow_up_of {
        if message.expected_ask_id.is_some() || !is_interaction_key(ask_id) {
            return Err(ConversationError::InvalidInput);
        }
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(serde_json::json!(["follow_up", ask_id]));
    }
    let canonical = serde_json::to_vec(&canonical).map_err(|_| ConversationError::InvalidInput)?;
    let mut digest = Sha256::new();
    digest.update(b"nessa.conversation.submit\0");
    digest.update(canonical);
    Ok(digest.finalize().into())
}

pub(in crate::application::service) fn stop_binding(
    id: &ConversationId,
    caller: &ConversationCaller,
    execution_id: &str,
) -> Result<MutationBinding, ConversationError> {
    let canonical = serde_json::to_vec(&(id.to_string(), execution_id))
        .map_err(|_| ConversationError::InvalidInput)?;
    let mut digest = Sha256::new();
    digest.update(b"nessa.turns.stop\0");
    digest.update(canonical);
    MutationBinding::new(
        caller.actor()?,
        MutationOperation::Stop,
        conversation_session(id),
        execution_id,
        digest.finalize().into(),
    )
    .map_err(|_| ConversationError::InvalidInput)
}

pub fn stop_lookup_binding(
    id: &ConversationId,
    caller: &ConversationCaller,
    execution_id: &str,
) -> Result<MutationBinding, ConversationError> {
    stop_binding(id, caller, execution_id)
}

pub fn submit_lookup_binding(
    id: &ConversationId,
    caller: &ConversationCaller,
    execution_id: &str,
    message: &SubmittedMessage,
    mode: SubmissionMode,
) -> Result<MutationBinding, ConversationError> {
    submit_binding(id, caller, execution_id, message, mode, None)
}

#[cfg(test)]
#[path = "../../../../tests/conversation/mutation_commands.rs"]
mod tests;
