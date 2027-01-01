use super::super::{
    conversation_session, ConversationCaller, ConversationError, ConversationService,
};
use crate::application::error_code;
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionOutcome, InvocationStage, SchedulingCause},
    tools::ToolStatus,
};
use nessa_agent_ports::agent_execution::{
    executions::ExecutionUpdate,
    sessions::{
        CommittedEvent, CommittedEventCursor, CommittedEventData, CommittedEventReader, EventRead,
        EventReadError, EventStart, SessionChange, StorageError,
    },
};
use nessa_conversation_core::ConversationId;
use serde::Serialize;

#[derive(Debug)]
pub enum ConversationEventError {
    Conversation(ConversationError),
    Events(EventReadError),
    Gap,
}

pub fn event_error_code(error: &ConversationEventError) -> &'static str {
    match error {
        ConversationEventError::Conversation(error) => error_code(error).as_str(),
        ConversationEventError::Events(error) => match error {
            EventReadError::Unsupported => "events_unsupported",
            EventReadError::NotFound => "session_not_found",
            EventReadError::InvalidCursor => "event_cursor_invalid",
            EventReadError::IdentityChanged => "event_history_changed",
            EventReadError::HistoryPruned => "event_history_pruned",
            EventReadError::Capacity => "subscription_capacity",
            EventReadError::ItemTooLarge => "event_too_large",
            EventReadError::Closed => "event_source_closed",
            EventReadError::Storage(StorageError::Corrupt(_)) => "event_history_gap",
            EventReadError::Storage(_) => "unavailable",
        },
        ConversationEventError::Gap => "event_history_gap",
    }
}

pub struct EventProgress {
    previous: Option<CommittedEventCursor>,
}
impl EventProgress {
    pub fn new(start: &EventStart) -> Self {
        Self {
            previous: match start {
                EventStart::After(cursor) => Some(cursor.clone()),
                _ => None,
            },
        }
    }

