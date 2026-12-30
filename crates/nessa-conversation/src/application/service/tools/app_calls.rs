use super::super::super::app_reviews::{
    new_review_id, AppReviews, ContextRefusal, ReviewAnswerer, ReviewAsk, ReviewEnd, ReviewRefusal,
    APP_REVIEW_DEADLINE,
};
use super::super::super::mcp_apps::{
    ContextDrop, DroppedContexts, HeldResource, McpAppAsk, McpAppAuditPhase, McpAppAuditRecord,
    McpAppError, McpAppFailure, McpAppInitiator, McpAppOutcome, McpAppPorts, McpAppRef,
    McpAppWithdrawal, TicketRefusal,
};
use super::super::super::session_key::conversation_session;
use super::super::super::SubmittedMessage;
use super::super::{
    blank_text, ConversationCaller, ConversationError, ConversationService, LiveConversation,
    Reach, SubmissionMode, SubmitFailure, Writer,
};
use crate::application::load_conversation;
use crate::application::{
    admit_app_question, error_code, message_skips_review, AppQuestion, UnreviewedMessage,
};
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    prompts::{AppModelContext, McpAppSource},
    sessions::SessionId,
    tools::{McpTool, ToolCallId},
    ExecutionError,
};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_domain::mcp_apps::{UiCsp, UiPermissions, UiResourceUri};
use nessa_conversation_core::ConversationId;
use nessa_mcp_servers::domain::{
    admit_listed_call, known_app, listed_tool, AppCallAdmission, AppFacts, AppRefusal,
    ResourceTicketDigest, MAX_APP_RESULT_BYTES,
};
use nessa_projection::bound_view;
use nessa_session_view::view::{
    ConversationQuestionEntry, ConversationReviewEntry, ConversationView,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fmt, sync::Arc};
use tokio::sync::{oneshot, OwnedSemaphorePermit};
use uuid::Uuid;

pub const MAX_APP_CALLS: usize = 32;
pub const MAX_RESOURCE_META_BYTES: usize = 48 * 1024;

#[derive(Clone, Debug)]
pub struct McpAppCall {
    pub app: McpAppRef,
    pub server: String,
    pub tool: String,
    pub arguments_json: Option<String>,
}

#[derive(Clone, Debug)]
pub struct McpAppRead {
    pub app: McpAppRef,
    pub server: String,
    pub uri: String,
}

#[derive(Clone, Debug)]
pub struct McpAppMessage {
    pub app: McpAppRef,
    pub server: String,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct McpAppContextUpdate {
    pub app: McpAppRef,
    pub server: String,
    pub text: Option<String>,
    pub structured_content_json: Option<String>,
}

#[derive(Clone)]
pub struct McpAppResource {
    pub uri: String,
    pub size: usize,
    pub sha256: String,
    pub ticket: String,
    pub csp: UiCsp,
    pub permissions: UiPermissions,
    pub domain: Option<String>,
    pub prefers_border: Option<bool>,
}
impl fmt::Debug for McpAppResource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McpAppResource")
            .field("uri", &self.uri)
            .field("size", &self.size)
            .field("sha256", &self.sha256)
            .field("ticket", &"<redacted>")
            .field("csp", &self.csp)
            .field("permissions", &self.permissions)
            .field("domain", &self.domain)
            .field("prefers_border", &self.prefers_border)
            .finish()
    }
}

impl ConversationService {
    pub(in crate::application::service) fn app_calls_running(&self) -> usize {
        MAX_APP_CALLS.saturating_sub(self.inner.tools.app_calls.available_permits())
    }

    pub fn trusted_apps(&self) -> Option<Vec<String>> {
        self.inner
            .tools
            .mcp_apps
            .as_ref()
            .map(|ports| ports.trusted.trusted())
    }

    pub async fn untrust_app(
        &self,
        caller: &ConversationCaller,
        server: &str,
    ) -> Result<bool, ConversationError> {
        let Some(ports) = self.inner.tools.mcp_apps.as_ref() else {
            return Ok(false);
        };
        let operation = uuid::Uuid::new_v4().to_string();
        let record = |outcome| super::super::super::SettingsAuditRecord {
            operation_id: operation.clone(),
            caller: caller.clone(),
            change: super::super::super::SettingsChange::AppUntrust {
                server: server.to_owned(),
            },
            outcome,
        };
        self.record_setting(record(super::super::super::SettingsOutcome::Requested))
            .await?;
        match ports.trusted.untrust(server) {
            Ok(changed) => {
                self.record_setting(record(super::super::super::SettingsOutcome::Applied {
                    changed,
                    coordinator: None,
                }))
                .await?;
                if changed {
                    tracing::info!(server, "the person no longer always allows this app");
                }
                Ok(changed)
            }
            Err(_) => {
                if self
                    .record_setting(record(super::super::super::SettingsOutcome::Failed))
                    .await
                    .is_err()
                {
                    tracing::warn!(server, "a failed app revoke was not recorded");
                }
                Err(ConversationError::Unavailable)
            }
        }
    }

