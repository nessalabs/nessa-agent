//! Submit and exact-turn Stop consume the SDK mutation coordinator.
use super::decision_log::FollowUp;
use super::{
    conversation_session, load_conversation, ConversationCaller, ConversationDisposition,
    ConversationError, ConversationId, ConversationService, SubmissionMode, SubmissionReceipt,
    SubmitFailure, SubmittedMessage, Writer,
};
use crate::application::error_code;
use crate::domain::ConversationRefusal;
use crate::timer::clock;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_sdk::application::agent_execution::agents::{
    AgentError, AttachmentPhase, Declined, QueueRemoval,
};
use nessa_sdk::application::agent_execution::commands::{
    CreationFuture, CreationInitializationFailure, CreationStorage, CreationTaskFault,
    MutationBinding, MutationCoordinator, MutationFailure, MutationOperation, MutationOutcome,
    MutationPlan, MutationReceipt, MutationStage, MutationTarget,
};
use nessa_sdk::application::agent_execution::executions::AdmissionNotice;
use nessa_sdk::application::agent_execution::providers::ProviderSessionState;
use nessa_sdk::domain::agent_execution::executions::{
    AgentSource, ExecutionId, Initiation, Initiator, InvocationStage,
};
use nessa_session_view::view::is_interaction_key;
use nessa_telemetry::Run;
use nessa_types::app_identity::ExtensionAppId;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use tokio::sync::{OwnedMutexGuard, OwnedRwLockReadGuard};