    pub fn accept(&mut self, read: &EventRead) -> Result<(), EventReadError> {
        let (first, next, page) = match read {
            EventRead::Preparing => return Ok(()),
            EventRead::Page(page) => (page.events()[0].cursor(), page.next(), true),
            EventRead::Idle(cursor) => (cursor, cursor, false),
        };
        if let Some(previous) = &self.previous {
            let location = |cursor: &CommittedEventCursor| {
                (
                    cursor.position(),
                    cursor.change_index().is_none(),
                    cursor.change_index().unwrap_or(0),
                )
            };
            if first.session() != previous.session()
                || first.incarnation() != previous.incarnation()
                || location(first) < location(previous)
                || (page && location(first) == location(previous))
            {
                return Err(EventReadError::InvalidCursor);
            }
        }
        self.previous = Some(next.clone());
        Ok(())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadEvent {
    pub id: String,
    pub cursor: String,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<&'static str>,
}

impl ConversationService {
    pub async fn authorize_read(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        self.check_view_access(id, caller).await
    }

    pub async fn open_events(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        start: EventStart,
    ) -> Result<Box<dyn CommittedEventReader>, ConversationEventError> {
        let _admission = self
            .admit()
            .await
            .map_err(|error| ConversationEventError::Conversation(error.into()))?;
        self.authorize_read(&id, &caller)
            .await
            .map_err(ConversationEventError::Conversation)?;
        self.prepare_restored_history(&id)
            .await
            .map_err(ConversationEventError::Conversation)?;
        self.inner
            .storage
            .events(conversation_session(&id), start)
            .await
            .map_err(ConversationEventError::Events)
    }
}

pub fn project_events(
    id: &ConversationId,
    events: &[CommittedEvent],
) -> Result<Vec<ThreadEvent>, ConversationEventError> {
    for event in events {
        validate_event_cursor(id, event.cursor())?;
    }
    events
        .iter()
        .filter_map(|event| {
            let change = match event.data() {
                CommittedEventData::Change(change) => change,
                CommittedEventData::Gap(_) => return Some(Err(ConversationEventError::Gap)),
            };
            let mut projected = ThreadEvent {
                id: event.cursor().encode(),
                cursor: event.cursor().encode(),
                kind: "state.changed",
                execution_id: None,
                tool_id: None,
                name: None,
                status: None,
                outcome: None,
            };
            match change {
                SessionChange::InputAccepted(record) => {
                    projected.kind = "turn.accepted";
                    projected.execution_id = Some(record.request.execution_id.as_str().to_owned());
                    projected.status = Some("accepted");
                }
                SessionChange::SchedulingTransition {
                    execution_id,
                    event,
                } => {
                    projected.execution_id = Some(execution_id.as_str().to_owned());
                    projected.status = Some(match event.stage {
                        InvocationStage::Queued => "queued",
                        InvocationStage::Running => "running",
                        InvocationStage::Injected => "injected",
                        InvocationStage::Settled => "settled",
                        InvocationStage::Cancelled
                            if event.cause == SchedulingCause::NotResumed
                                && matches!(
                                    event.before,
                                    Some(InvocationStage::Settled | InvocationStage::Cancelled)
                                ) =>
                        {
                            "not_resumed"
                        }
                        InvocationStage::Cancelled => "cancelled",
                    });
                    if event.stage == InvocationStage::Running {
                        projected.kind = "turn.started";
                    }
                }
                SessionChange::LocalSettlement {
                    execution_id,
                    before,
                    after,
                    ..
                } => {
                    projected.kind = if before.is_none() {
                        "turn.ended"
                    } else {
                        "state.changed"
                    };
                    projected.status = Some(if before.is_none() {
                        "settled"
                    } else {
                        "settlement_updated"
                    });
                    projected.execution_id = Some(execution_id.as_str().to_owned());
                    projected.outcome = Some(match after {
                        Ok(ExecutionOutcome::Completed) => "completed",
                        Ok(ExecutionOutcome::OutputLimit) => "output_limit",
                        Ok(ExecutionOutcome::RequestLimit) => "request_limit",
                        Ok(ExecutionOutcome::Refused) => "refused",
                        Ok(ExecutionOutcome::Cancelled) => "cancelled",
                        Err(_) => "failed",
                    });
                }
                SessionChange::ProviderObservation(event) => {
                    projected.execution_id = Some(event.execution_id().as_str().to_owned());
                    match event.update() {
                        ExecutionUpdate::Tool(tool) => {
                            projected.kind = "tool.updated";
                            projected.tool_id = Some(tool.id().as_str().to_owned());
                            projected.name = tool.mcp_tool().map(|tool| tool.tool().to_owned());
                            projected.status = tool.status().map(|status| match status {
                                ToolStatus::Pending => "pending",
                                ToolStatus::Running => "running",
                                ToolStatus::Completed => "completed",
                                ToolStatus::Failed => "failed",
                            });
                        }
                        ExecutionUpdate::PermissionRequested { .. } => {
                            projected.status = Some("waiting_permission")
                        }
                        ExecutionUpdate::PermissionAnswered { .. } => {
                            projected.status = Some("permission_answered")
                        }
                        ExecutionUpdate::PermissionCancelled(_) => {
                            projected.status = Some("permission_cancelled")
                        }
                        ExecutionUpdate::ReviewDeclined(_) => {
                            projected.status = Some("permission_declined")
                        }
                        ExecutionUpdate::DeadlineAnswered { .. } => {
                            projected.status = Some("permission_deadline_answered")
                        }
                        ExecutionUpdate::QuestionAsked { .. } => {
                            projected.status = Some("waiting_question")
                        }
                        ExecutionUpdate::QuestionClosed { .. }
                        | ExecutionUpdate::QuestionAnswered { .. } => {
                            projected.status = Some("question_closed")
                        }
                        ExecutionUpdate::Finished(_)
                        | ExecutionUpdate::Message(_)
                        | ExecutionUpdate::Plan(_)
                        | ExecutionUpdate::SubagentTool { .. } => return None,
                    }
                }
                SessionChange::Opened { .. } => projected.status = Some("opened"),
                SessionChange::StopAsked { execution_id, .. } => {
                    projected.execution_id = Some(execution_id.as_str().to_owned());
                    projected.status = Some("stop_requested");
                }
                _ => return None,
            }
            Some(Ok(projected))
        })
        .collect()
}

pub fn validate_event_cursor(
    id: &ConversationId,
    cursor: &CommittedEventCursor,
) -> Result<(), ConversationEventError> {
    if cursor.session() != &conversation_session(id) {
        return Err(ConversationEventError::Events(
            EventReadError::IdentityChanged,
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/conversation/event_read.rs"]
mod tests;
