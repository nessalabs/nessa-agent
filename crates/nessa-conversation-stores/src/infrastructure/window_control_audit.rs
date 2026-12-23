//! Durable evidence of each window change an agent or a person's CLI asked
//! for, in `<namespace>/conversations/audit/window-control`: one private JSON
//! file per record, named by its operation and step, written once and
//! synced, as the settings audit beside it is.
use super::evidence_record::told_id;
use super::mode_audit::write_telling;
use crate::application::{
    ConversationError, ConversationFuture, WindowControlAudit, WindowControlAuditRecord,
    WindowControlOutcome, WindowControlVia,
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::create_directory;
use nessa_telemetry::Fact;
use nessa_workspace_windows::WindowAction;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

pub struct DurableWindowControlAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableWindowControlAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

/// The action as kept: its name and what it names.
pub fn action(action: &WindowAction) -> Value {
    let mut value = json!({ "kind": action.name() });
    match action {
        WindowAction::Show { open, .. } => value["open"] = json!(open),
        WindowAction::PanelTab(widget) => {
            value["widget"] = json!({ "plugin": widget.plugin(), "id": widget.id() });
        }
        WindowAction::View(view) => value["view"] = json!(view.name()),
        WindowAction::Open {
            conversation,
            place,
        } => {
            value["conversationId"] = json!(conversation.to_string());
            value["place"] = json!(place.name());
        }
        WindowAction::Focus(conversation) | WindowAction::Close(conversation) => {
            value["conversationId"] = json!(conversation.to_string());
        }
    }
    value
}

/// The record as kept, without its id and observation time.
pub fn stored(record: &WindowControlAuditRecord) -> Value {
    let (step, outcome) = match &record.outcome {
        WindowControlOutcome::Requested => ("requested", Value::Null),
        WindowControlOutcome::Applied { revision } => (
            "outcome",
            json!({ "outcome": "applied", "revision": revision }),
        ),
        WindowControlOutcome::Unchanged { revision } => (
            "outcome",
            json!({ "outcome": "unchanged", "revision": revision }),
        ),
        WindowControlOutcome::Refused { code } => {
            ("outcome", json!({ "outcome": "refused", "code": code }))
        }
        WindowControlOutcome::Unconfirmed { code } => {
            ("outcome", json!({ "outcome": "unconfirmed", "code": code }))
        }
    };
    let via = match &record.via {
        WindowControlVia::Agent {
            source,
            execution,
            call,
        } => json!({
            "kind": "agent_tool",
            "conversationId": source.to_string(),
            "executionId": execution,
            "call": call,
        }),
        WindowControlVia::Session => json!({ "kind": "session" }),
        WindowControlVia::App { acts_for } => {
            json!({ "kind": "app", "actsFor": acts_for.as_str() })
        }
    };
    json!({
        "kind": "window_control",
        "operationId": record.operation_id,
        "phase": step,
        "windowId": record.window_id,
        "action": action(&record.action),
        "severity": match record.action.severity() {
            nessa_workspace_windows::WindowActionSeverity::Arrange => "arrange",
            nessa_workspace_windows::WindowActionSeverity::Destructive => "destructive",
        },
        "policies": record.policies,
        "outcome": outcome,
        "via": via,
        "initiator": {
            "organizationId": record.caller.organization_id.as_str(),
            "principalId": record.caller.principal_id.as_str(),
            "surfaceId": record.caller.surface_id,
        },
        "correlationId": record.caller.action_id,
    })
}

impl WindowControlAudit for DurableWindowControlAudit {
    fn record(&self, record: WindowControlAuditRecord) -> ConversationFuture<'_, ()> {
        let step = match record.outcome {
            WindowControlOutcome::Requested => "requested",
            _ => "outcome",
        };
        let id = format!("window-control-{}-{step}", record.operation_id);
        let mut value = stored(&record);
        value["recordId"] = json!(id);
        value["observedAtMs"] = json!(self.clock.unix_milliseconds());
        let fact = fact(&record);
        Box::pin(write_telling(self.directory.clone(), id, value, fact))
    }
}

fn fact(record: &WindowControlAuditRecord) -> Fact {
    let (name, failure) = match &record.outcome {
        WindowControlOutcome::Requested => ("window.change_requested", None),
        WindowControlOutcome::Applied { .. } => ("window.changed", None),
        WindowControlOutcome::Unchanged { .. } => ("window.unchanged", None),
        WindowControlOutcome::Refused { code } => ("window.change_refused", Some(code)),
        WindowControlOutcome::Unconfirmed { code } => ("window.change_unconfirmed", Some(code)),
    };
    let fact = Fact::new(name).word("act", record.action.name());
    let fact = match &record.via {
        WindowControlVia::Agent {
            source, execution, ..
        } => fact
            .word("by", "agent")
            .id("conversation", &source.to_string())
            .id("turn", &told_id(execution)),
        WindowControlVia::Session => fact.word("by", "session"),
        WindowControlVia::App { .. } => fact.word("by", "app"),
    };
    fact.id_some("failure", failure.map(String::as_str))
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/window_control_audit.rs"]
mod tests;
