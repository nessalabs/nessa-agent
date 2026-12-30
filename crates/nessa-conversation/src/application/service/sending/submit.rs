use super::super::moving::channels::AgentBrief;
use super::super::records::SelectionHeld;
use super::super::sharing::team_models::Running;
use super::super::{
    offers_notes, provider_approval_mode, settler_principal_for, supervised, Carried,
    ConversationCaller, ConversationService, Halt, LiveConversation, Reach, Reopen, SpanHandOff,
    SubmissionMode, SubmitFailure, Unadmitted, Writer,
};
use super::mutation::SubmissionPermit;
use super::project_notices::PersonMessage;
use super::turn_origins::{owner_wrote, TurnOrigin};
use super::views::check_press;
use crate::application::mcp_apps::McpAppError;
use crate::application::metadata_target::load_conversation;
use crate::application::{
    AnswerAttempt, ConversationError, ConversationFileLinkAuditRecord, ConversationFileLinkCause,
    ConversationFileLinkState, ConversationTurnOriginAuditRecord, RevisionHold, ShareGrants,
    SubmittedMessage,
};
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, ExecutionOutcome, Initiation, Initiator, MessageKind,
};
use nessa_agent_domain::agent_execution::permissions::TurnStanding;
use nessa_agent_domain::agent_execution::prompts::{
    ArtifactAsk, ImageReference, LinkedFile, PersonWords, PromptText, UploadedFileReference,
    UserMessage,
};
use nessa_agent_domain::common::value_objects::{ImageMediaType, Sha256Digest};
use nessa_agent_engine::handles::{
    HostTurn, InputRefusal, NewTurn, QueueError, SendError, StartFault, Steered, Turn,
};
use nessa_agent_ports::agent_execution::commands::MutationPlan;
use nessa_agent_ports::agent_execution::executions::{
    AdmissionNotice, AfterSaveCheck, AfterSaveRefusal, ExecutionUpdate,
};

use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_conversation_core::ConversationId;
use nessa_projection::{clipped, MAX_TEXT};
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::nudge;
use nessa_session_view::view::{
    ConversationDisposition, ConversationReorderOutcome, SubmissionReceipt,
};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::OwnedMutexGuard;

async fn mode_holds(live: &LiveConversation) -> bool {
    let _ = live.join_attachment_owner().await;
    if live.agent.state().start_fault().is_some() {
        return false;
    }
    let committed = live
        .projection
        .lock()
        .await
        .view()
        .selection
        .as_ref()
        .map(|selection| selection.approval_mode);
    committed.is_some_and(|mode| {
        live.agent.settings().approval_mode() == Some(provider_approval_mode(mode))
    })
}

fn completed_reply(snapshot: &SessionSnapshot, execution: &str) -> Option<String> {
    let start = nessa_projection::reply_from(snapshot, execution)?;
    let record = snapshot
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == execution)?;
    if !matches!(record.result, Some(Ok(ExecutionOutcome::Completed))) {
        return None;
    }
    let mut reply = String::new();
    let mut after_tool = false;
    for event in record.events.iter().skip(start) {
        match event.update() {
            ExecutionUpdate::Message(chunk) if chunk.kind() == MessageKind::Text => {
                if after_tool {
                    reply.clear();
                    after_tool = false;
                }
                let room = MAX_TEXT.saturating_sub(reply.len());
                reply.push_str(&clipped(chunk.as_str(), room));
            }
            ExecutionUpdate::Tool(_) => after_tool = true,
            _ => {}
        }
    }
    (!reply.is_empty()).then_some(reply)
}

struct ReleaseAnswer(std::sync::Mutex<Option<OwnedMutexGuard<()>>>);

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

struct ConfirmSavedGrant {
    hold: std::sync::Mutex<Option<RevisionHold>>,
    grants: Arc<dyn ShareGrants>,
    id: ConversationId,
    receiver: String,
    revision: u64,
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

impl ConversationService {
    pub fn check_message(&self, execution: &str, text: &str) -> Result<(), ConversationError> {
        Self::canonical_user_message(
            self.inner.limits.max_input_bytes,
            execution,
            SubmittedMessage {
                text: text.to_owned(),
                ..SubmittedMessage::default()
            },
        )
        .map(|_| ())
    }

