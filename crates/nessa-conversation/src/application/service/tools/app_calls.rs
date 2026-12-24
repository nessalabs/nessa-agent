//! An MCP App's calls (#348): `mcpApps.callTool`, `mcpApps.getResource` and
//! `mcpApps.release`, through the conversation's own MCP sessions; and its
//! messages and model context (#390): `mcpApps.sendMessage`, submitted as the
//! person's turn written by the app, and `mcpApps.setModelContext`, held for
//! the next message admitted while the conversation is idle. The policy is
//! Cedar's, asked through `McpAppPorts::policy` (`app_call_policy`); the
//! other rules are `mcp_servers::domain::app_call`'s and the SDK's; this is
//! their flow —
//! every step audited before its effect is reported, a destructive call and
//! every message held on a review the person answers, and each refusal one
//! protocol code (`docs/design/mcp-app-calls.md`).
//!
//! Each call runs on a task of its own, so that a caller going away cannot
//! leave a step unrecorded: a call already sent finishes and is recorded, and
//! a review still waiting is withdrawn and recorded as withdrawn. Nothing is
//! opened or issued for a mount released or a conversation ended: the
//! conversation's [`AppReviews`](super::super::app_reviews::AppReviews) lock
//! decides it.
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
use crate::mcp_servers::domain::{
    admit_listed_call, known_app, listed_tool, AppCallAdmission, AppFacts, AppRefusal,
    ResourceTicketDigest, MAX_APP_RESULT_BYTES,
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
use nessa_projection::bound_view;
use nessa_session_view::view::{
    ConversationQuestionEntry, ConversationReviewEntry, ConversationView,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fmt, sync::Arc};
use tokio::sync::{oneshot, OwnedSemaphorePermit};
use uuid::Uuid;

/// The most MCP App calls running at once, across every caller. Past it a
/// call is refused `temporarily_unavailable` before anything is asked.
pub const MAX_APP_CALLS: usize = 32;
/// The most a resource's URI, CSP and domain may take, encoded: what a
/// `mcpApps.getResource` answer carries besides fixed-size fields, with room
/// left for those within one socket message.
pub const MAX_RESOURCE_META_BYTES: usize = 48 * 1024;

/// An app's `mcpApps.callTool`.
#[derive(Clone, Debug)]
pub struct McpAppCall {
    pub app: McpAppRef,
    pub server: String,
    pub tool: String,
    /// One JSON object, encoded; `None` is none.
    pub arguments_json: Option<String>,
}

/// An app's `mcpApps.getResource`.
#[derive(Clone, Debug)]
pub struct McpAppRead {
    pub app: McpAppRef,
    pub server: String,
    pub uri: String,
}

/// An app's `mcpApps.sendMessage` (`ui/message`): text for its conversation, as
/// the person.
#[derive(Clone, Debug)]
pub struct McpAppMessage {
    pub app: McpAppRef,
    pub server: String,
    pub text: String,
}

/// An app's `mcpApps.setModelContext` (`ui/update-model-context`): what it
/// gives the model now. Neither part is no context: what it held is cleared.
#[derive(Clone, Debug)]
pub struct McpAppContextUpdate {
    pub app: McpAppRef,
    pub server: String,
    pub text: Option<String>,
    /// One JSON object, encoded.
    pub structured_content_json: Option<String>,
}

/// A resource read for an app: what its bytes are, and the ticket that
/// redeems them once.
#[derive(Clone)]
pub struct McpAppResource {
    pub uri: String,
    pub size: usize,
    /// Lowercase hex SHA-256 of the bytes.
    pub sha256: String,
    /// A secret: never logged, and left out of `Debug`.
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

    /// The apps the person always allows ("Always allow this app"), by
    /// server; `None` when this gateway runs no MCP apps.
    pub fn trusted_apps(&self) -> Option<Vec<String>> {
        self.inner
            .tools
            .mcp_apps
            .as_ref()
            .map(|ports| ports.trusted.trusted())
    }

    /// Stop always allowing `server`'s app: its next message is asked about
    /// again. `Ok(false)` when it was not always allowed, or this gateway
    /// runs no MCP apps. The change is recorded, as `caller`'s, before it is
    /// made and once it is; an applied change whose record fails answers
    /// [`ConversationError::Audit`].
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

    /// Call `call.tool` on the app's own server, as the conversation's own
    /// session: the server's `CallToolResult`, re-encoded. A destructive
    /// tool waits for the person's answer to a review first.
    pub async fn call_app_tool(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        call: McpAppCall,
    ) -> Result<String, ConversationError> {
        let running = self.app_call_permit()?;
        // Dropped with this future: the caller went.
        let (_present, gone) = oneshot::channel::<()>();
        let service = self.clone();
        nessa_telemetry::spawn(async move {
            let _running = running;
            service.app_tool_call(id, caller, call, gone).await
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
    }

    /// Read the app resource `read.uri` of the app's own server, and hold
    /// its bytes behind a ticket.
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

    /// Send `message.text` into the conversation as the person's turn,
    /// written by the app: the identity of the turn it became. Each message
    /// waits for the person to allow it, unless it is a retry of a turn the
    /// agent has already; one while a turn runs or input waits is refused
    /// `turn_running`.
    pub async fn send_app_message(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        message: McpAppMessage,
    ) -> Result<String, ConversationError> {
        let running = self.app_call_permit()?;
        // Dropped with this future: the caller went.
        let (_present, gone) = oneshot::channel::<()>();
        let service = self.clone();
        nessa_telemetry::spawn(async move {
            let _running = running;
            service.app_message(id, caller, message, gone).await
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
    }

    /// Hold what the app gives the model now, in place of what it gave
    /// before, until the next message admitted while the conversation is
    /// idle carries it; or clear it.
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

    /// The caller tore the mount `app` down: withdraw its open reviews
    /// (their calls answer `mcp_cancelled`), let go of what was held for it,
    /// and open or issue nothing for it again — each recorded as the
    /// caller's. Idempotent; it never opens the conversation. Its context
    /// still held is dropped, and the drop reported as the caller's
    /// ([`AppReviews::release_app`]); the release answers its own result, not
    /// the drop's record, which the drop recorder writes or logs
    /// (`c14_a_release_whose_drop_cannot_be_recorded_completes`).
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
        // The conversation's apps, open or not: a release before the
        // conversation is open, or while it opens, is kept all the same.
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

    /// Whether the conversation `id`, live now, has the turn `execution`
    /// already. Nothing is opened to answer it; a conversation not live
    /// answers no, and its message is asked about. (The app's call may have
    /// opened the conversation already, as #348's calls do; M10 holds only
    /// that a message admitted in one opening is not sent into another.)
    async fn holds_turn(&self, id: &ConversationId, execution: &str) -> bool {
        let slot = self.inner.conversations.lock().await.get(id).cloned();
        let Some(Ok(live)) = slot.as_ref().and_then(|slot| slot.value.get()) else {
            return false;
        };
        live.agent
            .session_manager()
            .snapshot()
            .await
            .is_some_and(|snapshot| {
                snapshot
                    .invocations
                    .iter()
                    .any(|record| record.request.execution_id.as_str() == execution)
            })
    }

    /// The conversation `id`'s apps, kept for it until it is deleted. They
    /// report each context they drop to the drop recorder; with no MCP
    /// servers there is no app to hold one, and a drop is only logged.
    pub(in crate::application::service) fn apps_of(&self, id: &ConversationId) -> Arc<AppReviews> {
        self.inner.records.with(id, |kept| {
            kept.apps
                .get_or_insert_with(|| {
                    let dropped = self.inner.tools.mcp_apps.as_ref().map_or_else(
                        || Arc::new(NoAppsToDrop) as _,
                        |ports| ports.dropped.clone(),
                    );
                    Arc::new(AppReviews::new(
                        dropped,
                        self.inner.live_changes.publisher(id),
                    ))
                })
                .clone()
        })
    }

    /// `by` deleted the conversation `id`, and its agent's stop was tried:
    /// its apps take no more work, ever, and keep nothing. Kept as that —
    /// made so if it had none in this run — not removed, so that a release
    /// or an opening racing the delete finds them deleted, and cannot build
    /// them afresh. Reviews still open, tickets still held, and contexts
    /// still held end as `by`.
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

    /// `by` ended `live`'s conversation: withdraw its apps' reviews, let go
    /// of what was held for them, drop the contexts they still hold, and
    /// open or issue nothing for them again. Idempotent. Every drop is
    /// reported before this returns ([`AppReviews::end`]): a caller that
    /// then awaits a stop cannot lose one, however that await ends.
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

    /// One of the [`MAX_APP_CALLS`], for a call's task to hold until it ends.
    fn app_call_permit(&self) -> Result<OwnedSemaphorePermit, ConversationError> {
        self.inner
            .tools
            .app_calls
            .clone()
            .try_acquire_owned()
            .map_err(|_| ConversationError::Unavailable)
    }

    /// Wait, up to `budget`, for every app call's task to end, so that each
    /// has recorded its last step: whether they all did.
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
                // What the person is shown is what is sent: the arguments as
                // parsed, encoded once — a duplicate key or a number past
                // what JSON numbers keep is shown as it will be sent.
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
                // Allowed: the tool must still be what the person allowed.
                match admitted(&ports, &session, facts.as_ref(), &call, arguments_text) {
                    Ok(AppCallAdmission::Approve) => {}
                    Ok(AppCallAdmission::Send) => {
                        return Err(step.refuse(McpAppError::ToolNotForApp).await)
                    }
                    Err(error) => return Err(step.refuse(error).await),
                }
            }
        }
        // Checked once more just before it is handed to the session: the
        // mount released or the opening ended since it was admitted, and it
        // is not sent. One that lands after this finds it sent — it may wait
        // for room in the session's queue first — but never to a later
        // opening's session, which is chosen before that wait.
        if opening.admit(&call.app).is_err() {
            return Err(step.refuse_by_system(McpAppError::Cancelled).await);
        }
        let answer = ports
            .apps
            .call_tool(&session, &call.server, &call.tool, arguments)
            .await;
        let (outcome, answer) = match answer {
            // Too busy to take it: nothing was sent.
            Err(McpAppFailure::Busy) => return Err(step.refuse(McpAppError::Busy).await),
            Err(failure) => {
                let error = McpAppError::from(failure);
                (McpAppOutcome::Failed(error.code()), Err(error))
            }
            Ok(value) => {
                let text = value.to_string();
                // Measured as the wire carries it: one JSON string, every
                // quote and backslash in it escaped again.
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

    /// Ask the person, and wait for their answer: `Ok` once they allowed it.
    /// "Always allow this app" keeps the app's server trusted first, and
    /// that choice and whether it was kept are on record (`AppTrusted`).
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
                // Asked for and never shown: on record as what ended it.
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
                // The caller went. Withdraw it, then take how it actually
                // ended: an answer that came first is what it ended with.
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
        // The conversation's own rules for what a message says, asked here
        // so that the app is told on record before anyone is asked: blank,
        // or past the input bound (rows M3, M4).
        if blank_text(&message.text) {
            return Err(step.refuse_as(ConversationError::InvalidInput).await);
        }
        if self.inner.limits.past_input_bound(&message.text) {
            return Err(step.refuse(McpAppError::RequestTooLarge).await);
        }
        let Ok(sender) = app_source(&message.app, tool) else {
            return Err(step.refuse_as(ConversationError::InvalidInput).await);
        };
        // The same request again is the same turn: one the agent has already
        // is the agent's to settle, and nobody is asked again to send it — a
        // denial now could not take it back
        // (`m6_m17_the_same_request_again_is_the_same_turn_and_nobody_is_asked_again`).
        let execution_id = message_execution(&id, &message.app, &caller.action_id);
        if opening.admit(&message.app).is_err() {
            return Err(step.refuse_by_system(McpAppError::Cancelled).await);
        }
        // One request at a time: while the same one is in review or being
        // sent, it is not asked about twice
        // (`m6b_the_same_request_while_it_is_in_flight_is_refused`). Free again
        // however this call ends.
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
        // A message goes unasked when the policy says so: the conversation
        // runs with full access, or the person always allows this app
        // (`apps.cedar`, `app.sendUnreviewed`).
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
            // Otherwise every message asks
            // (`m7_every_message_asks_and_allowing_one_allows_no_other`).
            // What the person is shown is what is sent
            // (`m7_m8_m12_a_message_asks_and_allowed_lands_as_the_persons_turn_written_by_the_app`).
            let shown = serde_json::json!({ "text": message.text }).to_string();
            let asked = Asked {
                ask: ReviewAsk::SendMessage,
                app: &message.app,
                server: &message.server,
                tool: sender.tool().tool(),
                shown: &shown,
            };
            // A choice to always allow the app that could not be kept still
            // sends the one message allowed.
            self.approved(&opening, &step, asked, &mut gone).await?;
        }
        // Checked once more under the conversation's submission lock, just
        // before it is enqueued (`submit_as`): a close or a delete that took
        // the lock first, a release, another opening, or the gateway stopping
        // refuses it there.
        let submitted = self
            .submit_as(
                id,
                caller,
                execution_id.clone(),
                SubmittedMessage {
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
            // Released, ended, deleted, reopened, or the gateway retiring,
            // before the agent was asked to take it: by that other command,
            // so the system's; nothing was sent (row M10). An opening that
            // failed is not one of these: it is the conversation's refusal
            // (M13), whatever it answers.
            SubmitFailure::Retired
            | SubmitFailure::NotAsked(
                ConversationError::McpApp(McpAppError::Cancelled) | ConversationError::Deleted,
            ) => return Err(step.refuse_by_system(McpAppError::Cancelled).await),
            _ => {}
        }
        // A task that failed is nobody's command: the system's.
        let by =
            matches!(failure, SubmitFailure::TaskFailed { .. }).then_some(McpAppInitiator::System);
        let reach = failure.reach();
        let error = failure.into_error();
        match reach {
            // Refused, or failed, before the agent was asked, or refused by
            // it: nothing reached it, and the answer says why (row M13).
            Reach::NotTaken => Err(step.ended(not_sent(&error), by, error).await),
            // Whether the agent has it is not known: it could not say, or the
            // submission's own task failed once it was asked. Said so, not
            // guessed (row M15).
            Reach::Unknown => Err(step.ended(unresolved(&error), by, error).await),
            // The agent has it; what failed is its evidence, which the record
            // and the answer say — unless its own record cannot be written
            // either, when the answer is that, and the evidence's failure is
            // kept in the log rather than lost (row M14).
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
        // Held as given: the context itself is the one judge of what may be
        // held — one JSON object, within its bound, something at all.
        let structured = update.structured_content_json;
        let Ok(source) = app_source(&update.app, tool) else {
            return Err(step.refuse_as(ConversationError::InvalidInput).await);
        };
        // `None`: neither part, so what the mount held is cleared.
        let context = match AppModelContext::new(source, step.call_id(), update.text, structured) {
            Ok(context) => context,
            Err(ExecutionError::ValueTooLong { .. }) => {
                return Err(step.refuse(McpAppError::RequestTooLarge).await)
            }
            Err(_) => return Err(step.refuse_as(ConversationError::InvalidInput).await),
        };
        // One update of the conversation at a time, from its room to its
        // hold: so the order they are recorded in is the order they are held
        // in, and nothing takes the room this one was given
        // (`c8_two_updates_at_once_are_recorded_in_the_order_they_are_held`).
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
        // On record before it is held: a context nobody can account for
        // never reaches the model, and one that could not be recorded
        // changes nothing (`c16_an_update_that_cannot_be_recorded_changes_nothing`).
        step.record(phase, None).await?;
        // A release or an end since came after it, and it is not held: that
        // is on record too, as the other command's
        // (`c17_a_release_between_the_record_and_the_hold_holds_nothing`).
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
        // Just before it is handed to the session, once more: see
        // `app_tool_call`.
        if opening.admit(&read.app).is_err() {
            return Err(step.refuse_by_system(McpAppError::Cancelled).await);
        }
        let resource = match ports.apps.read_resource(&session, &read.server, &uri).await {
            Ok(resource) => resource,
            // Too busy to take it: nothing was sent.
            Err(McpAppFailure::Busy) => return Err(step.refuse(McpAppError::Busy).await),
            Err(failure) => {
                let error = McpAppError::from(failure);
                return Err(step.fail(ConversationError::McpApp(error)).await);
            }
        };
        // What the answer carries of the resource besides its ticket — its
        // URI, CSP and domain — must leave room in the response for the rest.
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
        // Held pending, under the lock the mount's release and the
        // conversation's end take; the ticket's ends are recorded against
        // this call.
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
            // The mount released or the opening ended while it was read: by
            // that other command, so the system's.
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
            // Pending, so never handed out, and never ended on record either:
            // an end with no issue behind it is no history.
            ports.tickets.discard(&ticket);
            return Err(error);
        }
        if let Err((cause, by)) = ports.tickets.activate(&ticket) {
            // Let go of while its issue was being recorded: its end is this
            // call's to record, after its issue.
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

    /// The opening of the conversation an app's call is in — opened, if it
    /// was not — what its view says of the app, and the ports the call goes
    /// through. The call keeps only its conversation's apps and the opening's
    /// epoch, never the live agent: a call that runs a minute must not hold
    /// the conversation's history, and so its reopening or its deletion,
    /// that long. Admission is held only this long too: a call can wait
    /// minutes on its review, and must not hold a shutdown back for it.
    async fn app_opening(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        app: &McpAppRef,
    ) -> Result<(Opening, Option<AppFacts>, McpAppPorts), ConversationError> {
        let (opening, facts, ports) = self.app_in_conversation(id, caller, app).await?;
        Ok((opening, facts.map(|(facts, _)| facts), ports))
    }

    /// [`Self::app_opening`], with the MCP tool the app's tool call was to,
    /// for what speaks in the conversation as the app.
    async fn app_in_conversation(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        app: &McpAppRef,
    ) -> Result<(Opening, Option<(AppFacts, McpTool)>, McpAppPorts), ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let live = self.resolve(id, caller).await?;
        // No MCP servers: no tool call has a UI, so there is no app.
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

    /// What the conversation's view says of the tool call `app` names as
    /// itself: its MCP server, and whether its tool declared a UI; and the
    /// MCP tool it was to.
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

/// What a review asks the person, and what it shows them.
struct Asked<'a> {
    ask: ReviewAsk,
    app: &'a McpAppRef,
    server: &'a str,
    tool: &'a str,
    shown: &'a str,
}

/// Where a gateway with no MCP servers reports a context's drop: it has no
/// app to hold one, so a drop is a fault, logged.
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

/// What an app call keeps of the conversation it is in: its apps, and the
/// opening it was admitted in.
struct Opening {
    apps: Arc<AppReviews>,
    epoch: u64,
    /// The conversation's committed approval mode, as the wire names it;
    /// `None` before one is committed.
    approval_mode: Option<&'static str>,
}
impl Opening {
    /// Whether `app` may still be admitted, opened for or issued to in this
    /// opening.
    fn admit(&self, app: &McpAppRef) -> Result<(), ReviewRefusal> {
        self.apps.admit(self.epoch, app)
    }
}

/// The app `app` names, as the conversation's transcript keeps it: its tool
/// call, and the MCP tool that call was to.
fn app_source(app: &McpAppRef, tool: McpTool) -> Result<McpAppSource, ExecutionError> {
    McpAppSource::new(
        ExecutionId::new(app.execution_id.as_str())?,
        ToolCallId::new(app.tool_id.as_str())?,
        tool,
    )
}

/// The turn an app's message from the mount `app` becomes, for its request
/// `request_id` in conversation `id`: the same request again is the same
/// turn, and no two mounts' or conversations' requests share one. A digest,
/// length-prefixed, so no two inputs spell the same one.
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

/// The policy's answer for `call` as the session lists its tool now.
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

/// Whether `app` is an app at all, and the policy lets it reach `server`:
/// all a resource read, a message or a model context needs, and the first
/// of what a tool call does.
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

/// A person, by an explicit command of theirs.
pub(in crate::application::service) fn person(by: &ReviewAnswerer) -> McpAppInitiator {
    McpAppInitiator::Person {
        principal_id: by.principal_id.clone(),
        surface_id: by.surface_id.clone(),
        request_id: by.request_id.clone(),
    }
}

/// One app call's audit: what every step of it shares.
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

    /// The gateway's identity for this one call, which its records carry.
    fn call_id(&self) -> &str {
        &self.record.call_id
    }

    /// The app, on behalf of its caller.
    fn app_initiator(&self) -> McpAppInitiator {
        let McpAppAuditRecord { initiator, .. } = &self.record;
        initiator.clone()
    }

    /// Record `phase`, taken by `initiator` — the app, when `None`.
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

    /// Refuse the call as `error`, on record: the refusal, or the audit's own
    /// failure when the refusal could not be recorded.
    async fn refuse(&self, error: McpAppError) -> ConversationError {
        self.refuse_as(ConversationError::McpApp(error)).await
    }

    /// Refuse the call as `error`, on record under the code the wire answers
    /// it with ([`error_code`], the one mapping), so the record and the answer
    /// cannot name two codes.
    async fn refuse_as(&self, error: ConversationError) -> ConversationError {
        self.ended(McpAppAuditPhase::Refused(error_code(&error)), None, error)
            .await
    }

    /// Refuse the call as `error`, on record as the system's: the release or
    /// end that refuses it came first, from another command.
    async fn refuse_by_system(&self, error: McpAppError) -> ConversationError {
        let error = ConversationError::McpApp(error);
        self.ended(
            McpAppAuditPhase::Refused(error_code(&error)),
            Some(McpAppInitiator::System),
            error,
        )
        .await
    }

    /// End the call after it reached the server, as `error`, on record under
    /// the code the wire answers it with ([`error_code`]).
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

/// The view, bounded, listing every review waiting on a person: the
/// agent's own (`agent`, as its live invocation holds them), then the open
/// app reviews (`apps`), each oldest first; and every question the agent
/// waits on (`questions`), listed and read the same way.
///
/// - **Every one is listed.** An entry is small and of fixed size, and room
///   for the most a view lists is kept out of its budget
///   (`MAX_INTERACTION_LIST_BYTES`): the view gives up its transcript, tool calls
///   and queue before any entry, and never gives one up. What each review
///   shows is read with `reviews.read`.
/// - **The revision.** Replaced by a digest of it and every key listed, so
///   any change in which reviews wait changes it. The digest is no longer
///   than the revision it replaces — the view needs no room for it — and,
///   all hex, never equal to a revision listing none.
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
        // Apart from the reviews, so moving a key between the lists is a
        // change too.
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

/// Lowercase hex SHA-256 of `bytes`.
fn hex(bytes: &[u8]) -> String {
    Sha256Digest::from_bytes(Sha256::digest(bytes).into()).to_hex()
}

#[cfg(test)]
#[path = "../../../../tests/conversation/app_calls.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/conversation/app_messages.rs"]
mod message_tests;
