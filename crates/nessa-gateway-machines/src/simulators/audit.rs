use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_simulators::{
    application::{PowerAudit, PowerChange, PowerEnd, SimulatorError},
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

#[async_trait]
impl PowerAudit for DurableSimulatorAudit {
    async fn record(&self, change: PowerChange) -> Result<(), String> {
        let audit = self.clone();
        nessa_telemetry::blocking(move || {
            let at = audit.clock.unix_milliseconds();
            let id = format!("simulator-{at:013}-{}", Uuid::new_v4());
            let (end, fact) = change.end.as_ref().map(|end| ended(&change, end)).unzip();
            let value = json!({
                "recordId": id,
                "observedAtMs": at,
                "kind": "simulator_power",
                "simulatorId": change.simulator.as_str(),
                "requestId": change.request.id,
                "before": change.before.as_str(),
                "asked": change.asked.as_str(),
                "end": end,
                "cause": "caller_requested",
                "initiator": { "kind": "principal", "principalId": change.request.by },
            });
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