    pub async fn call_app_tool(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        call: McpAppCall,
    ) -> Result<String, ConversationError> {
        let running = self.app_call_permit()?;
        let (_present, gone) = oneshot::channel::<()>();
        let service = self.clone();
        nessa_telemetry::spawn(async move {
            let _running = running;
            service.app_tool_call(id, caller, call, gone).await
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
    }

    pub async fn read_app_resource(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        read: McpAppRead,
    ) -> Result<McpAppResource, ConversationError> {
        let running = self.app_call_permit()?;
        let service = self.clone();
        nessa_telemetry::spawn(async move {
            let _running = running;
            service.app_resource_read(id, caller, read).await
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
    }

    pub async fn send_app_message(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        message: McpAppMessage,
    ) -> Result<String, ConversationError> {
        let running = self.app_call_permit()?;
        let (_present, gone) = oneshot::channel::<()>();
        let service = self.clone();
        nessa_telemetry::spawn(async move {
            let _running = running;
            service.app_message(id, caller, message, gone).await
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
    }

    pub async fn update_app_model_context(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        update: McpAppContextUpdate,
    ) -> Result<(), ConversationError> {
        let running = self.app_call_permit()?;
        let service = self.clone();
        nessa_telemetry::spawn(async move {
            let _running = running;
            service.app_model_context(id, caller, update).await
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
    }

    pub async fn release_app(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        app: McpAppRef,
    ) -> Result<(), ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, &caller)?;
        let by = person(&super::super::answerer(&caller));
        let tickets = self
            .inner
            .tools
            .mcp_apps
            .as_ref()
            .map(|ports| &ports.tickets);
        self.apps_of(&id).release_app(&app, &by, || {
            if let Some(tickets) = tickets {
                tickets.release_app(&id, &app, &by);
            }
        });
        Ok(())
    }

    async fn holds_turn(&self, id: &ConversationId, execution: &str) -> bool {
        let slot = self.inner.conversations.lock().await.get(id).cloned();
        let Some(Ok(live)) = slot.as_ref().and_then(|slot| slot.value.get()) else {
            return false;
        };
        live.agent
            .session()
            .snapshot()
            .await
            .is_some_and(|snapshot| {
                snapshot
                    .invocations
                    .iter()
                    .any(|record| record.request.execution_id.as_str() == execution)
            })
    }

    pub(in crate::application::service) fn apps_of(&self, id: &ConversationId) -> Arc<AppReviews> {
        self.inner.records.with(id, |kept| {
            kept.apps
                .get_or_insert_with(|| {
                    let dropped = self.inner.tools.mcp_apps.as_ref().map_or_else(
                        || Arc::new(NoAppsToDrop) as _,
                        |ports| ports.dropped.clone(),
                    );
                    let shown = self.inner.live_changes.publisher(id);
                    let every = self.inner.app_reviews_changed.clone();
                    let changed = Arc::new(move || {
                        shown();
                        every.send_replace(());
                    });
                    Arc::new(AppReviews::new(dropped, changed))
                })
                .clone()
        })
    }

    pub(in crate::application::service) fn close_apps_for_good(
        &self,
        id: &ConversationId,
        by: &McpAppInitiator,
    ) {
        self.apps_of(id).delete(by, || {
            if let Some(ports) = &self.inner.tools.mcp_apps {
                ports.tickets.release_conversation(id, by);
            }
        });
    }

    pub(in crate::application::service) fn end_apps(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        by: &McpAppInitiator,
    ) {
        live.app_reviews.end(live.app_epoch, by, || {
            if let Some(ports) = &self.inner.tools.mcp_apps {
                ports.tickets.release_conversation(id, by);
            }
        });
    }

    fn app_call_permit(&self) -> Result<OwnedSemaphorePermit, ConversationError> {
        self.inner
            .tools
            .app_calls
            .clone()
            .try_acquire_owned()
            .map_err(|_| ConversationError::Unavailable)
    }

    pub(in crate::application::service) async fn app_calls_finished(
        &self,
        budget: std::time::Duration,
    ) -> bool {
        let all = u32::try_from(MAX_APP_CALLS).expect("a small bound");
        nessa_timer::clock::timeout(budget, self.inner.tools.app_calls.acquire_many(all))
            .await
            .is_ok_and(|permits| permits.is_ok())
    }

    async fn app_tool_call(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        call: McpAppCall,
        mut gone: oneshot::Receiver<()>,
    ) -> Result<String, ConversationError> {
        let (opening, facts, ports) = self.app_opening(&id, &caller, &call.app).await?;
        let session = conversation_session(&id);
        let step = Step::new(
            &ports,
            &id,
            &caller,
            &call.app,
            McpAppAsk::CallTool {
                server: call.server.clone(),
                tool: call.tool.clone(),
            },
        );
        let arguments_text = call.arguments_json.as_deref();
        let admission = match admitted(&ports, &session, facts.as_ref(), &call, arguments_text) {
            Ok(admission) => admission,
            Err(error) => return Err(step.refuse(error).await),
        };
        if opening.admit(&call.app).is_err() {
            return Err(step.refuse_by_system(McpAppError::Cancelled).await);
        }
        let arguments = match arguments_text.map(serde_json::from_str::<Value>) {
            None => None,
            Some(Ok(value @ Value::Object(_))) => Some(value),
            Some(_) => return Err(step.refuse_as(ConversationError::InvalidInput).await),
        };
        match admission {
            AppCallAdmission::Send => step.record(McpAppAuditPhase::Admitted, None).await?,
            AppCallAdmission::Approve => {
                let shown = arguments
                    .as_ref()
                    .map_or_else(|| "{}".to_owned(), Value::to_string);
                let asked = Asked {
                    ask: ReviewAsk::RunTool,
                    app: &call.app,
                    server: &call.server,
                    tool: &call.tool,
                    shown: &shown,
                };
                self.approved(&opening, &step, asked, &mut gone).await?;
                match admitted(&ports, &session, facts.as_ref(), &call, arguments_text) {
                    Ok(AppCallAdmission::Approve) => {}
                    Ok(AppCallAdmission::Send) => {
                        return Err(step.refuse(McpAppError::ToolNotForApp).await)
                    }
                    Err(error) => return Err(step.refuse(error).await),
                }
            }
        }
        if opening.admit(&call.app).is_err() {
            return Err(step.refuse_by_system(McpAppError::Cancelled).await);
        }
        let answer = ports
            .apps
            .call_tool(&session, &call.server, &call.tool, arguments)
            .await;
        let (outcome, answer) = match answer {
            Err(McpAppFailure::Busy) => return Err(step.refuse(McpAppError::Busy).await),
            Err(failure) => {
                let error = McpAppError::from(failure);
                (McpAppOutcome::Failed(error.code()), Err(error))
            }
            Ok(value) => {
                let text = value.to_string();
                let carried =
                    serde_json::to_string(&text).map_or(usize::MAX, |carried| carried.len());
                if carried > MAX_APP_RESULT_BYTES {
                    let error = McpAppError::ResultTooLarge;
                    (McpAppOutcome::Failed(error.code()), Err(error))
                } else {
                    let is_error = value.get("isError").and_then(Value::as_bool) == Some(true);
                    let bytes = text.len();
                    (McpAppOutcome::Answered { is_error, bytes }, Ok(text))
                }
            }
        };
        step.record(McpAppAuditPhase::Completed(outcome), None)
            .await?;
        answer.map_err(ConversationError::McpApp)
    }

    async fn approved(
        &self,
        opening: &Opening,
        step: &Step,
        asked: Asked<'_>,
        gone: &mut oneshot::Receiver<()>,
    ) -> Result<(), ConversationError> {
        let permission_id = new_review_id();
        if !super::super::super::app_reviews::fits(
            &permission_id,
            asked.ask,
            asked.app,
            asked.server,
            asked.tool,
            asked.shown,
        ) {
            return Err(step.refuse(McpAppError::RequestTooLarge).await);
        }
        step.record(
            McpAppAuditPhase::ApprovalRequested {
                permission_id: permission_id.clone(),
            },
            None,
        )
        .await?;
        let waiting = match opening.apps.open(
            opening.epoch,
            permission_id.clone(),
            asked.ask,
            asked.app,
            asked.server,
            asked.tool,
            asked.shown,
        ) {
            Ok(waiting) => waiting,
            Err(refusal) => {
                let (cause, error) = match refusal {
                    ReviewRefusal::Ended => (
                        McpAppWithdrawal::ConversationEnded,
                        ConversationError::McpApp(McpAppError::Cancelled),
                    ),
                    ReviewRefusal::Released => (
                        McpAppWithdrawal::AppTornDown,
                        ConversationError::McpApp(McpAppError::Cancelled),
                    ),
                    ReviewRefusal::Full | ReviewRefusal::TooLarge => (
                        McpAppWithdrawal::RequestCancelled,
                        ConversationError::Unavailable,
                    ),
                };
                step.record(
                    McpAppAuditPhase::Withdrawn {
                        permission_id,
                        cause,
                    },
                    Some(McpAppInitiator::System),
                )
                .await?;
                return Err(error);
            }
        };
        let ended = waiting.ended(APP_REVIEW_DEADLINE);
        tokio::pin!(ended);
        let end = tokio::select! {
            end = &mut ended => end,
            _ = &mut *gone => {
                opening.apps.withdraw(&permission_id);
                ended.await
            }
        };
        let trusted = match &end {
            ReviewEnd::AllowedForApp(by) => Some((person(by), permission_id.clone())),
            _ => None,
        };
        let (phase, initiator, error) = match end {
            ReviewEnd::Allowed(by) | ReviewEnd::AllowedForApp(by) => (
                McpAppAuditPhase::Approved { permission_id },
                person(&by),
                None,
            ),
            ReviewEnd::Denied(by) => (
                McpAppAuditPhase::Denied { permission_id },
                person(&by),
                Some(McpAppError::ApprovalDenied),
            ),
            ReviewEnd::Expired => (
                McpAppAuditPhase::Expired { permission_id },
                McpAppInitiator::System,
                Some(McpAppError::ApprovalExpired),
            ),
            ReviewEnd::Withdrawn { cause, by } => (
                McpAppAuditPhase::Withdrawn {
                    permission_id,
                    cause,
                },
                by.unwrap_or_else(|| step.app_initiator()),
                Some(McpAppError::Cancelled),
            ),
        };
        step.record(phase, Some(initiator)).await?;
        if let Some((by, permission_id)) = trusted {
            let kept = step.ports.trusted.trust(asked.server).is_ok();
            if !kept {
                tracing::error!(
                    server = asked.server,
                    "always allowing an app was not kept; its next message asks"
                );
            }
            step.record(
                McpAppAuditPhase::AppTrusted {
                    permission_id,
                    kept,
                },
                Some(by),
            )
            .await?;
        }
        error.map_or(Ok(()), |error| Err(ConversationError::McpApp(error)))
    }

    async fn app_message(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        message: McpAppMessage,
        mut gone: oneshot::Receiver<()>,
    ) -> Result<String, ConversationError> {
        let (opening, seen, ports) = self.app_in_conversation(&id, &caller, &message.app).await?;
        let step = Step::new(
            &ports,
            &id,
            &caller,
            &message.app,
            McpAppAsk::SendMessage {
                server: message.server.clone(),
            },
        );
        let app_server = match reached(
            &ports,
            seen.as_ref().map(|(facts, _)| facts),
            &message.server,
        ) {
            Ok(facts) => facts.server.clone(),
            Err(refusal) => return Err(step.refuse(refusal.into()).await),
        };
        let Some((_, tool)) = seen else {
            return Err(step.refuse(McpAppError::AppUnknown).await);
        };
        if blank_text(&message.text) {
            return Err(step.refuse_as(ConversationError::InvalidInput).await);
        }
        if self.inner.limits.past_input_bound(&message.text) {
            return Err(step.refuse(McpAppError::RequestTooLarge).await);
        }
        let Ok(sender) = app_source(&message.app, tool) else {
            return Err(step.refuse_as(ConversationError::InvalidInput).await);
        };
        let execution_id = message_execution(&id, &message.app, &caller.action_id);
        if opening.admit(&message.app).is_err() {
            return Err(step.refuse_by_system(McpAppError::Cancelled).await);
        }
        let Some(_in_flight) = opening.apps.start_message(&execution_id) else {
            let error = ConversationError::Unavailable;
            return Err(step
                .ended(
                    McpAppAuditPhase::Refused(error_code(&error)),
                    Some(McpAppInitiator::System),
                    error,
                )
                .await);
        };
        let unreviewed = opening.approval_mode.is_some_and(|approval_mode| {
            message_skips_review(
                ports.policy.as_ref(),
                &app_server,
                UnreviewedMessage {
                    server: &message.server,
                    approval_mode,
                    trusted_app: ports.trusted.trusts(&message.server),
                },
            )
        });
        if unreviewed || self.holds_turn(&id, &execution_id).await {
            step.record(McpAppAuditPhase::Admitted, None).await?;
        } else {
            let shown = serde_json::json!({ "text": message.text }).to_string();
            let asked = Asked {
                ask: ReviewAsk::SendMessage,
                app: &message.app,
                server: &message.server,
                tool: sender.tool().tool(),
                shown: &shown,
            };
            self.approved(&opening, &step, asked, &mut gone).await?;
        }
        let submitted = self
            .submit_as(
                id,
                caller,
                execution_id.clone(),
                SubmittedMessage {
                    person_words: Vec::new(),
                    expected_ask_id: None,
                    returns_ask: false,
                    follow_up_of: None,
                    expected_selection: None,
                    sent_from: None,
                    voice_grant_id: None,
                    uploads: Vec::new(),
                    text: message.text,
                    images: Vec::new(),
                    files: Vec::new(),
                    artifact: None,
                    press: None,
                },
                SubmissionMode::Queue,
                Writer::App {
                    sender,
                    apps: opening.apps.clone(),
                    epoch: opening.epoch,
                    mount: message.app.clone(),
                },
            )
            .await;
        let sent = |code| McpAppAuditPhase::MessageSent {
            execution_id: execution_id.clone(),
            code,
        };
        let not_sent = |error: &ConversationError| McpAppAuditPhase::MessageNotSent {
            execution_id: execution_id.clone(),
            code: error_code(error),
        };
        let unresolved = |error: &ConversationError| McpAppAuditPhase::MessageUnresolved {
            execution_id: execution_id.clone(),
            code: error_code(error),
        };
        let failure = match submitted {
            Ok(_) => {
                step.record(sent(None), None).await?;
                return Ok(execution_id);
            }
            Err(failure) => failure,
        };
        match failure {
            SubmitFailure::NotAsked(ConversationError::TurnRunning) => {
                return Err(step.refuse_as(ConversationError::TurnRunning).await)
            }
            SubmitFailure::Retired
            | SubmitFailure::NotAsked(
                ConversationError::McpApp(McpAppError::Cancelled) | ConversationError::Deleted,
            ) => return Err(step.refuse_by_system(McpAppError::Cancelled).await),
            _ => {}
        }
        let by =
            matches!(failure, SubmitFailure::TaskFailed { .. }).then_some(McpAppInitiator::System);
        let reach = failure.reach();
        let error = failure.into_error();
        match reach {
            Reach::NotTaken => Err(step.ended(not_sent(&error), by, error).await),
            Reach::Unknown => Err(step.ended(unresolved(&error), by, error).await),
            Reach::Taken => match step.record(sent(Some(error_code(&error))), by).await {
                Ok(()) => Err(error),
                Err(audit) => {
                    tracing::error!(
                        ?error,
                        "an app's message was taken without its evidence, and its own record could not be written"
                    );
                    Err(audit)
                }
            },
        }
    }

    async fn app_model_context(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        update: McpAppContextUpdate,
    ) -> Result<(), ConversationError> {
        let (opening, seen, ports) = self.app_in_conversation(&id, &caller, &update.app).await?;
        let step = Step::new(
            &ports,
            &id,
            &caller,
            &update.app,
            McpAppAsk::UpdateModelContext {
                server: update.server.clone(),
            },
        );
        if let Err(refusal) = reached(
            &ports,
            seen.as_ref().map(|(facts, _)| facts),
            &update.server,
        ) {
            return Err(step.refuse(refusal.into()).await);
        }
        let Some((_, tool)) = seen else {
            return Err(step.refuse(McpAppError::AppUnknown).await);
        };
        let structured = update.structured_content_json;
        let Ok(source) = app_source(&update.app, tool) else {
            return Err(step.refuse_as(ConversationError::InvalidInput).await);
        };
        let context = match AppModelContext::new(source, step.call_id(), update.text, structured) {
            Ok(context) => context,
            Err(ExecutionError::ValueTooLong { .. }) => {
                return Err(step.refuse(McpAppError::RequestTooLarge).await)
            }
            Err(_) => return Err(step.refuse_as(ConversationError::InvalidInput).await),
        };
        let _one = opening.apps.one_update().await;
        match opening
            .apps
            .room(opening.epoch, &update.app, context.is_some())
        {
            Ok(()) => {}
            Err(ContextRefusal::Full) => {
                return Err(step.refuse_as(ConversationError::Unavailable).await)
            }
            Err(ContextRefusal::Gone(_)) => {
                return Err(step.refuse_by_system(McpAppError::Cancelled).await)
            }
        }
        let phase = match &context {
            Some(context) => McpAppAuditPhase::ContextHeld {
                bytes: context.content_bytes(),
            },
            None => McpAppAuditPhase::ContextCleared,
        };
        step.record(phase, None).await?;
        if opening
            .apps
            .hold(opening.epoch, &update.app, context, &step.record)
            .is_err()
        {
            step.record(
                McpAppAuditPhase::ContextDropped {
                    cause: ContextDrop::NotHeld,
                },
                Some(McpAppInitiator::System),
            )
            .await?;
        }
        Ok(())
    }

    async fn app_resource_read(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        read: McpAppRead,
    ) -> Result<McpAppResource, ConversationError> {
        let (opening, facts, ports) = self.app_opening(&id, &caller, &read.app).await?;
        let session = conversation_session(&id);
        let step = Step::new(
            &ports,
            &id,
            &caller,
            &read.app,
            McpAppAsk::ReadResource {
                server: read.server.clone(),
                uri: read.uri.clone(),
            },
        );
        if let Err(refusal) = reached(&ports, facts.as_ref(), &read.server) {
            return Err(step.refuse(refusal.into()).await);
        }
        let Ok(uri) = UiResourceUri::new(read.uri.as_str()) else {
            return Err(step.refuse_as(ConversationError::InvalidInput).await);
        };
        if opening.admit(&read.app).is_err() {
            return Err(step.refuse_by_system(McpAppError::Cancelled).await);
        }
        step.record(McpAppAuditPhase::Admitted, None).await?;
        if opening.admit(&read.app).is_err() {
            return Err(step.refuse_by_system(McpAppError::Cancelled).await);
        }
        let resource = match ports.apps.read_resource(&session, &read.server, &uri).await {
            Ok(resource) => resource,
            Err(McpAppFailure::Busy) => return Err(step.refuse(McpAppError::Busy).await),
            Err(failure) => {
                let error = McpAppError::from(failure);
                return Err(step.fail(ConversationError::McpApp(error)).await);
            }
        };
        let carried = serde_json::to_vec(&serde_json::json!({
            "uri": uri.as_str(),
            "connect": resource.csp().connect_domains(),
            "resource": resource.csp().resource_domains(),
            "frame": resource.csp().frame_domains(),
            "baseUri": resource.csp().base_uri_domains(),
            "domain": resource.domain(),
        }))
        .map_or(usize::MAX, |carried| carried.len());
        if carried > MAX_RESOURCE_META_BYTES {
            let error = McpAppError::ResultTooLarge;
            return Err(step.fail(ConversationError::McpApp(error)).await);
        }
        let bytes: Arc<[u8]> = Arc::from(resource.html().as_bytes());
        let size = bytes.len();
        let sha256 = hex(&bytes);
        let held = HeldResource {
            record: step.record.clone(),
            bytes,
        };
        let ticket = match opening
            .apps
            .issue(opening.epoch, &read.app, || ports.tickets.issue(held))
        {
            Ok(Ok(ticket)) => ticket,
            Ok(Err(TicketRefusal::Capacity | TicketRefusal::Unavailable)) => {
                return Err(step.fail(ConversationError::Unavailable).await);
            }
            Err(_) => {
                let error = McpAppError::Cancelled;
                return Err(step
                    .ended(
                        McpAppAuditPhase::Completed(McpAppOutcome::Failed(error.code())),
                        Some(McpAppInitiator::System),
                        ConversationError::McpApp(error),
                    )
                    .await);
            }
        };
        let ticket_digest = ResourceTicketDigest::of(ticket.as_bytes()).to_hex();
        let recorded = async {
            step.record(
                McpAppAuditPhase::Completed(McpAppOutcome::Answered {
                    is_error: false,
                    bytes: size,
                }),
                None,
            )
            .await?;
            step.record(
                McpAppAuditPhase::TicketIssued {
                    ticket_digest: ticket_digest.clone(),
                    size,
                    sha256: sha256.clone(),
                },
                None,
            )
            .await
        };
        if let Err(error) = recorded.await {
            ports.tickets.discard(&ticket);
            return Err(error);
        }
        if let Err((cause, by)) = ports.tickets.activate(&ticket) {
            step.record(
                McpAppAuditPhase::TicketEnded {
                    ticket_digest,
                    cause,
                },
                Some(by),
            )
            .await?;
            return Err(ConversationError::McpApp(McpAppError::Cancelled));
        }
        Ok(McpAppResource {
            uri: uri.as_str().to_owned(),
            size,
            sha256,
            ticket,
            csp: resource.csp().clone(),
            permissions: resource.permissions(),
            domain: resource.domain().map(str::to_owned),
            prefers_border: resource.prefers_border(),
        })
    }

    async fn app_opening(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        app: &McpAppRef,
    ) -> Result<(Opening, Option<AppFacts>, McpAppPorts), ConversationError> {
        let (opening, facts, ports) = self.app_in_conversation(id, caller, app).await?;
        Ok((opening, facts.map(|(facts, _)| facts), ports))
    }

    async fn app_in_conversation(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        app: &McpAppRef,
    ) -> Result<(Opening, Option<(AppFacts, McpTool)>, McpAppPorts), ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let live = self.resolve(id, caller).await?;
        let ports = self
            .inner
            .tools
            .mcp_apps
            .clone()
            .ok_or(ConversationError::McpApp(McpAppError::AppUnknown))?;
        let facts = self.app_facts(&live, app, id).await;
        let approval_mode = live
            .projection
            .lock()
            .await
            .view()
            .selection
            .as_ref()
            .map(|selection| selection.approval_mode.as_str());
        let opening = Opening {
            apps: live.app_reviews.clone(),
            epoch: live.app_epoch,
            approval_mode,
        };
        Ok((opening, facts, ports))
    }

    async fn app_facts(
        &self,
        live: &LiveConversation,
        app: &McpAppRef,
        conversation: &ConversationId,
    ) -> Option<(AppFacts, McpTool)> {
        let projection = live.projection.lock().await;
        let tool =
            projection.view().tools.iter().find(|tool| {
                tool.execution_id == app.execution_id && tool.tool_id == app.tool_id
            })?;
        let mcp = tool.mcp.as_ref()?;
        let call = McpTool::new(mcp.server.as_str(), mcp.tool.as_str()).ok()?;
        let facts = AppFacts {
            server: mcp.server.clone(),
            has_ui: self
                .inner
                .tool_uis
                .resource_uri(conversation, &call)
                .is_some(),
        };
        Some((facts, call))
    }
}

struct Asked<'a> {
    ask: ReviewAsk,
    app: &'a McpAppRef,
    server: &'a str,
    tool: &'a str,
    shown: &'a str,
}

struct NoAppsToDrop;
impl DroppedContexts for NoAppsToDrop {
    fn context_dropped(&self, record: McpAppAuditRecord) {
        tracing::error!(
            conversation_id = %record.conversation_id,
            call_id = %record.call_id,
            "an MCP App context was dropped on a gateway with no MCP servers; nothing records it"
        );
    }
}

struct Opening {
    apps: Arc<AppReviews>,
    epoch: u64,
    approval_mode: Option<&'static str>,
}
impl Opening {
    fn admit(&self, app: &McpAppRef) -> Result<(), ReviewRefusal> {
        self.apps.admit(self.epoch, app)
    }
}

fn app_source(app: &McpAppRef, tool: McpTool) -> Result<McpAppSource, ExecutionError> {
    McpAppSource::new(
        ExecutionId::new(app.execution_id.as_str())?,
        ToolCallId::new(app.tool_id.as_str())?,
        tool,
    )
}

fn message_execution(id: &ConversationId, app: &McpAppRef, request_id: &str) -> String {
    let mut digest = Sha256::new();
    for part in [
        id.to_string().as_str(),
        app.execution_id.as_str(),
        app.tool_id.as_str(),
        app.instance_id.as_str(),
        request_id,
    ] {
        digest.update((part.len() as u64).to_be_bytes());
        digest.update(part.as_bytes());
    }
    format!("app-{}", &hex_of(digest)[..32])
}

fn admitted(
    ports: &McpAppPorts,
    session: &SessionId,
    facts: Option<&AppFacts>,
    call: &McpAppCall,
    arguments: Option<&str>,
) -> Result<AppCallAdmission, McpAppError> {
    let app = reached(ports, facts, &call.server)?;
    let listed = ports
        .apps
        .listed_tool(session, &call.server, &call.tool)
        .map_err(McpAppError::from)?;
    let tool = listed_tool(listed.as_ref())?;
    admit_app_question(
        ports.policy.as_ref(),
        &app.server,
        AppQuestion::CallTool {
            server: &call.server,
            tool: &call.tool,
            visible_to_app: tool.ui().visibility().app(),
        },
    )?;
    Ok(admit_listed_call(tool, arguments.map_or(0, str::len))?)
}

fn reached<'a>(
    ports: &McpAppPorts,
    app: Option<&'a AppFacts>,
    server: &str,
) -> Result<&'a AppFacts, AppRefusal> {
    let app = known_app(app)?;
    admit_app_question(
        ports.policy.as_ref(),
        &app.server,
        AppQuestion::Reach { server },
    )?;
    Ok(app)
}

pub(in crate::application::service) fn person(by: &ReviewAnswerer) -> McpAppInitiator {
    McpAppInitiator::Person {
        principal_id: by.principal_id.clone(),
        surface_id: by.surface_id.clone(),
        request_id: by.request_id.clone(),
    }
}

struct Step {
    ports: McpAppPorts,
    record: McpAppAuditRecord,
}
impl Step {
    fn new(
        ports: &McpAppPorts,
        id: &ConversationId,
        caller: &ConversationCaller,
        app: &McpAppRef,
        ask: McpAppAsk,
    ) -> Self {
        Self {
            ports: ports.clone(),
            record: McpAppAuditRecord {
                conversation_id: id.clone(),
                organization_id: caller.organization_id.clone(),
                call_id: Uuid::new_v4().to_string(),
                request_id: caller.action_id.clone(),
                app: app.clone(),
                ask,
                initiator: McpAppInitiator::App {
                    principal_id: caller.principal_id.clone(),
                    surface_id: caller.surface_id.clone(),
                },
                phase: McpAppAuditPhase::Admitted,
            },
        }
    }

    fn call_id(&self) -> &str {
        &self.record.call_id
    }

    fn app_initiator(&self) -> McpAppInitiator {
        let McpAppAuditRecord { initiator, .. } = &self.record;
        initiator.clone()
    }

    async fn record(
        &self,
        phase: McpAppAuditPhase,
        initiator: Option<McpAppInitiator>,
    ) -> Result<(), ConversationError> {
        let mut record = self.record.clone();
        record.phase = phase;
        if let Some(initiator) = initiator {
            record.initiator = initiator;
        }
        self.ports.audit.record(record).await
    }

    async fn refuse(&self, error: McpAppError) -> ConversationError {
        self.refuse_as(ConversationError::McpApp(error)).await
    }

    async fn refuse_as(&self, error: ConversationError) -> ConversationError {
        self.ended(McpAppAuditPhase::Refused(error_code(&error)), None, error)
            .await
    }

    async fn refuse_by_system(&self, error: McpAppError) -> ConversationError {
        let error = ConversationError::McpApp(error);
        self.ended(
            McpAppAuditPhase::Refused(error_code(&error)),
            Some(McpAppInitiator::System),
            error,
        )
        .await
    }

    async fn fail(&self, error: ConversationError) -> ConversationError {
        self.ended(
            McpAppAuditPhase::Completed(McpAppOutcome::Failed(error_code(&error))),
            None,
            error,
        )
        .await
    }

    async fn ended(
        &self,
        phase: McpAppAuditPhase,
        initiator: Option<McpAppInitiator>,
        error: ConversationError,
    ) -> ConversationError {
        match self.record(phase, initiator).await {
            Ok(()) => error,
            Err(audit) => audit,
        }
    }
}

impl From<AppRefusal> for McpAppError {
    fn from(refusal: AppRefusal) -> Self {
        match refusal {
            AppRefusal::AppUnknown => Self::AppUnknown,
            AppRefusal::ServerMismatch => Self::ServerMismatch,
            AppRefusal::ToolNotForApp => Self::ToolNotForApp,
            AppRefusal::RequestTooLarge => Self::RequestTooLarge,
        }
    }
}

pub(in crate::application::service) fn with_reviews(
    mut view: ConversationView,
    agent: Vec<ConversationReviewEntry>,
    apps: Vec<ConversationReviewEntry>,
    questions: Vec<ConversationQuestionEntry>,
) -> ConversationView {
    view.permissions = agent;
    view.permissions.extend(apps);
    view.questions = questions;
    if !view.permissions.is_empty() || !view.questions.is_empty() {
        let mut digest = Sha256::new();
        digest.update((view.revision.len() as u64).to_be_bytes());
        digest.update(view.revision.as_bytes());
        for entry in &view.permissions {
            digest.update(entry.review.as_bytes());
        }
        digest.update(b"/");
        for entry in &view.questions {
            digest.update(entry.question.as_bytes());
        }
        let digits = view.revision.len().clamp(16, 64);
        view.revision = hex_of(digest)[..digits].to_owned();
    }
    bound_view(view)
}

fn hex_of(digest: Sha256) -> String {
    Sha256Digest::from_bytes(digest.finalize().into()).to_hex()
}

fn hex(bytes: &[u8]) -> String {
    Sha256Digest::from_bytes(Sha256::digest(bytes).into()).to_hex()
}

#[cfg(test)]
#[path = "../../../../tests/conversation/app_calls.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/conversation/app_messages.rs"]
mod message_tests;
