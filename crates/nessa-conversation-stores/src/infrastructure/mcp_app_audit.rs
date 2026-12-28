use super::evidence_record::told_id;
use crate::application::{
    ContextDrop, ConversationError, ConversationFuture, McpAppAsk, McpAppAudit, McpAppAuditPhase,
    McpAppAuditRecord, McpAppInitiator, McpAppOutcome, McpAppWithdrawal, TicketEnd,
};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_RECORD_BYTES: usize = 65_536;

const MAY_DIFFER_BETWEEN_WRITERS: &str = "observedAtMs";

pub struct DurableMcpAppAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableMcpAppAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

impl McpAppAudit for DurableMcpAppAudit {
    fn record(&self, record: McpAppAuditRecord) -> ConversationFuture<'_, ()> {
        let fact = fact(&record);
        let phase = phase(&record.phase);
        let kind = phase["kind"].clone();
        let identity = json!([
            record.conversation_id.to_string(),
            record.app.execution_id,
            record.app.tool_id,
            record.app.instance_id,
            record.call_id,
            kind,
        ]);
        let id = format!("mcp-app-{}", digest_of(identity.to_string().as_bytes()));
        let value = json!({
            "recordId": id,
            "kind": "mcp_app_call",
            "target": {
                "conversationId": record.conversation_id.to_string(),
                "organizationId": record.organization_id.as_str(),
                "app": {
                    "executionId": record.app.execution_id,
                    "toolId": record.app.tool_id,
                    "instanceId": record.app.instance_id,
                },
                "ask": ask(&record.ask),
            },
            "callId": record.call_id,
            "requestId": record.request_id,
            "phase": phase,
            "initiator": initiator(&record.initiator),
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        let directory = self.directory.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || {
                if write(&directory, &id, &value)? {
                    Run::here().raise(fact);
                }
                Ok(())
            })
            .await
            .map_err(|_| ConversationError::Audit)?
        })
    }
}

fn fact(record: &McpAppAuditRecord) -> Fact {
    let failed = |name, code: &SessionErrorCode| Fact::new(name).word("failure", code.as_str());
    let turn = |fact: Fact, execution: &str| fact.id("turn", &told_id(execution));
    let fact = match &record.phase {
        McpAppAuditPhase::Refused(code) => failed("app_call.refused", code),
        McpAppAuditPhase::Admitted => Fact::new("app_call.admitted"),
        McpAppAuditPhase::ApprovalRequested { .. } => Fact::new("app_call.person_asked"),
        McpAppAuditPhase::Approved { .. } => Fact::new("app_call.approved"),
        McpAppAuditPhase::AppTrusted { kept: true, .. } => Fact::new("app_call.app_trusted"),
        McpAppAuditPhase::AppTrusted { kept: false, .. } => {
            Fact::new("app_call.app_trust_not_kept")
        }
        McpAppAuditPhase::Denied { .. } => Fact::new("app_call.denied"),
        McpAppAuditPhase::Expired { .. } => Fact::new("app_call.nobody_answered"),
        McpAppAuditPhase::Withdrawn { cause, .. } => {
            Fact::new("app_call.withdrawn").word("cause", withdrawal(*cause))
        }
        McpAppAuditPhase::Completed(McpAppOutcome::Answered { is_error, .. }) => {
            Fact::new("app_call.answered").word("outcome", if *is_error { "error" } else { "ok" })
        }
        McpAppAuditPhase::Completed(McpAppOutcome::Failed(code)) => failed("app_call.failed", code),
        McpAppAuditPhase::TicketIssued { .. } => Fact::new("app_call.resource_ready"),
        McpAppAuditPhase::TicketRedeemed { .. } => Fact::new("app_call.resource_fetched"),
        McpAppAuditPhase::TicketEnded { cause, .. } => {
            Fact::new("app_call.resource_let_go").word("cause", ticket_end(*cause))
        }
        McpAppAuditPhase::MessageSent { execution_id, code } => {
            let sent = turn(Fact::new("app_call.message_sent"), execution_id);
            match code {
                Some(code) => sent.word("failure", code.as_str()),
                None => sent,
            }
        }
        McpAppAuditPhase::MessageNotSent { execution_id, code } => {
            turn(failed("app_call.message_not_sent", code), execution_id)
        }
        McpAppAuditPhase::MessageUnresolved { execution_id, code } => {
            turn(failed("app_call.message_unconfirmed", code), execution_id)
        }
        McpAppAuditPhase::ContextHeld { .. } => Fact::new("app_call.context_held"),
        McpAppAuditPhase::ContextCleared => Fact::new("app_call.context_cleared"),
        McpAppAuditPhase::ContextDropped { cause } => {
            Fact::new("app_call.context_dropped").word("cause", context_drop(*cause))
        }
    };
    let act = match &record.ask {
        McpAppAsk::CallTool { .. } => "call_tool",
        McpAppAsk::ReadResource { .. } => "read_resource",
        McpAppAsk::SendMessage { .. } => "send_message",
        McpAppAsk::UpdateModelContext { .. } => "update_model_context",
    };
    fact.word("act", act)
        .id("conversation", &record.conversation_id.to_string())
        .id("call", &told_id(&record.call_id))
}

