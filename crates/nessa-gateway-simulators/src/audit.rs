use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_simulators::{
    application::{
        Audit, Change, InstallChange, InstallEnd, PowerChange, PowerEnd, Repair, Request,
        SimulatorError,
    },
    domain::Power,
};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Clone)]
pub struct DurableSimulatorAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

const fn failure(error: &SimulatorError) -> &'static str {
    match error {
        SimulatorError::NotReady(_) => "not_ready",
        SimulatorError::NotFound => "not_found",
        SimulatorError::Off => "off",
        SimulatorError::Busy => "busy",
        SimulatorError::RequestReused => "request_reused",
        SimulatorError::Stopped { .. } => "stopped",
        SimulatorError::ElementGone => "element_gone",
        SimulatorError::TouchOff { .. } => "touch_off",
        SimulatorError::Failed { .. } => "failed",
    }
}

fn ended(change: &PowerChange, end: &PowerEnd) -> (Value, Fact) {
    let on = change.asked == Power::On;
    match end {
        PowerEnd::Done => (
            json!({ "after": change.asked.as_str() }),
            Fact::new(if on {
                "simulators.started"
            } else {
                "simulators.stopped"
            }),
        ),
        PowerEnd::Failed(error) => {
            let words = match error {
                SimulatorError::Failed { words, .. } => words.as_str(),
                _ => "",
            };
            let fact = Fact::new(if on {
                "simulators.start_failed"
            } else {
                "simulators.stop_failed"
            });
            (
                json!({ "after": null, "failure": failure(error), "error": words }),
                fact.word("failure", failure(error)),
            )
        }
    }
}

impl DurableSimulatorAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }
}

fn power(change: &PowerChange) -> (Value, Option<Fact>) {
    let (end, fact) = change.end.as_ref().map(|end| ended(change, end)).unzip();
    let told = json!({
        "kind": "simulator_power",
        "simulatorId": change.simulator.as_str(),
        "before": change.before.as_str(),
        "asked": change.asked.as_str(),
        "end": end,
    });
    (told, fact)
}

fn repair(change: &Repair) -> (Value, Option<Fact>) {
    let end = change.end.as_ref().map(|end| match end {
        PowerEnd::Done => (json!({ "after": "takes_touches" }), "simulators.repaired"),
        PowerEnd::Failed(error) => (
            json!({ "after": null, "failure": failure(error) }),
            "simulators.repair_failed",
        ),
    });
    let (end, name) = end.unzip();
    let told = json!({
        "kind": "simulator_repair",
        "simulatorId": change.simulator.as_str(),
        "before": "touch_off",
        "asked": "takes_touches",
        "end": end,
    });
    (told, name.map(Fact::new))
}

fn by(request: &Request) -> Value {
    json!({ "kind": "principal", "principalId": request.by })
}

fn install(change: &InstallChange) -> (Value, Option<Fact>) {
    let part = change.part.as_str();
    let end = change.end.as_ref().map(|end| match end {
        InstallEnd::Done => (json!({ "after": "installed" }), "simulators.installed"),
        InstallEnd::Failed(words) => (
            json!({ "after": null, "failure": "failed", "error": words }),
            "simulators.install_failed",
        ),
        InstallEnd::Cancelled(request) => (
            json!({
                "after": null,
                "failure": "cancelled",
                "requestId": request.id,
                "initiator": by(request),
            }),
            "simulators.install_cancelled",
        ),
    });
    let (end, name) = end.unzip();
    let told = json!({
        "kind": "simulator_install",
        "part": part,
        "before": "missing",
        "asked": "installed",
        "end": end,
    });
    (told, name.map(|name| Fact::new(name).word("part", part)))
}

#[async_trait]
impl Audit for DurableSimulatorAudit {
    async fn record(&self, change: Change) -> Result<(), String> {
        let audit = self.clone();
        nessa_telemetry::blocking(move || {
            let at = audit.clock.unix_milliseconds();
            let id = format!("simulator-{at:013}-{}", Uuid::new_v4());
            let ((mut value, fact), request) = match &change {
                Change::Power(change) => (power(change), &change.request),
                Change::Repair(change) => (repair(change), &change.request),
                Change::Install(change) => (install(change), &change.request),
            };
            value["recordId"] = json!(id);
            value["observedAtMs"] = json!(at);
            value["requestId"] = json!(request.id);
            value["cause"] = json!("caller_requested");
            value["initiator"] = by(request);
            create_directory(&audit.directory)?;
            let mut file = PrivateTempFile::new_in(&audit.directory)?;
            serde_json::to_writer(file.as_file_mut(), &value)?;
            file.as_file_mut().write_all(b"\n")?;
            file.as_file().sync_all()?;
            file.publish(&audit.directory.join(format!("{id}.json")))?;
            sync_directory(&audit.directory)?;
            if let Some(fact) = fact {
                Run::here().raise(fact);
            }
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
    }
}
