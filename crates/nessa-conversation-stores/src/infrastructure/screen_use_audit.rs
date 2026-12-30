use super::evidence_record::told_id;
use super::mode_audit::write_telling;
use crate::application::{
    ConversationError, ConversationFuture, ScreenClickRecord, ScreenUseAudit, ScreenUseAuditRecord,
    ScreenUseOutcome,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::create_directory;
use nessa_telemetry::Fact;
use nessa_workspace_windows::ClickBy;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

pub struct DurableScreenUseAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableScreenUseAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

fn told(outcome: &ScreenUseOutcome) -> (&'static str, &'static str, Option<&str>) {
    match outcome {
        ScreenUseOutcome::Requested => ("requested", "requested", None),
        ScreenUseOutcome::Done => ("outcome", "done", None),
        ScreenUseOutcome::Refused { code } => ("outcome", "refused", Some(code)),
        ScreenUseOutcome::Unconfirmed { code } => ("outcome", "unconfirmed", Some(code)),
    }
}

fn clicked(click: &ScreenClickRecord) -> Value {
    let found = click.found.as_ref().map(|found| {
        json!({
            "name": found.name,
            "kind": found.kind.as_str(),
            "by": found.by.map(ClickBy::as_str),
        })
    });
    json!({
        "name": click.name,
        "reason": click.reason,
        "kind": click.kind.as_str(),
        "found": found,
    })
}

impl ScreenUseAudit for DurableScreenUseAudit {
    fn record(&self, record: ScreenUseAuditRecord) -> ConversationFuture<'_, ()> {
        let (phase, outcome, code) = told(&record.outcome);
        let id = format!("screen-use-{}-{phase}", record.operation_id);
        let value: Value = json!({
            "kind": "screen_use",
            "recordId": id,
            "observedAtMs": self.clock.unix_milliseconds(),
            "operationId": record.operation_id,
            "phase": phase,
            "app": record.app,
            "action": record.action,
            "letters": record.letters,
            "click": record.click.as_ref().map(clicked),
            "outcome": outcome,
            "code": code,
            "via": {
                "kind": "agent_tool",
                "conversationId": record.source.to_string(),
                "executionId": record.execution,
                "call": record.call,
            },
            "initiator": {
                "organizationId": record.caller.organization_id.as_str(),
                "principalId": record.caller.principal_id.as_str(),
                "surfaceId": record.caller.surface_id,
            },
            "correlationId": record.caller.action_id,
        });
        let fact = Fact::new("screen.used")
            .word("act", record.action)
            .word("came", outcome)
            .id("conversation", &record.source.to_string())
            .id("turn", &told_id(&record.execution))
            .id_some("failure", code);
        Box::pin(write_telling(self.directory.clone(), id, value, fact))
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/screen_use_audit.rs"]
mod tests;