impl ConversationService {
    pub(super) async fn recover_submission_selection(
        &self,
        held: super::SelectionHeld<'_>,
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

    pub(super) async fn classify_selection(
        &self,
        id: &ConversationId,
        expected: &(super::AgentId, super::ConversationModelId),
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

    /// Bind the shared principal command store. A second bind is ignored.
    /// The socket uses this store for creation, submit, and stop; it does not
    /// admit those commands when the store is absent.
    pub fn bind_commands(&self, storage: Arc<dyn CreationStorage>) {
        let _ = self.inner.commands.set(storage);
    }

    /// The bound command store, when composition or a test has supplied one.
    pub fn commands(&self) -> Option<Arc<dyn CreationStorage>> {
        self.inner.commands.get().cloned()
    }

    /// Queue one turn after its receipt is durable. An exact settled retry does
    /// not enqueue again. A restored attempt returns interrupted.
    ///
    /// `delivery` is the submission receipt from the call that actually
    /// enqueued. A settled retry leaves it empty; the socket then reads the
    /// saved turn without enqueueing again. A submit settled
    /// [`MutationOutcome::NoEffect`] or [`MutationOutcome::RefusedBeforeAttempt`]
    /// is returned as [`ConversationError::Revoked`]:
    /// the effect refused before anything was enqueued, and the same request
    /// answers that refusal again. A submit settled
    /// [`MutationOutcome::RefusedAfterSave`] is returned as
    /// [`ConversationError::RevokedAfterSave`]: the turn was saved and then
    /// refused before injection, and the same request answers that refusal
    /// again. A submit settled [`MutationOutcome::UnavailableAfterSave`] is
    /// returned as [`ConversationError::UnavailableAfterSave`]: the turn was
    /// saved and then could not be checked, and the same request answers
    /// that failure again.
    ///
    /// `initiation` is who the turn is saved as started by: the owner, or the
    /// share grant that admitted it. A retry of the same request is answered
    /// from its saved receipt, so the turn keeps the initiation it was first
    /// admitted with. The same turn sent again as a new request under another
    /// initiation (the grant's revision moved) is a conflict, as any other
    /// message under that turn's id is.
    ///
    /// `offers_remember` is whether this membership may use a remember choice.
    /// An owner turn is offered one only when it is true. A grant turn is not.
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

    /// [`Self::submit_command`], and `on_admission` runs once if this call
    /// freshly queues the turn, before that turn's runner starts.
    ///
    /// A settled retry does not enqueue and does not call it. The notice
    /// returns while the agent's scheduler lock is held, so a conversation
    /// read cannot observe the reply until the notice has returned.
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

    /// [`Self::submit_command_notifying`] with the principal who may open the
    /// conversation (`access`) separated from the principal the command
    /// receipt is stored under (`command`).
    ///
    /// A granted peer is not the conversation's owner. Opening it asks
    /// `owner.act` of the grantor. The durable send is the peer's: the
    /// command history is one stream per principal and request, so two peers
    /// that reuse one request id each keep their own, including across
    /// conversations.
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
        let asked = (
            storage.clone(),
            id.clone(),
            command.clone(),
            execution_id.clone(),
        );
        let service = self.clone();
        let submitted = nessa_telemetry::spawn(async move {
            let _threads = service.inner.thread_admission.clone().lock_owned().await;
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
        match submitted {
            Err(MutationFailure::Target(error)) if error.sounds_early() => {
                let (storage, id, command, execution) = asked;
                let taken = self
                    .took_effect_before(storage, &command, is_gone(&error))
                    .await
                    || self.keeps_turn(&id, &execution).await;
                Err(MutationFailure::Target(if taken {
                    error.after_it_began()
                } else {
                    error
                }))
            }
            done => done,
        }
    }

    async fn took_effect_before(
        &self,
        storage: Arc<dyn CreationStorage>,
        command: &ConversationCaller,
        chat_is_gone: bool,
    ) -> bool {
        let request = command.action_id.clone();
        let opened = storage
            .open_creation(command.principal_id.as_str().into(), request.clone(), false)
            .await;
        let receipt = match opened {
            Ok(Some(lease)) => lease.load_mutation(&request).await,
            Ok(None) => return false,
            Err(_) => return true,
        };
        match receipt {
            Ok(Some(receipt)) => {
                matches!(
                    receipt.outcome(),
                    Some(
                        MutationOutcome::Dispatched
                            | MutationOutcome::Withdrawn
                            | MutationOutcome::Cancelled
                            | MutationOutcome::RefusedAfterSave
                            | MutationOutcome::UnavailableAfterSave
                    )
                ) || (chat_is_gone && receipt.stage() == MutationStage::Attempted)
            }
            Ok(None) => false,
            Err(_) => true,
        }
    }

    async fn keeps_turn(&self, id: &ConversationId, execution: &str) -> bool {
        let Ok(execution) = ExecutionId::new(execution) else {
            return false;
        };
        match self.has_submission(id, &execution).await {
            Ok(kept) => kept,
            Err(error) => error_code(&error) != ConversationErrorCode::ConversationStateUnreadable,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn submit_command_origin(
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

    /// Transfers the existing scheduled admission owners into the supervised effect.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn submit_command_permitted(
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
        // Shape is refused before any stage. A deleted target is named before a
        // conflicting receipt, so the surface lets the conversation go.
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

    /// Describe a turn that a settled submit already admitted. This does not enqueue.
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

    /// Stop the named turn: withdraw queued work or decline its owed
    /// continuation, or cancel its active execution without closing the
    /// attachment. A final turn with no owed continuation records `AlreadyFinal`.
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

    /// [`Self::stop_command`] with the principal who may open the conversation
    /// (`access`) separated from the principal the stop receipt is stored
    /// under (`command`). A granted peer's stop is that peer's request. Two
    /// peers that reuse one request id do not share a command stream.
    pub async fn stop_command_as(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        access: ConversationCaller,
        command: ConversationCaller,
        execution_id: String,
    ) -> Result<MutationReceipt, MutationFailure<ConversationError>> {
        let asked = (storage.clone(), command.clone());
        match self
            .stop_turn(storage, id, access, command, execution_id)
            .await
        {
            Err(MutationFailure::Target(error)) if error.sounds_early() => {
                Err(MutationFailure::Target(
                    if self
                        .took_effect_before(asked.0, &asked.1, is_gone(&error))
                        .await
                    {
                        error.after_it_began()
                    } else {
                        error
                    },
                ))
            }
            done => done,
        }
    }

    async fn stop_turn(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        access: ConversationCaller,
        command: ConversationCaller,
        execution_id: String,
    ) -> Result<MutationReceipt, MutationFailure<ConversationError>> {
        if self.inner.ownership.get().is_some() {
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

    /// Read a submit or stop receipt. This does not enqueue, withdraw, or cancel.
    pub async fn lookup_command(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        binding: MutationBinding,
    ) -> Result<Option<MutationReceipt>, MutationFailure<ConversationError>> {
        let binding = if binding.operation() == MutationOperation::Stop
            && self.inner.ownership.get().is_some()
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

    /// Rebuild the submit binding a read-only lookup presents.
    pub fn submit_lookup(
        id: &ConversationId,
        caller: &ConversationCaller,
        execution_id: &str,
        message: &SubmittedMessage,
        mode: SubmissionMode,
    ) -> Result<MutationBinding, ConversationError> {
        submit_lookup_binding(id, caller, execution_id, message, mode)
    }

    /// Rebuild the stop binding a read-only lookup presents.
    pub fn stop_lookup(
        id: &ConversationId,
        caller: &ConversationCaller,
        execution_id: &str,
    ) -> Result<MutationBinding, ConversationError> {
        stop_lookup_binding(id, caller, execution_id)
    }
}

/// Progress of one submit, plus the delivery receipt when this call enqueued it.
pub struct SubmittedCommand {
    /// Durable command progress.
    pub progress: MutationReceipt,
    /// Present only for the call that performed the original enqueue.
    pub delivery: Option<SubmissionReceipt>,
}

pub(super) struct SubmissionPermit {
    pub(super) profile: std::sync::OnceLock<crate::application::TeamTurnStart>,
    pub(super) _outer: Option<(OwnedMutexGuard<()>, OwnedRwLockReadGuard<()>)>,
    pub(super) _selection: OwnedMutexGuard<()>,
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
                let Some(settler) =
                    super::settle::settlement_of(Some(&origin), Some(&ask), spoken, returns_ask)
                else {
                    return Ok(MutationPlan::AskChanged);
                };
                let answer = self
                    .service
                    .settle_waiting_ask(
                        &self.id,
                        super::settle::SettleAttempt {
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
                return Ok(MutationPlan::Effect);
            };
            let permit = self
                .selection
                .as_ref()
                .ok_or(ConversationError::Unavailable)?;
            let held = super::SelectionHeld::of_permit(permit);
            let execution = ExecutionId::new(&self.execution_id)
                .map_err(|_| ConversationError::InvalidInput)?;
            self.service
                .recover_submission_selection(held, &self.id, &self.caller)
                .await?;
            if self.service.has_submission(&self.id, &execution).await? {
                return Ok(MutationPlan::Effect);
            }
            if self.service.team_profiles().is_some() {
                let record = load_conversation(self.service.inner.metadata.as_ref(), &self.id)
                    .await?
                    .ok_or(ConversationError::NotFound)?;
                if let Some(start) = self.service.turn_profile(&record).await? {
                    if start.profile.agent != expected.0 {
                        return Ok(MutationPlan::AgentChanged);
                    }
                    if start.profile.model != expected.1 {
                        return Ok(MutationPlan::ModelChanged);
                    }
                    self.service
                        .align_profile_held(held, &record, &self.caller, &execution, &start)
                        .await?;
                    permit
                        .profile
                        .set(start)
                        .map_err(|_| ConversationError::RequestConflict)?;
                }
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
            // `submit_command` holds admission through this effect.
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
                // The revision hold refused after this command was recorded
                // Attempted, or the second hold could not be read. Settle it,
                // so the same request is answered again instead of
                // `submission_unresolved`. Before the save, nothing was
                // enqueued. After the save, the SDK already cached
                // `RefusedAfterSave` or `AfterSaveUnavailable`; the receipt
                // keeps that answer.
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

pub(super) struct StopTarget {
    pub(super) service: ConversationService,
    pub(super) id: ConversationId,
    pub(super) caller: ConversationCaller,
    pub(super) execution_id: String,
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
            // A turn leaving the queue is neither queued nor running for a
            // moment: asked again until it is one or ends, as in `effect`.
            let deadline = clock::now() + MOVING_TURN_WAIT;
            loop {
                if live
                    .agent
                    .owed_turns()
                    .await
                    .iter()
                    .any(|owed| owed.execution_id() == &turn)
                {
                    return Ok(MutationPlan::Effect);
                }
                if live
                    .agent
                    .queued_ids()
                    .await
                    .iter()
                    .any(|queued| queued == &turn)
                {
                    return Ok(MutationPlan::Effect);
                }
                if live.agent.active_execution_id().as_ref() == Some(&turn) {
                    if live.agent.supports_turn_cancel() {
                        return Ok(MutationPlan::Effect);
                    }
                    // Only a provider that cannot cancel one turn is refused
                    // here. One whose attachment is ending (a close, or a
                    // failure stopping it) with its turn still listed is
                    // answered by how the turn ends, below
                    // (`a_stop_that_meets_a_close_is_answered_by_the_turns_end`).
                    if matches!(
                        live.agent.attachment_status().phase(),
                        AttachmentPhase::Attached
                    ) {
                        return Err(ConversationError::Agent(AgentError::Unsupported(
                            "turn cancel".into(),
                        )));
                    }
                }
                match turn_is_final(&live, &turn).await {
                    Some(true) => return Ok(MutationPlan::AlreadyFinal),
                    Some(false) if clock::now() < deadline => {
                        clock::sleep(std::time::Duration::from_millis(10)).await;
                    }
                    Some(false) => {
                        return Err(ConversationError::Agent(AgentError::SubmissionUnresolved))
                    }
                    None => return Err(ConversationError::NotFound),
                }
            }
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
        // Access stays the grantor (`caller`). The cancellation is the peer
        // who stopped: that identity is the command binding, not the owner
        // used to open the conversation.
        let actor = binding.actor().clone();
        Box::pin(async move {
            let live = service
                .resolve(&id, &caller)
                .await
                .map_err(CreationInitializationFailure::Target)?;
            let _shared = service
                .shared_effect(&id, &caller)
                .await
                .map_err(CreationInitializationFailure::Target)?;
            // Checked queued or running, and still one or the other unless it
            // ended: a turn leaving the queue is neither for a moment, between
            // its selection and its start. It is asked again until it is one
            // or ends, rather than answered as not found
            // (`a_stop_that_meets_a_turn_leaving_the_queue_stops_it`).
            let deadline = clock::now() + MOVING_TURN_WAIT;
            // A cancel that met the agent's lifecycle ending (a close, or a
            // failure stopping it) while its turn was still listed as running.
            let mut ending: Option<AgentError> = None;
            // A cancel the provider refused with its session still usable
            // while the turn is listed running: the turn has not reached the
            // provider yet, or has just left it. Asked again until it reaches
            // the turn or the turn ends; at the deadline this refusal answers.
            let mut refused: Option<AgentError> = None;
            loop {
                if let Some(owed) = live
                    .agent
                    .owed_turns()
                    .await
                    .into_iter()
                    .find(|owed| owed.execution_id() == &turn)
                {
                    let declined = live
                        .agent
                        .decline_turn(&owed, actor.clone())
                        .await
                        .map_err(|error| {
                            CreationInitializationFailure::Target(ConversationError::Agent(error))
                        })?;
                    service.turns_ended(&id);
                    return Ok(match declined {
                        Declined::LeftUndone => MutationOutcome::Withdrawn,
                        Declined::AlreadyFinished => MutationOutcome::AlreadyFinal,
                    });
                }
                if live
                    .agent
                    .queued_ids()
                    .await
                    .iter()
                    .any(|queued| queued == &turn)
                {
                    match live
                        .agent
                        .remove_queued(turn.clone(), actor.clone())
                        .await
                        .map_err(|error| {
                            CreationInitializationFailure::Target(ConversationError::Agent(error))
                        })? {
                        QueueRemoval::Removed => {
                            service.turns_ended(&id);
                            return Ok(MutationOutcome::Withdrawn);
                        }
                        QueueRemoval::NotPending => {}
                    }
                }
                if ending.is_none() && live.agent.active_execution_id().as_ref() == Some(&turn) {
                    match live.agent.cancel_turn(turn.clone()).await {
                        Ok(()) => return Ok(MutationOutcome::Cancelled),
                        // The turn ended as the cancel reached it, its agent
                        // stopping with it after a failure, say: the stop is
                        // answered by how the turn ends, below.
                        Err(_) if live.agent.active_execution_id().as_ref() != Some(&turn) => {}
                        // The agent no longer takes control because it is
                        // ending, and its turn ends with it: answered by how
                        // the turn ends, below, not by the cancel's refusal
                        // (`a_stop_whose_cancel_meets_the_agent_ending_is_answered_by_the_turns_end`).
                        Err(failure)
                            if !matches!(failure.session_state(), ProviderSessionState::Usable) =>
                        {
                            ending = Some(failure.into_parts().0);
                        }
                        // (`a_stop_whose_cancel_meets_the_turn_not_yet_in_the_provider_stops_it`)
                        Err(failure) => refused = Some(failure.into_parts().0),
                    }
                }
                match turn_is_final(&live, &turn).await {
                    Some(true) => return Ok(MutationOutcome::AlreadyFinal),
                    Some(false) if clock::now() < deadline => {
                        clock::sleep(std::time::Duration::from_millis(10)).await;
                    }
                    Some(false) => {
                        return Err(CreationInitializationFailure::Target(
                            ConversationError::Agent(
                                ending
                                    .or(refused)
                                    .unwrap_or(AgentError::SubmissionUnresolved),
                            ),
                        ))
                    }
                    None => {
                        return Err(CreationInitializationFailure::Target(
                            ConversationError::NotFound,
                        ))
                    }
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
        // A policy that cannot decide refuses, rather than letting a
        // deleted conversation through as one it could not tell about.
        Err(ConversationRefusal::Unavailable) => Err(ConversationError::Metadata),
        Ok(()) | Err(ConversationRefusal::NotFound) => Ok(()),
    }
}

pub(super) async fn ensure_live(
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

/// How long a stop waits for a turn between leaving the queue and starting
/// to be one or the other.
const MOVING_TURN_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

async fn turn_is_final(live: &super::LiveConversation, turn: &ExecutionId) -> Option<bool> {
    let snapshot = live.agent.session_manager().snapshot().await?;
    let record = snapshot
        .invocations
        .iter()
        .find(|record| &record.request.execution_id == turn)?;
    let stage = record.scheduling.last().map(|event| event.stage);
    Some(
        record.result.is_some()
            || matches!(
                stage,
                Some(InvocationStage::Settled | InvocationStage::Cancelled)
            ),
    )
}

pub(super) fn submit_binding(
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

/// Canonical submit bytes have one owner for command admission and retained
/// scheduled-command evidence. No content is retained by the returned digest.
pub(super) fn submission_fingerprint(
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

pub(super) fn stop_binding(
    id: &ConversationId,
    caller: &ConversationCaller,
    execution_id: &str,
) -> Result<MutationBinding, ConversationError> {
    let canonical = serde_json::to_vec(&(id.to_string(), execution_id))
        .map_err(|_| ConversationError::InvalidInput)?;
    let mut digest = Sha256::new();
    digest.update(b"nessa.conversation.stop\0");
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

/// Rebuild the stop binding a read-only lookup presents. The host owns this
/// encoding; lookup does not admit a stop.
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
#[path = "../../../tests/conversation/mutation_commands.rs"]
mod tests;

fn is_gone(error: &ConversationError) -> bool {
    matches!(
        error_code(error),
        ConversationErrorCode::ConversationDeleted | ConversationErrorCode::ConversationNotFound
    )
}
