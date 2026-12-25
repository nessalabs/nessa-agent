//! Durable warm-up evidence, committed before a completion record is written.
use crate::agent_warm_up::application::{
    ProviderFailure, WarmUpAudit, WarmUpAuditRecord, WarmUpError, WarmUpFault, WarmUpFuture,
};
use nessa_agent_engine::handles::{CloseError, EvidenceFault, Leftover, ProviderFault, StartFault};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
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
    json!({
        "error": cause(&failure.cause),
        "also": failure.also,
        "cleanupUnconfirmed": failure.cleanup_unconfirmed,
    })
}

fn cause(failure: &WarmUpFault) -> Value {
    match failure {
        WarmUpFault::Start(why) => not_started(why),
        WarmUpFault::Close(why) => not_closed(why),
        WarmUpFault::Initiator(detail) => json!({"kind": "invalid_input", "diagnostic": detail}),
        WarmUpFault::Unfinished => json!({"kind": "unfinished"}),
    }
}

fn not_started(why: &StartFault) -> Value {
    match why {
        StartFault::Settings(detail) => json!({"kind": "configuration", "diagnostic": detail}),
        StartFault::NotOffered => json!({"kind": "agent_unavailable"}),
        StartFault::Unsupported(detail) => json!({"kind": "unsupported", "diagnostic": detail}),
        StartFault::Input(why) => json!({"kind": "invalid_input", "diagnostic": why.to_string()}),
        StartFault::Store(why) => json!({"kind": "storage", "diagnostic": why.to_string()}),
        StartFault::Provider(why) => provider(why),
        StartFault::TookTooLong(step) => json!({
            "kind": "startup_deadline",
            "step": step.as_str(),
            "context": step.context().as_str(),
        }),
        StartFault::ContextNotRestored { said } => {
            json!({"kind": "context_not_restored", "diagnostic": said})
        }
        StartFault::Unrecorded(missing) => unrecorded(*missing),
        StartFault::Interrupted => json!({"kind": "interrupted"}),
        StartFault::Closed => json!({"kind": "closed"}),
        other => json!({"kind": "other", "diagnostic": other.to_string()}),
    }
}

fn unrecorded(missing: EvidenceFault) -> Value {
    json!({"kind": match missing {
        EvidenceFault::Audit => "audit_failure",
        EvidenceFault::Store => "record_not_saved",
        _ => "other",
    }})
}

fn provider(why: &ProviderFault) -> Value {
    match why {
        ProviderFault::SignIn { said } => {
            json!({"kind": "authentication_required", "diagnostic": said})
        }
        ProviderFault::UsageLimit(limit) => json!({
            "kind": "usage_limit",
            "needsAPerson": limit.needs_a_person(),
            "resetsAtMs": limit.resets_at_ms(),
        }),
        ProviderFault::Refused { code, said } => {
            json!({"kind": "provider", "code": code, "diagnostic": said})
        }
        ProviderFault::Lost(detail) => json!({"kind": "transport", "diagnostic": detail}),
        ProviderFault::BrokeProtocol(detail) => json!({"kind": "protocol", "diagnostic": detail}),
        ProviderFault::Silent => json!({"kind": "deadline"}),
        ProviderFault::Exited(exit) => {
            json!({"kind": "agent_exited", "exitCode": exit.code, "signal": exit.signal})
        }
        other => json!({"kind": "other", "diagnostic": other.to_string()}),
    }
}

fn not_closed(why: &CloseError) -> Value {
    let mut told = match why {
        CloseError::Kept { left, .. } => json!({
            "kind": "close_kept",
            "left": match left {
                Leftover::Program => "program",
                Leftover::ExecutableUse => "executable_use",
                _ => "other",
            },
        }),
        CloseError::Unrecorded { missing, .. } => unrecorded(*missing),
        CloseError::Interrupted { .. } => json!({"kind": "close_interrupted"}),
        _ => json!({"kind": "other"}),
    };
    told["diagnostic"] = why.to_string().into();
    told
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
            let failure = cause(&failure.cause);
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