fn write(directory: &Path, id: &str, value: &Value) -> Result<bool, ConversationError> {
    let bytes = serde_json::to_vec(value).map_err(|_| ConversationError::Audit)?;
    if bytes.len() + 1 > MAX_RECORD_BYTES {
        tracing::error!(record = %id, "an MCP App record is larger than any this stores");
        return Err(ConversationError::Audit);
    }
    let destination = directory.join(format!("{id}.json"));
    if let Stored::Agrees = stored_evidence(&destination, value, id)? {
        sync_directory(directory).map_err(audit("sync a directory"))?;
        return Ok(false);
    }
    let mut file = PrivateTempFile::new_in(directory).map_err(audit("open a record"))?;
    file.as_file_mut()
        .write_all(&bytes)
        .and_then(|_| file.as_file_mut().write_all(b"\n"))
        .and_then(|_| file.as_file().sync_all())
        .map_err(audit("write a record"))?;
    if let Err(error) = file.publish(&destination) {
        if error.kind() != ErrorKind::AlreadyExists {
            tracing::error!(record = %id, %error, "could not publish an MCP App record");
            return Err(ConversationError::Audit);
        }
        return match stored_evidence(&destination, value, id)? {
            Stored::Agrees => {
                sync_directory(directory).map_err(audit("sync a directory"))?;
                Ok(false)
            }
            Stored::Absent => {
                tracing::error!(record = %id, "an MCP App record published first is gone");
                Err(ConversationError::Audit)
            }
        };
    }
    sync_directory(directory).map_err(audit("sync a directory"))?;
    Ok(true)
}

fn audit(doing: &'static str) -> impl Fn(io::Error) -> ConversationError {
    move |error| {
        tracing::error!(%error, "could not {doing} for MCP App evidence");
        ConversationError::Audit
    }
}

enum Stored {
    Absent,
    Agrees,
}

fn stored_evidence(
    destination: &Path,
    value: &Value,
    id: &str,
) -> Result<Stored, ConversationError> {
    let mut file = match open(destination, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Stored::Absent),
        Err(error) => {
            tracing::error!(record = %id, %error, "could not read stored MCP App evidence");
            return Err(ConversationError::Audit);
        }
    };
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(MAX_RECORD_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(audit("read a record"))?;
    if bytes.len() > MAX_RECORD_BYTES {
        tracing::error!(record = %id, "a stored MCP App record is larger than any this writes");
        return Err(ConversationError::Audit);
    }
    let stored: Value = serde_json::from_slice(&bytes).map_err(|_| ConversationError::Audit)?;
    if comparable(stored) != comparable(value.clone()) {
        tracing::error!(record = %id, "stored MCP App evidence contradicts this step");
        return Err(ConversationError::Audit);
    }
    Ok(Stored::Agrees)
}

fn comparable(mut value: Value) -> Value {
    let _ = value
        .as_object_mut()
        .and_then(|object| object.remove(MAY_DIFFER_BETWEEN_WRITERS));
    value
}

fn digest_of(bytes: &[u8]) -> String {
    Sha256Digest::from_bytes(Sha256::digest(bytes).into()).to_hex()
}

fn ask(ask: &McpAppAsk) -> Value {
    match ask {
        McpAppAsk::CallTool { server, tool } => {
            json!({"kind": "call_tool", "server": server, "tool": tool})
        }
        McpAppAsk::ReadResource { server, uri } => {
            json!({"kind": "read_resource", "server": server, "uri": uri})
        }
        McpAppAsk::SendMessage { server } => json!({"kind": "send_message", "server": server}),
        McpAppAsk::UpdateModelContext { server } => {
            json!({"kind": "update_model_context", "server": server})
        }
    }
}

