use super::command_records::{CommandRecords, RecordFailed};
use crate::agents::application::{
    RequestedUpdate, UpdateAudit, UpdateAuditFailed, UpdateOutcome, UpdateResult, UpdaterEnd,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_telemetry::{Fact, Run};
use nessa_types::agents::runtimes::RuntimeState;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

const REQUESTED: &str = "requested";
const OUTCOME: &str = "outcome";

pub struct DurableUpdateAudit {
    records: CommandRecords,
    clock: Arc<dyn Clock>,
}

impl From<RecordFailed> for UpdateAuditFailed {
    fn from(_: RecordFailed) -> Self {
        Self
    }
}

impl DurableUpdateAudit {
    pub fn new(namespace: &Path, clock: Arc<dyn Clock>) -> Result<Self, UpdateAuditFailed> {
        let records = CommandRecords::new(namespace, "agent-updates", "update")?;
        Ok(Self { records, clock })
    }

    fn name(&self, requested: &RequestedUpdate, phase: &str) -> String {
        let RequestedUpdate { command, update } = requested;
        self.records.name(&json!([
            command.gateway_epoch,
            update.agent.name(),
            update.generation,
            phase
        ]))
    }

    fn write(
        &self,
        requested: &RequestedUpdate,
        phase: &str,
        transition: Value,
    ) -> Result<(), UpdateAuditFailed> {
        let RequestedUpdate { command, update } = requested;
        let name = self.name(requested, phase);
        let record = json!({
            "recordId": name,
            "kind": "agent_update",
            "target": { "agent": update.agent.name(), "path": update.plan.program.display().to_string() },
            "transition": transition,
            "cause": "caller_requested",
            "initiator": {
                "kind": command.initiator.caller_kind,
                "principalId": command.initiator.principal_id,
                "surfaceId": command.initiator.surface_id,
                "organizationId": command.initiator.organization_id,
            },
            "correlationId":
                json!([command.initiator.principal_id, command.request_id]).to_string(),
            "gatewayEpoch": command.gateway_epoch,
            "generation": update.generation,
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        Ok(self.records.write(&name, &record)?)
    }
}

fn ended(end: UpdaterEnd) -> &'static str {
    match end {
        UpdaterEnd::Finished => "finished",
        UpdaterEnd::Failed => "failed",
        UpdaterEnd::TimedOut => "timed_out",
        UpdaterEnd::NotWanted => "not_wanted",
        UpdaterEnd::Interrupted => "interrupted",
    }
}

fn state(state: RuntimeState) -> &'static str {
    state.refusal().map_or("ready", |refusal| refusal.code())
}

impl UpdateAudit for DurableUpdateAudit {
    fn requested(&self, requested: &RequestedUpdate) -> Result<(), UpdateAuditFailed> {
        let update = &requested.update;
        self.write(
            requested,
            REQUESTED,
            json!({
                "phase": REQUESTED,
                "observedBefore": { "version": update.plan.version.to_string() },
                "requested": { "arguments": update.plan.arguments },
            }),
        )?;
        Run::here().raise(Fact::new("agent.update_requested").id("agent", update.agent.name()));
        Ok(())
    }

    fn finished(
        &self,
        requested: &RequestedUpdate,
        outcome: &UpdateOutcome,
    ) -> Result<(), UpdateAuditFailed> {
        let update = &requested.update;
        let found = &outcome.found;
        let after = (found.state != RuntimeState::Resolving).then(|| {
            json!({
                "path": found.path,
                "version": found.version,
                "state": state(found.state),
            })
        });
        self.write(
            requested,
            OUTCOME,
            json!({
                "phase": OUTCOME,
                "outcome": outcome.result.name(),
                "updater": ended(outcome.updater),
                "before": { "version": update.plan.version.to_string() },
                "after": after,
            }),
        )?;
        let agent = update.agent.name();
        Run::here().raise(match outcome.result {
            UpdateResult::Updated => Fact::new("agent.updated").id("agent", agent),
            UpdateResult::Unchanged | UpdateResult::AnotherProgram | UpdateResult::NotRun => {
                Fact::new("agent.update_changed_nothing").id("agent", agent)
            }
            UpdateResult::Trouble(trouble) => Fact::new("agent.update_failed")
                .id("agent", agent)
                .word("failure", trouble.name()),
        });
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/update_audit.rs"]
mod tests;
