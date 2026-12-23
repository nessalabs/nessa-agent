//! Durable warm-up evidence, committed before a completion record is written.
use crate::agent_warm_up::application::{
    ProviderFailure, WarmUpAudit, WarmUpAuditRecord, WarmUpError, WarmUpFuture,
};
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_sdk::application::agent_execution::{
    agents::{AgentError, AttachmentFailureCode, AttachmentPhase},
    permissions::ActionContext,
};
use nessa_telemetry::{Fact, Run};
use serde_json::json;
use serde_json::Value;
use std::{fmt::Display, io::Write, path::PathBuf};
use uuid::Uuid;

/// Writes one immutable record per warm-up attempt.
pub struct DurableWarmUpAudit {
    directory: PathBuf,
}

impl DurableWarmUpAudit {
    /// Open, creating the directory when it does not exist.
    ///
    /// # Errors
    /// Fails when the directory cannot be created.
    pub fn new(directory: PathBuf) -> Result<Self, WarmUpError> {
        create_directory(&directory).map_err(|error| WarmUpError::Audit(error.to_string()))?;
        Ok(Self { directory })
    }
}

fn actor(actor: &ActionContext) -> Value {
    json!({
        "principalId": actor.principal_id(),
        "surfaceId": actor.surface_id(),
        "requestId": actor.request_id(),
    })
}

/// Discriminated, like every other audit record in this repository: a reader
/// branches on `kind` rather than parsing a rendering of a Rust enum. The
/// startup step is the part a failed warm-up is usually read for, so it is a
/// field rather than prose.
fn failure(failure: &ProviderFailure) -> Value {
    json!({"error": error(&failure.error), "cleanupUnconfirmed": failure.cleanup_unconfirmed})
}

fn error(failure: &AgentError) -> Value {
    match failure {
        AgentError::AttachmentUnavailable(AttachmentPhase::Failed(code)) => json!({
            "kind":"attachment_unavailable",
            "phase":"failed",
            "failureCode":match code {
                AttachmentFailureCode::Audit => "audit",
                AttachmentFailureCode::Provider => "provider",
                AttachmentFailureCode::Storage => "storage",
                AttachmentFailureCode::Cleanup => "cleanup",
                AttachmentFailureCode::AgentUnavailable => "agent_unavailable",
                AttachmentFailureCode::ContextNotRestored => "context_not_restored",
                AttachmentFailureCode::AgentExited(_) => "agent_exited",
            },
        }),
        AgentError::AttachmentUnavailable(phase) => json!({
            "kind":"attachment_unavailable",
            "phase":match phase {
                AttachmentPhase::Absent => "absent",
                AttachmentPhase::Waiting => "waiting",
                AttachmentPhase::Starting => "starting",
                AttachmentPhase::Attached => "attached",
                AttachmentPhase::Failed(_) => unreachable!("failed phase handled above"),
            },
        }),
        AgentError::AttachmentAuthorizationStale => {
            json!({"kind":"attachment_authorization_stale"})
        }
        AgentError::StartupDeadline(step) => json!({
            "kind": "startup_deadline",
            "step": step.as_str(),
            "context": step.context().as_str(),
        }),
        AgentError::Deadline => json!({"kind": "deadline"}),
        AgentError::Closed => json!({"kind": "closed"}),
        AgentError::AgentUnavailable => json!({"kind": "agent_unavailable"}),
        AgentError::SteeringUnconfirmed => json!({"kind": "steering_unconfirmed"}),
        AgentError::CleanupUncertain => json!({"kind": "cleanup_uncertain"}),
        AgentError::AuditFailure => json!({"kind": "audit_failure"}),
        AgentError::ContextNotRestored { diagnostic } => json!({
            "kind": "context_not_restored",
            "diagnostic": diagnostic.as_ref().map(|value| value.as_str()),
        }),
        AgentError::AuthenticationRequired { diagnostic } => json!({
            "kind": "authentication_required",
            "diagnostic": diagnostic.as_ref().map(|diagnostic| diagnostic.as_str()),
        }),
        AgentError::MultipleOperationFailures {
            first_error,
            subsequent_error,
        } => json!({
            "kind": "multiple_operation_failures",
            "firstError": error(first_error),
            "subsequentError": error(subsequent_error),
        }),
        AgentError::OperationAndCleanupFailure {
            operation_error,
            cleanup_error,
        } => json!({
            "kind": "operation_and_cleanup_failure",
            "operationError": error(operation_error),
            "cleanupError": error(cleanup_error),
        }),
        AgentError::Provider { code, .. } => json!({"kind": "provider", "code": code}),
        AgentError::UsageLimitReached(limit) => json!({
            "kind": "usage_limit",
            "provider": limit.provider().agent().name(),
            "recovery": match limit.recovery() {
                nessa_sdk::application::agent_execution::agents::UsageLimitRecovery::TimedReset => "timed_reset",
                nessa_sdk::application::agent_execution::agents::UsageLimitRecovery::UserAction => "user_action",
                nessa_sdk::application::agent_execution::agents::UsageLimitRecovery::Unknown => "unknown",
            },
            "resetsAtMs": limit.resets_at_ms(),
        }),
        AgentError::Storage(error) => {
            json!({"kind": "storage", "diagnostic": error.to_string()})
        }
        AgentError::Transport(detail) => json!({"kind": "transport", "diagnostic": detail}),
        AgentError::AgentExited(exit) => {
            json!({"kind": "agent_exited", "exitCode": exit.code, "signal": exit.signal})
        }
        AgentError::Protocol(detail) => json!({"kind": "protocol", "diagnostic": detail}),
        AgentError::Configuration(detail) => {
            json!({"kind": "configuration", "diagnostic": detail})
        }
        AgentError::Unsupported(detail) => json!({"kind": "unsupported", "diagnostic": detail}),
        AgentError::InvalidInput(detail) => {
            json!({"kind": "invalid_input", "diagnostic": detail})
        }
        // Explicit dispositions keep new SDK variants from silently losing their
        // classification. These categories have no warm-up-specific representation.
        other @ (AgentError::OutputRetentionLimit
        | AgentError::DiagnosticLimit
        | AgentError::SubmissionConflict
        | AgentError::SubmissionUnresolved
        | AgentError::ExecutionObservation { .. }
        | AgentError::Scheduling(_)
        | AgentError::StorageDuringClose { .. }
        | AgentError::StorageInitialization { .. }
        | AgentError::StorageAfterExecution { .. }
        | AgentError::UnknownApp(_)
        | AgentError::UserImage(_)
        | AgentError::UserFile(_)
        | AgentError::ImageInputRefused(_)
        | AgentError::MessageTooLarge { .. }
        | AgentError::Busy
        | AgentError::ApprovalModeChanged
        | AgentError::StalePermission
        | AgentError::Backpressure
        | AgentError::AuditAndCleanupFailure
        | AgentError::PermissionAnswerDeliveryAndAuditFailure { .. }
        | AgentError::BeforeInvocationHook(_)
        | AgentError::AfterInvocationHooks { .. }
        | AgentError::RefusedAfterSave
        | AgentError::AfterSaveUnavailable) => {
            json!({"kind": "other", "diagnostic": other.to_string()})
        }
    }
}