fn initiator(initiator: &McpAppInitiator) -> Value {
    match initiator {
        McpAppInitiator::App {
            principal_id,
            surface_id,
        } => json!({
            "kind": "app",
            "onBehalfOf": {"principalId": principal_id.as_str(), "surfaceId": surface_id},
        }),
        McpAppInitiator::Person {
            principal_id,
            surface_id,
            request_id,
        } => json!({
            "kind": "person",
            "principalId": principal_id.as_str(),
            "surfaceId": surface_id,
            "requestId": request_id,
        }),
        McpAppInitiator::System => json!({"kind": "system"}),
    }
}

fn phase(phase: &McpAppAuditPhase) -> Value {
    match phase {
        McpAppAuditPhase::Refused(code) => json!({"kind": "refused", "code": code.as_str()}),
        McpAppAuditPhase::Admitted => json!({"kind": "admitted"}),
        McpAppAuditPhase::ApprovalRequested { permission_id } => {
            json!({"kind": "approval_requested", "permissionId": permission_id})
        }
        McpAppAuditPhase::Approved { permission_id } => {
            json!({"kind": "approved", "permissionId": permission_id})
        }
        McpAppAuditPhase::AppTrusted {
            permission_id,
            kept,
        } => json!({"kind": "app_trusted", "permissionId": permission_id, "kept": kept}),
        McpAppAuditPhase::Denied { permission_id } => {
            json!({"kind": "denied", "permissionId": permission_id})
        }
        McpAppAuditPhase::Expired { permission_id } => {
            json!({"kind": "expired", "permissionId": permission_id})
        }
        McpAppAuditPhase::Withdrawn {
            permission_id,
            cause,
        } => json!({
            "kind": "withdrawn",
            "permissionId": permission_id,
            "cause": withdrawal(*cause),
        }),
        McpAppAuditPhase::Completed(outcome) => json!({
            "kind": "completed",
            "outcome": match outcome {
                McpAppOutcome::Answered { is_error, bytes } => {
                    json!({"kind": "answered", "isError": is_error, "bytes": bytes})
                }
                McpAppOutcome::Failed(code) => json!({"kind": "failed", "code": code.as_str()}),
            },
        }),
        McpAppAuditPhase::TicketIssued {
            ticket_digest,
            size,
            sha256,
        } => json!({
            "kind": "ticket_issued",
            "ticketDigest": ticket_digest,
            "size": size,
            "sha256": sha256,
        }),
        McpAppAuditPhase::TicketRedeemed { ticket_digest } => {
            json!({"kind": "ticket_redeemed", "ticketDigest": ticket_digest})
        }
        McpAppAuditPhase::TicketEnded {
            ticket_digest,
            cause,
        } => json!({
            "kind": "ticket_ended",
            "ticketDigest": ticket_digest,
            "cause": ticket_end(*cause),
        }),
        McpAppAuditPhase::MessageSent { execution_id, code } => {
            let mut sent = json!({"kind": "message_sent", "executionId": execution_id});
            if let Some(code) = code {
                sent["code"] = json!(code.as_str());
            }
            sent
        }
        McpAppAuditPhase::MessageNotSent { execution_id, code } => json!({
            "kind": "message_not_sent",
            "executionId": execution_id,
            "code": code.as_str(),
        }),
        McpAppAuditPhase::MessageUnresolved { execution_id, code } => json!({
            "kind": "message_unresolved",
            "executionId": execution_id,
            "code": code.as_str(),
        }),
        McpAppAuditPhase::ContextHeld { bytes } => {
            json!({"kind": "context_held", "bytes": bytes})
        }
        McpAppAuditPhase::ContextCleared => json!({"kind": "context_cleared"}),
        McpAppAuditPhase::ContextDropped { cause } => {
            json!({"kind": "context_dropped", "cause": context_drop(*cause)})
        }
    }
}

fn context_drop(cause: ContextDrop) -> &'static str {
    match cause {
        ContextDrop::Released => "released",
        ContextDrop::ConversationEnded => "conversation_ended",
        ContextDrop::NotHeld => "not_held",
        ContextDrop::NotSent => "not_sent",
    }
}

fn ticket_end(cause: TicketEnd) -> &'static str {
    match cause {
        TicketEnd::Expired => "expired",
        TicketEnd::AppReleased => "app_released",
        TicketEnd::ConversationEnded => "conversation_ended",
    }
}

fn withdrawal(cause: McpAppWithdrawal) -> &'static str {
    match cause {
        McpAppWithdrawal::RequestCancelled => "request_cancelled",
        McpAppWithdrawal::AppTornDown => "app_torn_down",
        McpAppWithdrawal::ConversationEnded => "conversation_ended",
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/mcp_app_audit.rs"]
mod tests;
