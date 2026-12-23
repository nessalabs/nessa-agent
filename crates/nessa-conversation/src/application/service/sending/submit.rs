use super::super::carried;
use super::super::moving::channels::AgentBrief;
use super::super::offers_notes;
use super::super::provider_approval_mode;
use super::super::records::SelectionHeld;
use super::super::settler_principal_for;
use super::super::Carried;
use super::super::ConversationCaller;
use super::super::ConversationService;
use super::super::Halt;
use super::super::LiveConversation;
use super::super::Reach;
use super::super::Reopen;
use super::super::SpanHandOff;
use super::super::SubmissionMode;
use super::super::SubmitFailure;
use super::super::Unadmitted;
use super::super::Writer;
use super::mutation::SubmissionPermit;
use crate::application::mcp_apps::McpAppError;
use crate::application::metadata_target::load_conversation;
use crate::application::retries::Waiting;
use crate::application::AnswerAttempt;
use crate::application::ConversationError;
use crate::application::ConversationFileLinkAuditRecord;
use crate::application::ConversationFileLinkCause;
use crate::application::ConversationFileLinkState;
use crate::application::ConversationTurnOriginAuditRecord;
use crate::application::RevisionHold;
use crate::application::ShareGrants;
use crate::application::SubmittedMessage;
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_domain::agent_execution::executions::MessageKind;
use nessa_agent_domain::agent_execution::prompts::ArtifactAsk;
use nessa_agent_domain::agent_execution::prompts::ImageReference;
use nessa_agent_domain::agent_execution::prompts::LinkedFile;
use nessa_agent_domain::agent_execution::prompts::PromptText;
use nessa_agent_domain::agent_execution::prompts::UploadedFileReference;
use nessa_agent_domain::agent_execution::prompts::UserMessage;
use nessa_agent_domain::common::value_objects::ImageMediaType;
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_engine::agent_execution::agents::AdmissionEvidence;
use nessa_agent_engine::agent_execution::agents::AdmissionEvidenceFailure;
use nessa_agent_engine::agent_execution::agents::Agent;
use nessa_agent_engine::agent_execution::agents::QueueAdmission;
use nessa_agent_engine::agent_execution::agents::SteeringDelivery;
use nessa_agent_engine::agent_execution::agents::SteeringEvidence;
use nessa_agent_engine::agent_execution::executions::Submitter;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::agents::AttachmentFailureCode;
use nessa_agent_ports::agent_execution::agents::AttachmentPhase;
use nessa_agent_ports::agent_execution::commands::MutationPlan;
use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_agent_ports::agent_execution::executions::AfterSaveCheck;
use nessa_agent_ports::agent_execution::executions::AfterSaveRefusal;
use nessa_agent_ports::agent_execution::executions::ExecutionRequest;
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_auth::domain::Owner;
use nessa_auth::domain::PrincipalId;
use nessa_conversation_core::ConversationId;
use nessa_projection::clipped;
use nessa_projection::IntoView;
use nessa_projection::MAX_TEXT;
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::nudge;
use nessa_session_view::view::ConversationDisposition;
use nessa_session_view::view::SubmissionReceipt;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::sync::Weak;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::sync::OwnedMutexGuard;

enum SubmissionDelivery {
    Queued(QueueAdmission),
    Injected { evidence: SteeringEvidence },
}

