use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_compute::application::{Action, Cause, ComputeAudit, ComputeEvent, Initiator};
use nessa_compute::domain::{ComputeError, Refusal};
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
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

const fn cause_word(cause: Cause) -> &'static str {
    match cause {
        Cause::Asked => "caller_requested",
        Cause::TimeUp => "time_up",
        Cause::StartFailed => "start_failed",
        Cause::Duplicate => "duplicate",
    }
}

const fn failure_word(error: &ComputeError) -> &'static str {
    match error {
        ComputeError::Unavailable(_) => "unavailable",
        ComputeError::Uncertain(_) => "uncertain",
        ComputeError::Refused(refusal) => match refusal {
            Refusal::KeyRefused => "key_refused",
            Refusal::Account(_) => "account",
            Refusal::Quota => "quota",
            Refusal::NoRoom => "no_room",
            Refusal::ShapeNotOffered => "shape_not_offered",
            Refusal::GroupSize => "group_size",
            Refusal::Time => "time",
            Refusal::TooLarge => "too_large",
            Refusal::GroupDiffers => "group_differs",
            Refusal::JobDiffers => "job_differs",
            Refusal::Rejected(_) => "rejected",
        },
        ComputeError::NotFound => "not_found",
        ComputeError::LeftRunning { .. } => "left_running",
        ComputeError::AuditFailed { .. } => "audit_failed",
    }
}

fn group_fact(event: &ComputeEvent) -> Fact {
    let failed = |name, error| Fact::new(name).word("failure", failure_word(error));
    let fact = match &event.action {
        Action::StartAsked { size, .. } => {
            Fact::new("machines.start_requested").number("size", u64::from(*size))
        }
        Action::Started => Fact::new("machines.started"),
        Action::StartFailed(error) => failed("machines.start_failed", error),
        Action::Stopped => Fact::new("machines.stopped"),
        Action::StopFailed(error) => failed("machines.stop_failed", error),
        Action::CommandAsked => Fact::new("machines.command_requested"),
        Action::CommandEnded(0) => Fact::new("machines.command_succeeded"),
        Action::CommandEnded(_) => Fact::new("machines.command_ended_with_an_error"),
        Action::CommandFailed(error) => failed("machines.command_failed", error),
        Action::JobStartAsked(_) => Fact::new("machines.job_start_requested"),
        Action::JobStarted(_) => Fact::new("machines.job_started"),
        Action::JobStartFailed(_, error) => failed("machines.job_start_failed", error),
        Action::JobStopped(_) => Fact::new("machines.job_stopped"),
        Action::JobStopFailed(_, error) => failed("machines.job_stop_failed", error),
    };
    fact.word("cloud", event.cloud.as_str())
        .word("cause", cause_word(event.cause))
        .number("machines", event.machines.len() as u64)
}

fn account_fact(event: &AccountEvent) -> Fact {
    Fact::new(match &event.action {
        AccountAction::ConnectAsked => "machines.account_connect_requested",
        AccountAction::Connected => "machines.account_connected",
        AccountAction::ConnectFailed(_) => "machines.account_connect_failed",
        AccountAction::DisconnectAsked { .. } => "machines.account_disconnect_requested",
        AccountAction::Disconnected => "machines.account_disconnected",
        AccountAction::DisconnectFailed(_) => "machines.account_disconnect_failed",
        AccountAction::SweepFailed(_) => "machines.sweep_failed",
        AccountAction::SweepWorksAgain => "machines.sweep_works_again",
    })
    .word("cloud", event.cloud.as_str())
}

impl DurableComputeAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }

    async fn keep(&self, mut value: Value, fact: Fact) -> Result<(), String> {
        let audit = self.clone();
        nessa_telemetry::blocking(move || {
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
            sync_directory(&audit.directory)?;
            Run::here().raise(fact);
            Ok::<_, std::io::Error>(())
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
        let fact = group_fact(&event);
        let value = json!({
            "kind": "compute_group",
            "cloud": event.cloud.as_str(),
            "group": event.group.as_str(),
            "machines": machines,
            "action": action,
            "details": details,
            "cause": cause_word(event.cause),
            "initiator": initiator(&event.by),
        });
        self.keep(value, fact).await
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
        let fact = account_fact(&event);
        let value = json!({
            "kind": "compute_account",
            "cloud": event.cloud.as_str(),
            "action": action,
            "details": details,
            "cause": match event.by {
                Initiator::Person(_) | Initiator::Agent { .. } => "caller_requested",
                Initiator::Nessa => "swept",
            },
            "initiator": initiator(&event.by),
        });
        self.keep(value, fact).await
    }
}