fn fact(record: &WarmUpAuditRecord) -> Fact {
    let named = |name| {
        Fact::new(name)
            .word("cause", record.cause.as_str())
            .id("provider", record.runtime.provider())
    };
    match &record.failure {
        None => named("agent.warmed_up"),
        Some(failure) => {
            let failure = error(&failure.error);
            named("agent.warm_up_failed").id_some("failure", failure["kind"].as_str())
        }
    }
}

impl WarmUpAudit for DurableWarmUpAudit {
    fn record(&self, record: WarmUpAuditRecord) -> WarmUpFuture<'_, ()> {
        let id = Uuid::new_v4().to_string();
        let value = json!({
            "recordId": id,
            "kind": "agent_runtime_warm_up",
            "target": {
                "provider": record.runtime.provider(),
                "model": record.runtime.model(),
                "configuration": record.runtime.configuration(),
                "sessionId": record.session_id,
            },
            "transition": {
                "before": record.before.as_str(),
                "after": record.after.as_str(),
            },
            // Both supplied by the application. Nobody asked for this, and the
            // initiator is the same context the provider session was closed
            // with, so the SDK's closure evidence cannot name someone else.
            "cause": record.cause.as_str(),
            "initiator": actor(&record.initiator),
            "failure": record.failure.as_ref().map(failure),
            "correlationId": record.correlation_id,
            "requestedAtMs": record.requested_at_ms,
            "observedAtMs": record.observed_at_ms,
        });
        let directory = self.directory.clone();
        let fact = fact(&record);
        Box::pin(async move {
            nessa_telemetry::blocking(move || {
                let failed = |error: &dyn Display| WarmUpError::Audit(error.to_string());
                let mut file =
                    PrivateTempFile::new_in(&directory).map_err(|error| failed(&error))?;
                serde_json::to_writer(file.as_file_mut(), &value)
                    .map_err(|error| failed(&error))?;
                file.as_file_mut()
                    .write_all(b"\n")
                    .and_then(|()| file.as_file().sync_all())
                    .map_err(|error| failed(&error))?;
                file.persist(&directory.join(format!("{id}.json")))
                    .map_err(|error| failed(&error))?;
                sync_directory(&directory).map_err(|error| failed(&error))
            })
            .await
            .map_err(|error| WarmUpError::Audit(error.to_string()))??;
            Run::here().raise(fact);
            Ok(())
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/agent_warm_up/audit.rs"]
mod tests;