/// Whether `live`'s agent runs at its conversation's approval mode. Attached,
/// the mode is the one applied to that attachment. With none yet, or one
/// still opening, it is the mode the agent opens its attachment at
/// (`Agent::approval_mode`): a message sent just after the conversation
/// opened again is checked against that, not refused for being early.
async fn mode_holds(live: &LiveConversation) -> bool {
    let _ = live.join_attachment_owner().await;
    if !matches!(
        live.agent.attachment_status().phase(),
        AttachmentPhase::Attached
            | AttachmentPhase::Absent
            | AttachmentPhase::Waiting
            | AttachmentPhase::Starting
    ) {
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
    committed.is_some_and(|mode| live.agent.approval_mode() == Some(provider_approval_mode(mode)))
}

fn admission_evidence_error(failure: &AdmissionEvidenceFailure) -> ConversationError {
    ConversationError::AdmissionEvidence {
        audit: failure.audit().cloned(),
        storage: failure.storage().cloned(),
    }
}

/// What a turn that completed said last, as the saved session records it.
///
/// A reply that calls tools is several runs of text with the tool calls
/// between them, and a list previews the last run: what the agent said when it
/// finished, not what it said it was about to do. Only text is read, never a
/// thought, and no more of it than a preview could use.
fn completed_reply(snapshot: Option<&SessionSnapshot>, execution: &str) -> Option<String> {
    let record = snapshot?
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == execution)?;
    if !matches!(record.result, Some(Ok(ExecutionOutcome::Completed))) {
        return None;
    }
    let mut reply = String::new();
    let mut after_tool = false;
    for event in &record.events {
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

/// Whether the saved session still has a turn that names images and has not
/// settled. Such a turn is dispatched when the agent next opens, and its images
/// are read then, so its conversation's files must outlive a close that did not
/// reach the agent. Without a snapshot nothing is known, which is not the same
/// as knowing there is nothing.
/// Whether a submission offers the agent the notes waiting for a turn: a
/// person's queued message not already admitted. It is offered whether or
/// not the conversation looks idle now; the agent decides that under the
/// lock that admits the turn, so a turn that ends in between cannot leave an
/// idle admission without the notes it should take.
/// Drops one grant's admission permit after the steer is saved, then
/// compares the live revision. A match keeps that second permit until the
/// provider operation starts. Drop releases it if `steer` never asks.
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
            // The permit taken before the save. Released before the
            // compare, so a change that waited on the save can land and
            // this compare can see it. The std mutex is not held across
            // the compare.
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

    /// The command bytes a receipt may name. Invalid input is refused here, before
    /// any durable stage, because a request that was never sent must stay reusable
    /// once its bytes are corrected.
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
        // Blank text is no text. The message's own rules then decide whether
        // what remains is a message: some text, some images, or both.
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
        // Nothing is opened, resolved, or followed here. Whether the file
        // is there is only true or false when the agent opens it, which is
        // later than this and behind a permission the reader answers, so a
        // check now would prove nothing and would refuse a file the reader
        // is about to create. What the gateway does check is the whole of
        // what it can: that the path can be said faithfully, which is the
        // domain's rule and which every path travels through.
        let files = message
            .files
            .into_iter()
            .map(|file| LinkedFile::new(file.path).map_err(|_| ConversationError::InvalidInput))
            .collect::<Result<Vec<_>, _>>()?;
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
        );
        Ok((execution, message))
    }

    /// Admit one SDK-owned queued/steering input. Its completion outlives this call and its socket.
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

    /// [`Self::submit_as`] for a caller already holding admission for the
    /// whole call (`held`), which is not asked for again. Tokio's lock is
    /// fair: a second read queues behind a waiting retirement, which waits on
    /// the first, and neither moves until retirement gives up waiting.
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

    /// Reuse the scheduler's selection lock without queueing behind ourselves.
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
        // A message that reaches an agent between a failed turn and its
        // recovery is refused with nothing taken (`Halt::Again`): the agent
        // is stopping, or would run it at a mode other than the
        // conversation's. It is offered again until the agent has recovered,
        // or is found stuck and the conversation opened again, for as long
        // as a stop may take. Every offer carries the same message identity,
        // so one the agent did take is answered with its own delivery
        // (`messages_sent_while_a_failed_turn_settles_are_not_refused_for_the_mode`).
        // What an offer took from the apps and was refused with is offered
        // again with the message, not reported dropped and then missing
        // from it; should no offer be taken, it is reported dropped unsent
        // as this goes (row C11).
        let deadline = nessa_timer::clock::now() + self.inner.deletion_budgets.stop;
        let carried = Carried::default();
        // Who answers for the turn's span between offers.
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
            // Only before anything is asked: admission, and the resolve.
            Ok(Err(Halt::Retired)) => SubmitFailure::Retired,
            Ok(Err(Halt::Failed(error) | Halt::Again(error))) if asked => {
                SubmitFailure::Asked(error)
            }
            Ok(Err(Halt::Failed(error) | Halt::Again(error))) => SubmitFailure::NotAsked(error),
            Err(_) => SubmitFailure::TaskFailed { asked },
        };
        Err(failure)
    }

    /// The submission task, shared by normal supervision and controlled polling
    /// in the desktop-stop ordering test. Refusal attribution stays on this task.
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
    pub(in crate::application::service) fn submission_future_permitted(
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
        // Set just before the agent is asked to take it, on the submission's
        // own task: what the caller reads to know whether it was.
        let asked = Arc::new(AtomicBool::new(false));
        let asking = asked.clone();
        // Who wrote it, read as it is refused (M10).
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
            let actor = caller.actor()?;
            let expected_ask_id = message.expected_ask_id.clone();
            let returns_ask = message.returns_ask;
            let follows_up = message.follow_up_of.is_some();
            let voice_grant_id = message.voice_grant_id.clone();
            let settle_text = message.text.clone();
            let expected_selection = message.expected_selection.clone();
            let sent_from = message.sent_from.clone();
            let (execution, message) = Self::canonical_user_message(
                service.inner.limits.max_input_bytes,
                &execution_id,
                message,
            )?;
            // A deferred restored conversation is fetched before a message
            // opens an agent. A missing source refuses the send, and does not
            // start a fresh session over the history that was not fetched.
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
            // An app's message is for a live opening, and opens none: one
            // ended by the desktop stopping the agent is refused below, not
            // opened again for it.
            // An opening this message waits on is its own: the view says
            // so, and a reply says how long the machine took.
            let _sending = service
                .inner
                .setup
                .get()
                .map(|steps| steps.sending(&id, &execution_id));
            let (mut owner, mut live) = service
                .resolve_opening(&id, &caller, !writer.opens_nothing())
                .await?;
            // A message is use: an agent is not parked from under it.
            owner.touch(service.inner.clock.unix_milliseconds());
            // Opened again at most once for this message: by the stuck agent
            // it found, or by one that failed while it was being checked.
            let mut reopened = false;
            let (original, saved_initiation, saved_facts, known, non_default_mode) = {
                // An agent that stopped itself and waits for its owner's
                // close takes nothing more (`Agent::awaits_close`): the
                // conversation is stopped, not gone, so a person's message
                // closes it and opens the conversation again, as a desktop
                // stop would have. So is one whose attachment failed, or that
                // lost the conversation's approval mode with it
                // (`resumption::stuck`): it would open again at the mode it
                // was first opened with, and the check below would refuse
                // every message for as long as it lived. Its failed turn and
                // what was queued behind it settle first, as they do before
                // the gateway's own retry closes it; a message that came
                // while they settle waits for that rather than being refused
                // (`messages_sent_while_a_failed_turn_settles_are_not_refused_for_the_mode`).
                // An app's message opens nothing, and is refused below as
                // before.
                let refused = live.agent.attachment_status().phase()
                    == AttachmentPhase::Failed(AttachmentFailureCode::ContextNotRestored);
                let reopen = if reopened
                    || refused
                    || writer.opens_nothing()
                    || owner.stopping.load(Ordering::SeqCst)
                {
                    None
                } else if live.agent.awaits_close()
                    || (super::resumption::stuck(&live).await && service.settles(&live).await)
                {
                    Some(Reopen::Ended)
                } else if service.reach_moved(&id, &owner, &live, &execution).await {
                    Some(Reopen::ReachMoved)
                } else {
                    None
                };
                if let Some(reason) = reopen {
                    // The ended agent holds its history's lease until the last
                    // handle goes, so this one goes before the conversation
                    // opens again.
                    drop(live);
                    service.reopen_ended(&id, owner, reason).await;
                    (owner, live) = service.resolve_opening(&id, &caller, true).await?;
                    reopened = true;
                }
                service.finish_agent_switch_before_submission(&id).await?;
                // A submission the agent already has is the agent's to answer:
                // the same message recovers its original delivery and any
                // other is a conflict, whatever this conversation holds today.
                // Its images were checked when it was first accepted. Asking
                // again would turn a retry of a delivered turn into "not
                // found" once its upload was let go, where the same retry of a
                // text turn succeeds. A retry carries what its saved record
                // holds, never what is held now: the agent compares it with
                // the message it has
                // (`c12_a_retry_of_a_message_the_agent_has_carries_what_its_record_holds`).
                let original = live
                    .agent
                    .session_manager()
                    .snapshot()
                    .await
                    .and_then(|snapshot| {
                        snapshot
                            .invocations
                            .iter()
                            .find(|record| record.request.execution_id == execution)
                            .map(|record| {
                                (
                                    record.request.clone(),
                                    (record.initiation.clone(), record.host_facts.clone()),
                                )
                            })
                    });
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
                    return Err(ConversationError::Agent(AgentError::AttachmentUnavailable(
                        AttachmentPhase::Failed(AttachmentFailureCode::ContextNotRestored),
                    ))
                    .into());
                }
                let (original, saved) = original.unzip();
                let (saved_initiation, saved_facts) = saved.unzip();
                let known = original.is_some();
                // A submission the agent already has shares the span its
                // first offer opened, and that turn is running: an earlier
                // pass of this attempt that was offered again must not end
                // it as refused.
                if known {
                    hand_off.taken_over();
                } else if !owner.stopping.load(Ordering::SeqCst) {
                    let model = live.agent.capabilities().model().model_id().to_owned();
                    let brief = AgentBrief {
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
                // A thread its agent closed is open again for new work. A
                // retry of a message the agent already has is not new work:
                // the turn that closed the thread may be that very message.
                if !known && owner.closing.load(Ordering::SeqCst) {
                    service.inner.metadata.open_thread(&id).await?;
                    service.refresh_closing(&id, &owner).await?;
                }
                // Asked under the submission lock, which a desktop stop takes
                // to mark the owner: an owner being stopped is handed no new
                // message (`an_owner_marked_as_stopping_is_handed_no_message`,
                // #528), before anything about it is recorded. A message it
                // already has is still answered with its own delivery
                // (`a_retry_of_a_message_the_stopping_owner_has_recovers_its_delivery`).
                if owner.stopping.load(Ordering::SeqCst) && !known {
                    return Err(ConversationError::Agent(AgentError::Closed).into());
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
                    // Its attachment failed, lost its mode, or is opening
                    // again at the agent's first mode, after it was looked at
                    // above, or it has not settled yet: offered again (see
                    // `submit_as`), it is found settled and stuck, and the
                    // conversation opened again.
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
                    known,
                    non_default_mode,
                )
            };
            // New work of a governed principal (an installed app) is admitted
            // under its gate, held until this future ends, past the enqueue:
            // the next call it makes, and a fence, find this one landed
            // (`principals`). A message the agent already has is not new.
            let mut principal = if known {
                None
            } else {
                service.admit_principal(&caller, Some(&id)).await?
            };
            if let Some(admitted) = principal.as_mut() {
                admitted.working(&id);
            }
            // Checked above, and again by the agent as it admits the turn:
            // its attachment can fail in between, and a turn admitted then
            // would run at the mode the agent was opened with.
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
            // A Drive grant's turn is admitted only where every call it asks
            // about is checked against the grant's policy, and is saved as
            // checked (rows J26 and J27).
            // A retry by the same initiator is answered from what was saved,
            // checked or not, and is not admitted again; one by another is
            // the agent's conflict to refuse.
            let retried = saved_initiation
                .filter(|saved| saved.initiator() == writer.initiation().initiator());
            // Read before `retried` moves into `initiation`. A saved turn's
            // retry is not checked again.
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
                // Refuse before acceptance what the agent would refuse at dispatch,
                // and any digest this conversation did not upload itself.
                let operation_capabilities = live.agent.operation_capabilities();
                let attachments = service
                    .inner
                    .attachments
                    .as_ref()
                    .filter(|_| {
                        service.takes_images(&live.agent, live.opened_agent, operation_capabilities)
                            != Some(false)
                    })
                    .ok_or(ConversationError::ImagesUnsupported)?;
                let limits = live.agent.capabilities().image_input().cloned();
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
                                ConversationError::Agent(AgentError::ImageInputRefused(
                                    violation.into(),
                                ))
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
            // A message naming paths is recorded before it is admitted, and
            // what is recorded is the naming — not a read, and not even a
            // successful admission, both of which happen later and may not
            // happen at all. Before rather than after because the failure to
            // avoid is an agent holding a path with no record of who pointed it
            // there; a record for a submission that is then refused is the
            // harmless direction, and is still true.
            //
            // Only for a submission the agent has not already seen. A retry is
            // the SDK's to settle: the same message recovers its original
            // delivery, and any other message under the same identity is a
            // conflict it refuses. Recording here would write evidence naming
            // paths that the conflicting retry never delivered — and, because
            // the first submission of that identity may have named no files at
            // all and so written nothing to contradict, that evidence would
            // stand unopposed. That is the forgery this condition closes.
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
            // Where this attempt came from is recorded before it is
            // admitted, for the same reason as a naming above, and only for
            // a submission the agent has not already seen: a retry the agent
            // settles from what it saved was recorded when it was first sent.
            // Read as `read_turn` will read the saved turn, so the record and
            // a later read cannot disagree. A reading that fails is recorded
            // as unread rather than refusing the message: the facts it would
            // have been read from are recorded beside it, and an unread
            // record is kept apart from a read one, so a retry that reads
            // where an earlier attempt could not is no contradiction.
            let origin = if known {
                None
            } else {
                let origin = match service
                    .submission_origin(
                        &id,
                        &execution_id,
                        &writer.sender(),
                        &caller.surface_id,
                        initiation.initiator(),
                    )
                    .await
                {
                    Ok(origin) => Some(origin),
                    Err(error) if expected_ask_id.is_some() => return Err(error.into()),
                    Err(error) => {
                        tracing::warn!(%id, ?error, "who sent the message could not be read");
                        None
                    }
                };
                service
                    .inner
                    .turn_origin_audit
                    .record(ConversationTurnOriginAuditRecord {
                        conversation_id: id.clone(),
                        organization_id: caller.organization_id.clone(),
                        execution_id: execution_id.clone(),
                        request_id: caller.action_id.clone(),
                        origin: origin.clone(),
                        sent_from: sent_from.clone(),
                        initiator_principal_id: caller.principal_id.clone(),
                        initiator_surface_id: caller.surface_id.clone(),
                        observed_at_ms: service.inner.clock.unix_milliseconds(),
                    })
                    .await
                    .map_err(|_| ConversationError::Audit)?;
                Some(origin)
            };
            // The turn's span starts once its origin is on record, and ends
            // as refused unless the agent takes the turn (`Unadmitted`).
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
                (Some(turn), false) => {
                    let initiator = match initiation.initiator() {
                        Initiator::Shared(person) => PrincipalId::new(person.person())
                            .map_err(|_| ConversationError::InvalidInput)?,
                        _ => caller.principal_id.clone(),
                    };
                    Some(
                        service
                            .team_turn_facts(
                                turn,
                                &id,
                                &caller.organization_id,
                                &initiator,
                                origin.as_ref().and_then(Option::as_ref),
                            )
                            .await?,
                    )
                }
            };
            // A saved request owns its admission budget after model changes.
            // The incoming message is replaced below so SDK recovery still
            // checks content, actor, initiation and operation conflicts.
            let request = if let Some(original) = original {
                original
            } else {
                // ACP owns hidden context/tokenization. Fresh submissions
                // conservatively reserve the verified effective context budget.
                let capabilities = live.agent.capabilities();
                let limits = capabilities.limits();
                let reserved = service.reserved_for_submission(&id, &live).await?;
                if reserved > limits.max_output() || reserved >= limits.max_context_window() {
                    return Err(ConversationError::InvalidInput.into());
                }
                ExecutionRequest {
                    execution_id: execution.clone(),
                    user_message: message.clone(),
                    estimated_input_tokens: u64::from(limits.max_context_window() - reserved),
                    reserved_output_tokens: reserved,
                }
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
                        .get()
                        .ok_or(ConversationError::DrivePolicyUnenforceable)?
                        .grants,
                );
                revision_hold = Some(grants.hold_revision(&id, &receiver, revision).await?);
                saved_grant = Some((grants, receiver, revision));
            }
            // Just before the enqueue, still under the submission lock, which
            // every submission to this conversation takes: an app's message is
            // for the opening it was admitted in, its mount not released
            // (`m10_a_release_before_the_submission_lock_refuses_the_message`).
            writer.still_admitted(&live)?;
            // Idle: nothing runs and nothing waits, so a message admitted now
            // starts at once, with nothing ahead of it to reorder or remove.
            // Only such a message carries what apps hold
            // (`c10_a_message_queued_behind_a_turn_carries_no_context_and_leaves_it_held`),
            // and an app's own message is only ever admitted so
            // (`m11_an_apps_message_waits_for_nobody_it_is_refused_while_a_turn_runs`).
            // A retry is the agent's to settle, whatever runs now.
            let idle = !known && live.agent.idle_for_approval_change().await;
            if writer.is_app() && !known && !idle {
                return Err(ConversationError::TurnRunning.into());
            }
            let spoken = sent_from.as_ref().is_some_and(|from| from.spoken);
            let settler = (writer.is_person() && !follows_up)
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
            // Past every refusal that takes nothing (M10's recheck above, and
            // `turn_running`): a message admitted while idle takes what is
            // held, and from here they are its own. A release or an end finds
            // them gone, and a mount's newer update is held anew
            // (`c9_a_message_takes_the_contexts_and_a_release_meanwhile_drops_none`).
            // What it took is this task's own: should the task end, however,
            // before the agent was asked, each is reported dropped unsent as
            // it goes (row C11).
            // An earlier offer of this message to this same agent, refused
            // to be offered again, took them already: they are offered again
            // as they were. One taken from an agent since replaced, or not
            // carried now, is reported dropped unsent as it goes.
            let mut taken = None;
            let offered_before = carried
                .lock()
                .expect("carried contexts")
                .take()
                .filter(|(from, _)| std::sync::Weak::ptr_eq(from, &Arc::downgrade(&live)))
                .map(|(_, took)| took);
            let contexts = match known {
                true => request.user_message.app_model_context().to_vec(),
                false if idle && !writer.is_internal() => {
                    let took = offered_before.unwrap_or_else(|| live.app_reviews.take_held());
                    let contexts = took.contexts();
                    taken = Some(took);
                    contexts
                }
                false => Vec::new(),
            };
            let project_rules = match known {
                true => request.user_message.project_rules().to_vec(),
                false => service.confirmed_project_rule_contexts(&id).await?,
            };
            let message = message
                .sent_by(writer.sender())
                .with_app_model_context(contexts)
                .map_err(|_| ConversationError::InvalidInput)?
                .with_project_rules(project_rules)
                .map_err(|_| ConversationError::InvalidInput)?;
            if let Some(rules) = service.inner.permission_rules.get() {
                rules.arm(
                    &id.to_string(),
                    &execution,
                    writer.offers_remember() && matches!(initiation.initiator(), Initiator::Owner),
                );
            }
            let request = ExecutionRequest {
                user_message: message.clone(),
                ..request
            };
            // Marked before the agent is asked, so a restart from here on
            // finds this conversation and resumes the turn (`resumption`).
            service.mark_unfinished(&id).await?;
            // Asked from here: whatever becomes of this task, what it took
            // follows the message, and only the agent's own refusal hands
            // it back (C11b).
            if let Some(took) = taken.as_mut() {
                took.asking();
            }
            asking.store(true, Ordering::SeqCst);
            // Saved as started by whom it was admitted for: the owner, or
            // the Drive grant as it stood at admission, its tools checked
            // (rows J15 and J27).
            let shared_turn = matches!(initiation.initiator(), Initiator::Shared(_));
            let settler_principal =
                settler_principal_for(message.sender(), &actor, initiation.initiator())
                    .map(str::to_owned);
            let mut submitter = Submitter::new(actor, initiation).with_host_facts(host_facts);
            if let Some(notice) = on_admission {
                submitter = submitter.when_admitted(notice);
            }
            if let Some(mode) = required_mode {
                submitter = submitter.with_approval_mode(mode);
            }
            if matches!(mode, SubmissionMode::Steer)
                && live.agent.operation_capabilities().native_steering()
            {
                if let (Some(hold), Some((grants, receiver, revision))) =
                    (revision_hold.take(), saved_grant)
                {
                    submitter = submitter.with_after_save(Arc::new(ConfirmSavedGrant {
                        hold: std::sync::Mutex::new(Some(hold)),
                        grants,
                        id: id.clone(),
                        receiver,
                        revision,
                    }));
                } else if let Some(writes) = answer_writes.take() {
                    submitter = submitter.with_after_save(Arc::new(ReleaseAnswer(
                        std::sync::Mutex::new(Some(writes)),
                    )));
                }
            }
            let delivery = match (mode, notes) {
                (SubmissionMode::Queue, Some(candidates)) => live
                    .agent
                    .enqueue_with_notes(request, submitter, candidates)
                    .await
                    .map(SubmissionDelivery::Queued),
                (SubmissionMode::Queue, None) => live
                    .agent
                    .enqueue(request, submitter)
                    .await
                    .map(SubmissionDelivery::Queued),
                (SubmissionMode::Steer, _)
                    if !live.agent.operation_capabilities().native_steering() =>
                {
                    live.agent
                        .enqueue_steering(request, submitter)
                        .await
                        .map(SubmissionDelivery::Queued)
                }
                (SubmissionMode::Steer, _) => {
                    live.agent
                        .steer(request, submitter)
                        .await
                        .map(|delivery| match delivery {
                            SteeringDelivery::Queued(receipt) => {
                                SubmissionDelivery::Queued(receipt)
                            }
                            SteeringDelivery::Injected { evidence, .. } => {
                                SubmissionDelivery::Injected { evidence }
                            }
                        })
                }
            };
            // Enqueue kept the permit through the save and through starting
            // the runner, and drops it here, before the turn is watched. A
            // native steer released its second permit when the provider
            // operation started, before the response wait. A revoke of this
            // grant applies from here, not across the turn itself.
            drop(revision_hold);
            drop(steady);
            // Saved: a share that moved between admission and the save is
            // asked again now, and the turn stopped if nothing lets it run.
            if shared_turn {
                service.shared_turns_changed();
            }
            // Refused: what it took went nowhere, and each is reported
            // dropped unsent (`c11_a_refused_submission_drops_what_it_took_on_record`).
            // Admitted, and saved before the agent answered: what it carried
            // went with it, and should the turn then fail, it is lost (C13).
            // A steer refused or left unchecked after that save is the same:
            // the contexts stay with the saved turn
            // (`c13_a_saved_steer_refused_after_save_does_not_drop_the_contexts_it_carried`,
            // `c13_a_saved_steer_unavailable_after_save_does_not_drop_the_contexts_it_carried`).
            // Unresolved: it follows the message, whose record covers it.
            let delivery = delivery.map_err(|error| match error {
                AgentError::RefusedAfterSave => ConversationError::RevokedAfterSave,
                AgentError::AfterSaveUnavailable => ConversationError::UnavailableAfterSave,
                AgentError::ApprovalModeChanged => ConversationError::ApprovalModeNotApplied,
                other => ConversationError::Agent(other),
            });
            // Refused for now, to be offered again: what it took goes with
            // the next offer (`a_message_offered_again_carries_the_contexts_it_took`).
            let again = matches!(
                delivery,
                Err(ConversationError::ApprovalModeNotApplied
                    | ConversationError::Agent(AgentError::Closed))
            ) && !writer.opens_nothing()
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
            let delivery = match delivery {
                Err(error) if again => return Err(Halt::Again(error)),
                delivery => delivery?,
            };
            // The agent has the message now, so the list says so — before the
            // turn's watcher can record its reply, which must land after it. A
            // retry of a message the agent already had says nothing new.
            // The same write takes down the question the message answered:
            // the list never shows the message and the question still up.
            if !known && !writer.is_internal() {
                service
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
            }
            match delivery {
                SubmissionDelivery::Queued(receipt) => {
                    let evidence_error = match receipt.evidence() {
                        AdmissionEvidence::Acknowledged => None,
                        AdmissionEvidence::Failed(failure) => {
                            Some(admission_evidence_error(failure))
                        }
                    };
                    let settled = service.watch_receipt(&id, live, receipt, !known).await;
                    if let Some(error) = evidence_error {
                        return Err(error.into());
                    }
                    Ok(SubmissionReceipt {
                        execution_id,
                        disposition: if settled {
                            ConversationDisposition::Settled
                        } else {
                            ConversationDisposition::Queued
                        },
                    })
                }
                SubmissionDelivery::Injected { evidence, .. } => {
                    if let SteeringEvidence::Failed(failure) = &evidence {
                        return Err(admission_evidence_error(failure).into());
                    }
                    Ok(SubmissionReceipt {
                        execution_id,
                        disposition: ConversationDisposition::Injected,
                    })
                }
            }
        };
        let outcome = async move {
            let submitted: Result<SubmissionReceipt, Halt> = submission.await;
            // An app's message refused before the agent was asked, while its
            // own apps say its opening had ended or its mount been released:
            // the stop or the release came first, whatever the refusal says
            // (row M10). Read here, on its own task, as it is refused — not
            // once its caller has the answer, when a release that came after
            // a refusal for its own reason would take that reason's place
            // (`m10_a_release_after_a_turn_running_refusal_keeps_turn_running`).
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

    /// `new_submission` is false for a retry of a submission the agent already
    /// had. One found already settled then says nothing new, so neither its
    /// reply nor its sign-in outcome is reported as if it had just happened.
    pub(in crate::application::service) async fn watch_receipt(
        &self,
        conversation: &ConversationId,
        live: Arc<LiveConversation>,
        receipt: QueueAdmission,
        new_submission: bool,
    ) -> bool {
        let id = receipt.id().as_str().to_owned();
        let mut completion = Box::pin(receipt.wait());
        // Inspect the actual SDK receipt, not a second admission ledger. A retry
        // can already be settled; dropping this wait never cancels SDK work.
        if let Some(_result) = completion.as_mut().now_or_never() {
            self.turns_ended(conversation);
            let snapshot = live.agent.session_manager().snapshot().await;
            if new_submission {
                self.report_sign_in(live.opened_agent, snapshot.as_ref(), &id);
            }
            let reply = completed_reply(snapshot.as_ref(), &id).filter(|_| new_submission);
            // Decided once whoever submitted it lets the conversation go.
            let service = self.clone();
            let settled_in = conversation.clone();
            let settled = live.clone();
            tokio::spawn(async move { service.after_settle(&settled_in, settled).await });
            // Let go of the agent before waiting for the summary lock: a
            // summary is not a reason to keep a stopped agent's history
            // leased (`a_reply_waiting_to_be_summarized_does_not_keep_a_deleted_history_leased`).
            drop(live);
            if let Some(reply) = reply {
                self.summarize_reply(conversation, &reply).await;
            }
            self.surface_after_screen_turn(conversation, &id).await;
            return true;
        }
        if !live.watched.lock().await.insert(id.clone()) {
            return false;
        }
        let service = self.clone();
        let conversation = conversation.clone();
        tokio::spawn(async move {
            let _result = completion.await;
            // The SDK receipt follows final settlement, unlike invocation hooks.
            // Wake reports before summaries or resumption can wait on other work.
            service.turns_ended(&conversation);
            let snapshot = live.agent.session_manager().snapshot().await;
            service.report_sign_in(live.opened_agent, snapshot.as_ref(), &id);
            let reply = completed_reply(snapshot.as_ref(), &id);
            live.watched.lock().await.remove(&id);
            // As above: the agent is let go of before the summary lock is
            // waited for, so a watcher cannot hold a stopped agent's history
            // leased past a delete's wait for it.
            service.after_settle(&conversation, live).await;
            if let Some(reply) = reply {
                service.summarize_reply(&conversation, &reply).await;
            }
            service.surface_after_screen_turn(&conversation, &id).await;
        });
        false
    }
}
