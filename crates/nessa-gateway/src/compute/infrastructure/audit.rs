use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_compute::application::{Action, Cause, ComputeAudit, ComputeEvent, Initiator};
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::compute::application::{AccountAction, AccountAudit, AccountEvent};

#[derive(Clone)]
pub struct DurableComputeAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

fn acted(action: &Action) -> (&'static str, Value) {
    match action {
        Action::StartAsked { size, shape, until } => (
            "start_asked",
            json!({ "size": size, "shape": shape, "endsAt": until }),
        ),
        Action::Started => ("started", json!({})),
        Action::StartFailed(error) => ("start_failed", json!({ "error": error.to_string() })),
        Action::Stopped => ("stopped", json!({})),
        Action::StopFailed(error) => ("stop_failed", json!({ "error": error.to_string() })),
        Action::CommandAsked => ("command_asked", json!({})),
        Action::CommandEnded(code) => ("command_ended", json!({ "code": code })),
        Action::CommandFailed(error) => ("command_failed", json!({ "error": error.to_string() })),
        Action::JobStartAsked(job) => ("job_start_asked", json!({ "job": job.as_str() })),
        Action::JobStarted(job) => ("job_started", json!({ "job": job.as_str() })),
        Action::JobStartFailed(job, error) => (
            "job_start_failed",
            json!({ "job": job.as_str(), "error": error.to_string() }),
        ),
        Action::JobStopped(job) => ("job_stopped", json!({ "job": job.as_str() })),
        Action::JobStopFailed(job, error) => (
            "job_stop_failed",
            json!({ "job": job.as_str(), "error": error.to_string() }),
        ),
    }
}

fn initiator(by: &Initiator) -> Value {
    match by {
        Initiator::Person(principal) => json!({ "kind": "principal", "principalId": principal }),
        Initiator::Agent { principal, chat } => {
            json!({ "kind": "agent", "principalId": principal, "conversationId": chat })
        }
        Initiator::Nessa => json!({ "kind": "system", "component": "compute_sweep" }),
    }
}

impl DurableComputeAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }

    async fn keep(&self, mut value: Value) -> Result<(), String> {
        let audit = self.clone();
        tokio::task::spawn_blocking(move || {
            let at = audit.clock.unix_milliseconds();
            let id = format!("compute-{at:013}-{}", Uuid::new_v4());
            if let Value::Object(fields) = &mut value {
                fields.insert("recordId".into(), json!(id));
                fields.insert("observedAtMs".into(), json!(at));
            }
            create_directory(&audit.directory)?;
            let mut file = PrivateTempFile::new_in(&audit.directory)?;
            serde_json::to_writer(file.as_file_mut(), &value)?;
            file.as_file_mut().write_all(b"\n")?;
            file.as_file().sync_all()?;
            file.publish(&audit.directory.join(format!("{id}.json")))?;
            sync_directory(&audit.directory)
        })
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
    }
}

#[async_trait]
impl ComputeAudit for DurableComputeAudit {
    async fn record(&self, event: ComputeEvent) -> Result<(), String> {
        let (action, details) = acted(&event.action);
        let machines: Vec<&str> = event.machines.iter().map(|id| id.as_str()).collect();
        self.keep(json!({
            "kind": "compute_group",
            "cloud": event.cloud.as_str(),
            "group": event.group.as_str(),
            "machines": machines,
            "action": action,
            "details": details,
            "cause": match event.cause {
                Cause::Asked => "caller_requested",
                Cause::TimeUp => "time_up",
                Cause::StartFailed => "start_failed",
                Cause::Duplicate => "duplicate",
            },
            "initiator": initiator(&event.by),
        }))
        .await
    }
}

#[async_trait]
impl AccountAudit for DurableComputeAudit {
    async fn record(&self, event: AccountEvent) -> Result<(), String> {
        let (action, details) = match &event.action {
            AccountAction::ConnectAsked => ("connect_asked", json!({})),
            AccountAction::Connected => ("connected", json!({})),
            AccountAction::ConnectFailed(error) => ("connect_failed", json!({ "error": error })),
            AccountAction::DisconnectAsked { machines_known } => (
                "disconnect_asked",
                json!({ "machinesKnown": machines_known }),
            ),
            AccountAction::Disconnected => ("disconnected", json!({})),
            AccountAction::DisconnectFailed(error) => {
                ("disconnect_failed", json!({ "error": error }))
            }
            AccountAction::SweepFailed(error) => ("sweep_failed", json!({ "error": error })),
            AccountAction::SweepWorksAgain => ("sweep_works_again", json!({})),
        };
        self.keep(json!({
            "kind": "compute_account",
            "cloud": event.cloud.as_str(),
            "action": action,
            "details": details,
            "cause": match event.by {
                Initiator::Person(_) | Initiator::Agent { .. } => "caller_requested",
                Initiator::Nessa => "swept",
            },
            "initiator": initiator(&event.by),
        }))
        .await
    }
}