    pub(in crate::application::service) fn canonical_user_message(
        max_input_bytes: usize,
        execution_id: &str,
        message: SubmittedMessage,
    ) -> Result<(ExecutionId, UserMessage), ConversationError> {
        let mut message = message;
        if message.returns_ask {
            if message.text.trim().is_empty() {
                return Err(ConversationError::InvalidInput);
            }
            message.text = nessa_session_view::view::return_prompt(&message.text);
        }
        if message.text.len() > max_input_bytes {
            return Err(ConversationError::InvalidInput);
        }
        let execution =
            ExecutionId::new(execution_id).map_err(|_| ConversationError::InvalidInput)?;
        let prompt = (!message.text.trim().is_empty())
            .then(|| PromptText::new(message.text))
            .transpose()
            .map_err(|_| ConversationError::InvalidInput)?;
        let images = message
            .images
            .into_iter()
            .map(|image| {
                ImageReference::new(
                    Sha256Digest::parse(&image.digest)
                        .map_err(|_| ConversationError::InvalidInput)?,
                    ImageMediaType::parse(&image.media_type)
                        .map_err(|_| ConversationError::InvalidInput)?,
                    image.size,
                )
                .map_err(|_| ConversationError::InvalidInput)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let files = message
            .files
            .into_iter()
            .map(|file| LinkedFile::new(file.path).map_err(|_| ConversationError::InvalidInput))
            .collect::<Result<Vec<_>, _>>()?;
        if message.press.is_some()
            && !(images.is_empty()
                && files.is_empty()
                && message.uploads.is_empty()
                && message.artifact.is_none()
                && message.expected_ask_id.is_none()
                && !message.returns_ask)
        {
            return Err(ConversationError::InvalidInput);
        }
        let message = UserMessage::new(
            prompt,
            images,
            files,
            message
                .uploads
                .into_iter()
                .map(|file| {
                    UploadedFileReference::new(
                        Sha256Digest::parse(&file.digest)
                            .map_err(|_| ConversationError::InvalidInput)?,
                        nessa_agent_domain::common::value_objects::MediaType::parse(
                            &file.media_type,
                        )
                        .map_err(|_| ConversationError::InvalidInput)?,
                        file.size,
                        file.name,
                    )
                    .map_err(|_| ConversationError::InvalidInput)
                })
                .collect::<Result<Vec<_>, _>>()?,
        )
        .map_err(|_| ConversationError::InvalidInput)?
        .asking(
            message
                .artifact
                .map(|ask| {
                    ArtifactAsk::new(
                        &ask.artifact,
                        ask.version,
                        ask.quote.as_deref(),
                        ask.comment.as_deref(),
                    )
                    .map_err(|_| ConversationError::InvalidInput)
                })
                .transpose()?,
        )
        .pressing(message.press)
        .passing_on(
            message
                .person_words
                .into_iter()
                .map(|words| {
                    PersonWords::new(
                        ExecutionId::new(words.turn)
                            .map_err(|_| ConversationError::InvalidInput)?,
                        PromptText::new(words.text).map_err(|_| ConversationError::InvalidInput)?,
                    )
                    .map_err(|_| ConversationError::InvalidInput)
                })
                .collect::<Result<Vec<_>, _>>()?,
        )
        .map_err(|_| ConversationError::InvalidInput)?;
        Ok((execution, message))
    }

    pub async fn reorder(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        executions: Vec<String>,
    ) -> Result<ConversationReorderOutcome, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            if executions.len() > 64 {
                return Err(ConversationError::InvalidInput);
            }
            let order = executions
                .into_iter()
                .map(|value| ExecutionId::new(value).map_err(|_| ConversationError::InvalidInput))
                .collect::<Result<Vec<_>, _>>()?;
            let actor = caller.actor()?;
            let live = service.resolve(&id, &caller).await?;
            let queue = live.agent.acting_as(actor.into()).queue();
            match queue.reorder(order.iter().map(ExecutionId::as_str)).await {
                Ok(true) => Ok(ConversationReorderOutcome::Applied),
                Ok(false) => Ok(ConversationReorderOutcome::Unchanged),
                Err(QueueError::Changed) => Ok(ConversationReorderOutcome::QueueChanged),
                Err(QueueError::SteeredFirst) => Ok(ConversationReorderOutcome::PriorityConflict),
                Err(error) => Err(error.into()),
            }
        })
        .await
    }

    pub async fn submit(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
    ) -> Result<SubmissionReceipt, ConversationError> {
        self.submit_as(
            id,
            caller,
            execution_id,
            message,
            mode,
            Writer::Person(Initiation::owner(), true),
        )
        .await
        .map_err(SubmitFailure::into_error)
    }

    pub(in crate::application) async fn submit_as(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
    ) -> Result<SubmissionReceipt, SubmitFailure> {
        self.submit_admitted_as(id, caller, execution_id, message, mode, writer, false)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::application) async fn submit_admitted_as(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
        held: bool,
    ) -> Result<SubmissionReceipt, SubmitFailure> {
        self.submit_admitted_as_permitted(
            id,
            caller,
            execution_id,
            message,
            mode,
            writer,
            held,
            None,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::application::service) async fn submit_admitted_as_permitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
        held: bool,
        selection: Option<Arc<SubmissionPermit>>,
        on_admission: Option<Arc<dyn AdmissionNotice>>,
    ) -> Result<SubmissionReceipt, SubmitFailure> {
        let deadline = nessa_timer::clock::now() + self.inner.deletion_budgets.stop;
        let carried = Carried::default();
        let hand_off = SpanHandOff::default();
        let (asked, outcome) = loop {
            if selection.is_none() && !writer.is_app() {
                if let Ok(execution) = ExecutionId::new(execution_id.as_str()) {
                    self.align_to_profile(&id, &caller, &execution, held).await;
                }
            }
            let (asked, submission) = self.submission_future_permitted(
                id.clone(),
                caller.clone(),
                execution_id.clone(),
                message.clone(),
                mode,
                writer.clone(),
                held,
                carried.clone(),
                selection.clone(),
                on_admission.clone(),
                hand_off.clone(),
            );
            let outcome = nessa_telemetry::spawn(submission).await;
            if !matches!(outcome, Ok(Err(Halt::Again(_)))) || nessa_timer::clock::now() >= deadline
            {
                break (asked, outcome);
            }
            nessa_timer::clock::sleep(std::time::Duration::from_millis(10)).await;
        };
        let asked = asked.load(Ordering::SeqCst);
        hand_off.finish(
            &self.telemetry(),
            &id.to_string(),
            &execution_id,
            self.inner.clock.as_ref(),
        );
        let failure = match outcome {
            Ok(Ok(receipt)) => return Ok(receipt),
            Ok(Err(Halt::Retired)) => SubmitFailure::Retired,
            Ok(Err(Halt::Failed(error) | Halt::Again(error))) if asked => {
                SubmitFailure::Asked(error)
            }
            Ok(Err(Halt::Failed(error) | Halt::Again(error))) => SubmitFailure::NotAsked(error),
            Err(_) => SubmitFailure::TaskFailed { asked },
        };
        Err(failure)
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg(test)]
    pub(in crate::application::service) fn submission_future(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
        held: bool,
        carried: Carried,
    ) -> (
        Arc<AtomicBool>,
        impl Future<Output = Result<SubmissionReceipt, Halt>> + Send + 'static,
    ) {
        self.submission_future_permitted(
            id,
            caller,
            execution_id,
            message,
            mode,
            writer,
            held,
            carried,
            None,
            None,
            SpanHandOff::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn submission_future_permitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
        held: bool,
        carried: Carried,
        selection: Option<Arc<SubmissionPermit>>,
        on_admission: Option<Arc<dyn AdmissionNotice>>,
        hand_off: SpanHandOff,
    ) -> (
        Arc<AtomicBool>,
        impl Future<Output = Result<SubmissionReceipt, Halt>> + Send + 'static,
    ) {
        let service = self.clone();
        let asked = Arc::new(AtomicBool::new(false));
        let asking = asked.clone();
        let refused_for = writer.clone();
        let asked_when_refused = asked.clone();
        let submission = async move {
            let _admission = if held {
                None
            } else {
                Some(service.admit().await?)
            };
            let _mode = if selection.is_some() {
                None
            } else {
                Some(service.inner.records.mode_changes().lock(&id).await)
            };
            let _selection = selection;
            let held_selection = match (&_selection, &_mode) {
                (Some(permit), _) => SelectionHeld::of_permit(permit),
                (_, Some(guard)) => SelectionHeld::of_guard(guard),
                _ => unreachable!(),
            };
            if writer.opens_nothing() {
                service.refuse_pending_model_change(&id, &caller).await?;
            } else {
                service
                    .recover_submission_selection(held_selection, &id, &caller)
                    .await?;
            }
            if nudge::settled_execution(&execution_id).is_some()
                && !matches!(writer, Writer::Nudge(_))
            {
                Err(ConversationError::InvalidInput)?;
            }
            if message.press.is_some() && matches!(mode, SubmissionMode::Steer) {
                Err(ConversationError::InvalidInput)?;
            }
            let actor = caller.actor()?;
            let expected_ask_id = message.expected_ask_id.clone();
            let returns_ask = message.returns_ask;
            let follows_up = message.follow_up_of.is_some();
            let presses = message.press.is_some();
            let voice_grant_id = message.voice_grant_id.clone();
            let settle_text = message.text.clone();
            let expected_selection = message.expected_selection.clone();
            let sent_from = message.sent_from.clone();
            let (execution, message) = Self::canonical_user_message(
                service.inner.limits.max_input_bytes,
                &execution_id,
                message,
            )?;
            service.prepare_restored_history(&id).await?;
            if let Some(ask) = message.artifact() {
                if writer.is_owner()
                    && caller.person.is_none()
                    && !service.has_submission(&id, &execution).await?
                {
                    service
                        .link_asked_artifact(&id, &caller, ask.artifact())
                        .await?;
                }
                if let Some(thread) = ask.comment() {
                    if !service.thread_held(&id, &ask.artifact(), &thread).await?
                        && !service.has_submission(&id, &execution).await?
                    {
                        return Err(ConversationError::CommentTargetGone.into());
                    }
                }
            }
            let team_turn = match service.inner.metadata.load(&id).await? {
                Some(record) if service.profile_governs(&record) => {
                    match service.turn_profile(&record).await {
                        Ok(Some(turn)) if !service.has_submission(&id, &execution).await? => {
                            let running = Running::of(&turn.profile, record.organization());
                            let asked_by = caller.acting_for(writer.initiation().initiator())?;
                            service
                                .admit_team_model(&turn, running, &id, &asked_by)
                                .await?;
                            Some(turn)
                        }
                        Ok(turn) => turn,
                        Err(refused) => {
                            if !service.has_submission(&id, &execution).await? {
                                return Err(refused.into());
                            }
                            None
                        }
                    }
                }
                _ => None,
            };
            let _sending = service
                .inner
                .setup
                .as_ref()
                .map(|steps| steps.sending(&id, &execution_id));
            let (mut owner, mut live) = service
                .resolve_opening(&id, &caller, !writer.opens_nothing())
                .await?;
            owner.touch(service.inner.clock.unix_milliseconds());
            let mut reopened = false;
            let (original, saved_initiation, saved_facts, saved_surface, known, non_default_mode) = {
                let refused = matches!(
                    live.agent.state().start_fault(),
                    Some(StartFault::ContextNotRestored { .. })
                );
                let reopen = if reopened
                    || refused
                    || writer.opens_nothing()
                    || owner.stopping.load(Ordering::SeqCst)
                {
                    None
                } else if live.ended_by_itself()
                    || (super::resumption::stuck(&live).await && service.settles(&live).await)
                {
                    Some(Reopen::Ended)
                } else if service.reach_moved(&id, &owner, &live, &execution).await {
                    Some(Reopen::ReachMoved)
                } else {
                    None
                };
                if let Some(reason) = reopen {
                    drop(live);
                    service.reopen_ended(&id, owner, reason).await;
                    (owner, live) = service.resolve_opening(&id, &caller, true).await?;
                    reopened = true;
                }
                service.finish_agent_switch_before_submission(&id).await?;
                let original = live
                    .agent
                    .session()
                    .read_snapshot(|snapshot| {
                        snapshot
                            .invocations
                            .iter()
                            .find(|record| record.request.execution_id == execution)
                            .map(|record| {
                                (
                                    record.request.user_message.clone(),
                                    (
                                        (record.initiation.clone(), record.host_facts.clone()),
                                        record
                                            .resumed_from
                                            .is_none()
                                            .then(|| record.actor.surface_id().to_owned()),
                                    ),
                                )
                            })
                    })
                    .await
                    .flatten();
                if original.is_none() && message.press().is_some() {
                    live.agent
                        .session()
                        .read_snapshot(|snapshot| check_press(snapshot, &message))
                        .await
                        .unwrap_or(Err(ConversationError::Unavailable))?;
                }
                if original.is_none() {
                    if let Some(expected) = &expected_selection {
                        if !matches!(
                            service.classify_selection(&id, expected).await?,
                            MutationPlan::Effect
                        ) {
                            return Err(ConversationError::SelectionChanged.into());
                        }
                    }
                }
                if refused && original.is_none() {
                    let lost = StartFault::ContextNotRestored { said: None };
                    return Err(ConversationError::Start(lost).into());
                }
                let (original, saved) = original.unzip();
                let (saved, saved_surface) = saved.unzip();
                let (saved_initiation, saved_facts) = saved.unzip();
                let saved_surface = saved_surface.flatten();
                let known = original.is_some();
                if known {
                    hand_off.taken_over();
                } else if !owner.stopping.load(Ordering::SeqCst) {
                    let model = live
                        .agent
                        .about()
                        .model_limits()
                        .model()
                        .model_id()
                        .to_owned();
                    let brief = AgentBrief {
                        team: team_turn.is_some(),
                        initiator: Some(actor.clone()),
                        conversation: Some(id.clone()),
                        ..Default::default()
                    };
                    service
                        .inner
                        .agents
                        .admit_model(live.opened_agent, &model, &brief)
                        .await?;
                }
                if !known && owner.closing.load(Ordering::SeqCst) {
                    service.inner.metadata.open_thread(&id).await?;
                    service.refresh_closing(&id, &owner).await?;
                }
                if owner.stopping.load(Ordering::SeqCst) && !known {
                    return Err(ConversationError::Closed.into());
                }
                let non_default_mode = live
                    .projection
                    .lock()
                    .await
                    .view()
                    .selection
                    .as_ref()
                    .is_some_and(|selection| {
                        selection.approval_mode != ConversationApprovalMode::Ask
                    });
                if (non_default_mode
                    || service
                        .inner
                        .metadata
                        .requires_mode_verification(&id)
                        .await?)
                    && !mode_holds(&live).await
                {
                    if !reopened
                        && !writer.opens_nothing()
                        && !owner.stopping.load(Ordering::SeqCst)
                    {
                        return Err(Halt::Again(ConversationError::ApprovalModeNotApplied));
                    }
                    return Err(ConversationError::ApprovalModeNotApplied.into());
                }
                (
                    original,
                    saved_initiation,
                    saved_facts,
                    saved_surface,
                    known,
                    non_default_mode,
                )
            };
            let mut principal = if known {
                None
            } else {
                service.admit_principal(&caller, Some(&id)).await?
            };
            if let Some(admitted) = principal.as_mut() {
                admitted.working(&id);
            }
            let required_mode = if non_default_mode
                || service
                    .inner
                    .metadata
                    .requires_mode_verification(&id)
                    .await?
            {
                live.projection
                    .lock()
                    .await
                    .view()
                    .selection
                    .as_ref()
                    .map(|selection| provider_approval_mode(selection.approval_mode))
            } else {
                None
            };
            let first_sent_for = saved_initiation.clone();
            let retried = saved_initiation
                .filter(|saved| saved.initiator() == writer.initiation().initiator());
            let fresh = retried.is_none();
            let initiation = match (retried, writer.initiation().initiator()) {
                (Some(saved), _) => saved,
                (None, Initiator::Owner) => Initiation::owner(),
                (None, Initiator::Grant(grant)) => {
                    service
                        .admit_drive_turn(&live, &id, grant, non_default_mode)
                        .await?;
                    Initiation::checked_grant(grant.clone())
                }
                (None, Initiator::Shared(person)) => {
                    service
                        .admit_shared_turn(
                            &live,
                            &id,
                            person,
                            non_default_mode,
                            crate::application::RequestShape {
                                attachments: !message.images().is_empty(),
                                files: !message.files().is_empty() || !message.uploads().is_empty(),
                                receipt_operation: None,
                                grantee: None,
                                ..Default::default()
                            },
                        )
                        .await?;
                    Initiation::shared(person.clone())
                }
                (None, Initiator::Agent(source)) => Initiation::agent(source.clone()),
            };
            if !message.images().is_empty() && !known {
                let operation_capabilities = *live.agent.about().operations();
                let attachments = service
                    .inner
                    .attachments
                    .as_ref()
                    .filter(|_| {
                        service.takes_images(&live.agent, live.opened_agent, operation_capabilities)
                            != Some(false)
                    })
                    .ok_or(ConversationError::ImagesUnsupported)?;
                let limits = live.agent.about().model_limits().image_input().cloned();
                for image in message.images() {
                    if !attachments
                        .holds(&caller.organization_id, &id, image)
                        .await?
                    {
                        return Err(ConversationError::AttachmentNotFound.into());
                    }
                    if let Some(limits) = &limits {
                        limits
                            .check(image.media_type(), image.size())
                            .map_err(|violation| {
                                ConversationError::Refused(InputRefusal::Image(violation.into()))
                            })?;
                    }
                }
            }
            if !message.uploads().is_empty() && !known {
                let attachments = service
                    .inner
                    .attachments
                    .as_ref()
                    .ok_or(ConversationError::AttachmentNotFound)?;
                let timer = service
                    .inner
                    .input_files
                    .as_ref()
                    .ok_or(ConversationError::AttachmentNotFound)?
                    .timer
                    .as_ref();
                for file in message.uploads() {
                    if !crate::timer::within(
                        timer,
                        timer.now() + std::time::Duration::from_secs(10),
                        attachments.holds_file(&caller.organization_id, &id, file),
                    )
                    .await
                    .map_err(|_| ConversationError::AttachmentNotFound)??
                    {
                        return Err(ConversationError::AttachmentNotFound.into());
                    }
                }
                for (index, file) in message.uploads().iter().enumerate() {
                    crate::application::input_files::record_input(
                        timer,
                        service.inner.file_link_audit.as_ref(),
                        crate::application::InputFileAudit {
                            conversation: id.clone(),
                            organization: caller.organization_id.clone(),
                            execution: execution_id.clone(),
                            lease: None,
                            attempt: format!("submission-{}-{index}", execution_id),
                            file: file.clone(),
                            stage: crate::application::InputFileStage::Submitted,
                            destination: None,
                            delivered: false,
                            failure: None,
                            initiator: Some((
                                caller.principal_id.clone(),
                                caller.surface_id.clone(),
                            )),
                            observed_at_ms: service.inner.clock.unix_milliseconds(),
                        },
                    )
                    .await?;
                }
            }
            if !message.files().is_empty() && !known {
                service
                    .inner
                    .file_link_audit
                    .record(ConversationFileLinkAuditRecord {
                        conversation_id: id.clone(),
                        organization_id: caller.organization_id.clone(),
                        execution_id: execution_id.clone(),
                        paths: message
                            .files()
                            .iter()
                            .map(|file| file.path().to_owned())
                            .collect(),
                        before: ConversationFileLinkState::NotNamed,
                        after: ConversationFileLinkState::Named,
                        cause: ConversationFileLinkCause::CallerSubmitted,
                        initiator_principal_id: caller.principal_id.clone(),
                        initiator_surface_id: caller.surface_id.clone(),
                        observed_at_ms: service.inner.clock.unix_milliseconds(),
                    })
                    .await
                    .map_err(|_| ConversationError::Audit)?;
            }
            let started_by = first_sent_for.as_ref().unwrap_or(&initiation);
            let (sender, surface) = match &original {
                Some(saved) => (saved.sender().clone(), saved_surface.as_deref()),
                None => (writer.sender(), Some(caller.surface_id.as_str())),
            };
            let sent_by = match surface {
                None => None,
                Some(surface) => match service
                    .submission_origin(&id, &execution_id, &sender, surface, started_by.initiator())
                    .await
                {
                    Ok(origin) => Some(origin),
                    Err(error) if expected_ask_id.is_some() && !known => return Err(error.into()),
                    Err(error) => {
                        tracing::warn!(%id, ?error, "who sent the message could not be read");
                        None
                    }
                },
            };
            let standing = turn_standing(&writer, started_by, sent_by.as_ref());
            let origin = if known {
                None
            } else {
                service
                    .inner
                    .sending
                    .turn_origin_audit
                    .record(ConversationTurnOriginAuditRecord {
                        conversation_id: id.clone(),
                        organization_id: caller.organization_id.clone(),
                        execution_id: execution_id.clone(),
                        request_id: caller.action_id.clone(),
                        origin: sent_by.clone(),
                        sent_from: sent_from.clone(),
                        initiator_principal_id: caller.principal_id.clone(),
                        initiator_surface_id: caller.surface_id.clone(),
                        observed_at_ms: service.inner.clock.unix_milliseconds(),
                    })
                    .await
                    .map_err(|_| ConversationError::Audit)?;
                Some(sent_by)
            };
            let _being_sent = match &origin {
                Some(Some(origin)) if owner_wrote(initiation.initiator(), origin) => {
                    service
                        .person_writes(PersonMessage {
                            chat: id.clone(),
                            execution: execution_id.clone(),
                            caller: caller.clone(),
                        })
                        .await
                }
                _ => None,
            };
            let mut unadmitted = origin.as_ref().map(|origin| {
                let telemetry = service.telemetry();
                let conversation = id.to_string();
                telemetry.emit_with(|| {
                    crate::application::turn_telemetry::turn_submitted(
                        &conversation,
                        &execution_id,
                        origin.as_ref(),
                        sent_from.as_ref(),
                        service.inner.clock.unix_milliseconds(),
                    )
                });
                Unadmitted::opened(
                    telemetry,
                    conversation,
                    execution_id.clone(),
                    service.inner.clock.clone(),
                    hand_off.clone(),
                )
            });
            if let (Some(turn), false) = (&team_turn, known) {
                service.ask_team_models(turn, &id).await?;
            }
            let steady = match service.team_profiles() {
                Some(_) if !known => Some(service.inner.owner_moves.steady().await),
                _ => None,
            };
            let team_turn = match &steady {
                Some(_) => {
                    let record = load_conversation(service.inner.metadata.as_ref(), &id)
                        .await?
                        .ok_or(ConversationError::NotFound)?;
                    service
                        .access()
                        .admit(&record, &caller)
                        .map_err(ConversationError::from)?;
                    match service.profile_governs(&record) {
                        true => match service.turn_profile(&record).await {
                            Ok(turn) => turn,
                            Err(_) if service.has_submission(&id, &execution).await? => None,
                            Err(refused) => return Err(refused.into()),
                        },
                        false => None,
                    }
                }
                None => team_turn,
            };
            let team_turn = match (
                _selection.as_ref().and_then(|permit| permit.profile.get()),
                team_turn,
            ) {
                (Some(selected), Some(current))
                    if selected.owner == current.owner
                        && selected.root == current.root
                        && selected.profile.id == current.profile.id =>
                {
                    Some(selected.clone())
                }
                (Some(_), _) => return Err(ConversationError::ProfileNotUsable.into()),
                (None, current) => current,
            };
            let host_facts = match (&team_turn, known) {
                (_, true) => saved_facts.flatten(),
                (None, false) => None,
                (Some(turn), false) => Some(
                    service
                        .team_turn_facts(
                            turn,
                            &id,
                            &caller.organization_id,
                            &caller.acting_for(initiation.initiator())?,
                            origin.as_ref().and_then(Option::as_ref),
                        )
                        .await?,
                ),
            };
            let answer_tokens = if known {
                None
            } else {
                let capabilities = live.agent.about().model_limits().clone();
                let limits = capabilities.limits();
                let reserved = service.reserved_for_submission(&id, &live).await?;
                limits
                    .input_beside(reserved)
                    .ok_or(ConversationError::InvalidInput)?;
                Some(reserved)
            };
            let fresh_grant = if fresh {
                match initiation.initiator() {
                    Initiator::Grant(grant) => {
                        Some((grant.grant().to_owned(), grant.policy_revision()))
                    }
                    Initiator::Owner | Initiator::Shared(_) | Initiator::Agent(_) => None,
                }
            } else {
                None
            };
            let notes = if offers_notes(known, writer.is_person(), &mode) {
                Some(service.note_candidates(&id, &live).await)
            } else {
                None
            };
            let mut revision_hold = None;
            let mut saved_grant = None;
            if let Some((receiver, revision)) = fresh_grant {
                let grants = Arc::clone(
                    &service
                        .inner
                        .drive
                        .as_ref()
                        .ok_or(ConversationError::DrivePolicyUnenforceable)?
                        .grants,
                );
                revision_hold = Some(grants.hold_revision(&id, &receiver, revision).await?);
                saved_grant = Some((grants, receiver, revision));
            }
            writer.still_admitted(&live)?;
            let idle = !known && live.agent.state().unfinished().is_empty();
            if writer.is_app() && !known && !idle {
                return Err(ConversationError::TurnRunning.into());
            }
            let spoken = sent_from.as_ref().is_some_and(|from| from.spoken);
            let settler = (writer.is_person() && !follows_up && !presses)
                .then(|| {
                    super::super::reviewing::settle::settlement_of(
                        origin.as_ref().and_then(|o| o.as_ref()),
                        expected_ask_id.as_deref(),
                        spoken,
                        returns_ask,
                    )
                })
                .flatten();
            let settling = match settler {
                Some(settler) => match service
                    .settle_waiting_ask(
                        &id,
                        super::super::reviewing::settle::SettleAttempt {
                            settlement: settler,
                            caller: &caller,
                            initiator: initiation.initiator(),
                            expected: expected_ask_id.as_deref(),
                            text: &settle_text,
                            voice_grant_id: voice_grant_id.as_deref(),
                        },
                    )
                    .await
                {
                    Ok(settling) => settling,
                    Err(error) => return Err(error.into()),
                },
                None => None,
            };
            if expected_ask_id.is_some() && settling.is_none() {
                return Err(ConversationError::AskChanged.into());
            }
            let (answered, mut answer_writes) = settling
                .map(|settling| {
                    let (ask, settler, writes) = settling.into_parts();
                    ((ask, settler), writes)
                })
                .unzip();
            if let Some((ask, settler)) = answered.as_ref() {
                service
                    .inner
                    .summaries
                    .bind_answer(
                        &id,
                        ask,
                        AnswerAttempt {
                            execution: execution.clone(),
                            actor: actor.clone(),
                            settlement: *settler,
                        },
                    )
                    .await?;
            }
            let mut taken = None;
            let offered_before = carried
                .lock()
                .expect("carried contexts")
                .take()
                .filter(|(from, _)| std::sync::Weak::ptr_eq(from, &Arc::downgrade(&live)))
                .map(|(_, took)| took);
            let contexts = match &original {
                Some(saved) => saved.app_model_context().to_vec(),
                None if idle && !writer.is_internal() => {
                    let took = offered_before.unwrap_or_else(|| live.app_reviews.take_held());
                    let contexts = took.contexts();
                    taken = Some(took);
                    contexts
                }
                None => Vec::new(),
            };
            let project_rules = match &original {
                Some(saved) => saved.project_rules().to_vec(),
                None => service.confirmed_project_rule_contexts(&id).await?,
            };
            let message = message
                .sent_by(writer.sender())
                .with_app_model_context(contexts)
                .map_err(|_| ConversationError::InvalidInput)?
                .with_project_rules(project_rules)
                .map_err(|_| ConversationError::InvalidInput)?;
            if let Some(rules) = service.inner.permission_rules.as_ref() {
                rules.arm(&id.to_string(), &execution, standing);
            }
            service.mark_unfinished(&id).await?;
            if let Some(took) = taken.as_mut() {
                took.asking();
            }
            asking.store(true, Ordering::SeqCst);
            let shared_turn = matches!(initiation.initiator(), Initiator::Shared(_));
            let settler_principal =
                settler_principal_for(message.sender(), &actor, initiation.initiator())
                    .map(str::to_owned);
            let mut turn = HostTurn {
                facts: host_facts,
                notes: notes.unwrap_or_default(),
                answer_tokens,
                admitted: on_admission,
                ..HostTurn::new(initiation)
            };
            if matches!(mode, SubmissionMode::Steer)
                && live.agent.about().operations().native_steering()
            {
                if let (Some(hold), Some((grants, receiver, revision))) =
                    (revision_hold.take(), saved_grant)
                {
                    turn.check = Some(Arc::new(ConfirmSavedGrant {
                        hold: std::sync::Mutex::new(Some(hold)),
                        grants,
                        id: id.clone(),
                        receiver,
                        revision,
                    }));
                } else if let Some(writes) = answer_writes.take() {
                    turn.check = Some(Arc::new(ReleaseAnswer(std::sync::Mutex::new(Some(writes)))));
                }
            }
            let mut sent = NewTurn::built(message.clone())
                .id(execution.as_str())
                .host(turn);
            if let Some(mode) = required_mode {
                sent = sent.approval_mode(mode);
            }
            let agent = live.agent.acting_as(actor.into());
            let given = match mode {
                SubmissionMode::Queue => agent.send(sent).await.map(Steered::Waits),
                SubmissionMode::Steer => agent.steer(sent).await,
            };
            let delivery = match given {
                Err(SendError::Unrecorded { turn, missing }) => {
                    Ok((Steered::Waits(turn), Some(missing)))
                }
                Err(error) => Err(ConversationError::from(error)),
                Ok(steered) => Ok((steered, None)),
            };
            drop(revision_hold);
            drop(steady);
            if shared_turn {
                service.shared_turns_changed();
            }
            let again = match &delivery {
                Err(ConversationError::ApprovalModeNotApplied | ConversationError::Closed) => true,
                Err(ConversationError::Send(error)) => matches!(**error, SendError::CutOff),
                _ => false,
            } && !writer.opens_nothing()
                && !owner.stopping.load(Ordering::SeqCst);
            if let Some(unadmitted) = unadmitted.take() {
                unadmitted.answered(delivery.as_ref().map(|_| ()), again);
            }
            if let (Err(error), Some(mut took)) = (&delivery, taken) {
                if Reach::of_asked(error) == Reach::NotTaken {
                    took.handed_back();
                    if again {
                        *carried.lock().expect("carried contexts") =
                            Some((Arc::downgrade(&live), took));
                    }
                }
            }
            let (steered, unrecorded) = match delivery {
                Err(error) if again => return Err(Halt::Again(error)),
                delivery => delivery?,
            };
            let shows = answered.is_some()
                || nessa_projection::message_shows(&message)
                || !live.agent.session().shows_only_posts().await;
            if !known && !writer.is_internal() && shows {
                let said_at = service
                    .summarize_message(
                        &id,
                        &message,
                        answered
                            .as_ref()
                            .map(|(ask, settler)| (ask.as_str(), *settler)),
                        settler_principal.as_deref(),
                        answer_writes,
                    )
                    .await;
                let (post_service, id, live) = (service.clone(), id.clone(), live.clone());
                let execution = execution.clone();
                service.spawn_task(async move {
                    let post = live.agent.session().last_post_since(&execution).await;
                    drop(live);
                    if let (Some(said_at), Some(post)) = (said_at, post) {
                        post_service
                            .summarize_post_over(&id, said_at, post.as_str())
                            .await;
                    }
                });
            }
            let disposition = match steered {
                Steered::Joined(_) => ConversationDisposition::Injected,
                Steered::Waits(turn) => {
                    if service.watch_turn(&id, live, turn, !known).await {
                        ConversationDisposition::Settled
                    } else {
                        ConversationDisposition::Queued
                    }
                }
            };
            if let Some(missing) = unrecorded {
                return Err(ConversationError::AdmissionEvidence(missing).into());
            }
            Ok(SubmissionReceipt {
                execution_id,
                disposition,
            })
        };
        let outcome = async move {
            let submitted: Result<SubmissionReceipt, Halt> = submission.await;
            match submitted {
                Err(Halt::Failed(_) | Halt::Again(_))
                    if !asked_when_refused.load(Ordering::SeqCst)
                        && refused_for.opening_ended() =>
                {
                    Err(ConversationError::McpApp(McpAppError::Cancelled).into())
                }
                submitted => submitted,
            }
        };
        (asked, outcome)
    }

    pub(in crate::application::service) async fn watch_turn(
        &self,
        conversation: &ConversationId,
        live: Arc<LiveConversation>,
        turn: Turn,
        new_submission: bool,
    ) -> bool {
        let id = turn.run().to_owned();
        if turn.result().now_or_never().is_some() {
            self.turns_ended(conversation);
            let (sign_in, reply) = if new_submission {
                live.agent
                    .session()
                    .read_snapshot(|snapshot| {
                        (
                            super::sign_in::settled_sign_in(snapshot, &id),
                            completed_reply(snapshot, &id),
                        )
                    })
                    .await
                    .unwrap_or((None, None))
            } else {
                (None, None)
            };
            if new_submission {
                self.report_sign_in(live.opened_agent, sign_in);
            }
            let service = self.clone();
            let settled_in = conversation.clone();
            let settled = live.clone();
            self.spawn_task(async move { service.after_settle(&settled_in, settled).await });
            drop(live);
            if let Some(reply) = reply {
                self.summarize_reply(conversation, &reply).await;
            }
            self.surface_after_screen_turn(conversation, turn.id())
                .await;
            return true;
        }
        if !live.watched.lock().await.insert(id.clone()) {
            return false;
        }
        let service = self.clone();
        let conversation = conversation.clone();
        self.spawn_task(async move {
            let _result = turn.result().await;
            service.turns_ended(&conversation);
            let (sign_in, reply) = live
                .agent
                .session()
                .read_snapshot(|snapshot| {
                    (
                        super::sign_in::settled_sign_in(snapshot, &id),
                        completed_reply(snapshot, &id),
                    )
                })
                .await
                .unwrap_or((None, None));
            service.report_sign_in(live.opened_agent, sign_in);
            live.watched.lock().await.remove(&id);
            service.after_settle(&conversation, live).await;
            if let Some(reply) = reply {
                service.summarize_reply(&conversation, &reply).await;
            }
            service
                .surface_after_screen_turn(&conversation, turn.id())
                .await;
        });
        false
    }
}

pub(in crate::application::service) fn turn_standing(
    writer: &Writer,
    initiation: &Initiation,
    sent_by: Option<&TurnOrigin>,
) -> TurnStanding {
    if !writer.offers_remember() || !matches!(initiation.initiator(), Initiator::Owner) {
        TurnStanding::Other
    } else if sent_by.is_some_and(|origin| owner_wrote(initiation.initiator(), origin)) {
        TurnStanding::OwnerPresent
    } else {
        TurnStanding::OwnerAway
    }
}
