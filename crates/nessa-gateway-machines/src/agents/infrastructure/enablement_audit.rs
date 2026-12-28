use crate::agents::application::{
    EnablementAttempt, EnablementAudit, EnablementAuditFailed, EnablementCommand,
    EnablementOutcome, EnablementRefusal, EnablementState, MAX_ATTEMPTS,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use nessa_types::agents::AgentId;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX_BYTES: u64 = 64 * 1024;
const REQUESTED: &str = "requested";
const OUTCOME: &str = "outcome";

pub struct DurableEnablementAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableEnablementAudit {
    pub fn new(namespace: &Path, clock: Arc<dyn Clock>) -> Result<Self, EnablementAuditFailed> {
        let directory = namespace.join("audit").join("agent-enablement");
        create_directory(&directory).map_err(|_| EnablementAuditFailed)?;
        Ok(Self { directory, clock })
    }

    fn path(&self, command: &EnablementCommand, attempt: u32, phase: &str) -> (String, PathBuf) {
        let key = json!([
            command.initiator.principal_id,
            command.request_id,
            attempt,
            phase
        ])
        .to_string();
        let name = format!("enablement-{:x}", Sha256::digest(key.as_bytes()));
        let path = self.directory.join(format!("{name}.json"));
        (name, path)
    }

    fn stored(path: &Path) -> Result<Option<Value>, EnablementAuditFailed> {
        let file = match open(path, OpenMode::Read) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(EnablementAuditFailed),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| EnablementAuditFailed)?;
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| EnablementAuditFailed)
    }

    fn record(
        &self,
        command: &EnablementCommand,
        attempt: u32,
        phase: &str,
        transition: Value,
    ) -> Value {
        let (name, _) = self.path(command, attempt, phase);
        json!({
            "recordId": name,
            "kind": "agent_enablement",
            "target": { "agent": command.agent.name() },
            "attempt": attempt,
            "transition": transition,
            "cause": "caller_requested",
            "initiator": {
                "kind": command.initiator.caller_kind,
                "principalId": command.initiator.principal_id,
                "surfaceId": command.initiator.surface_id,
                "organizationId": command.initiator.organization_id,
            },
            "correlationId": command.correlation(),
            "observedAtMs": self.clock.unix_milliseconds(),
        })
    }

    fn write(&self, destination: &Path, record: &Value) -> Result<(), EnablementAuditFailed> {
        let mut file =
            PrivateTempFile::new_in(&self.directory).map_err(|_| EnablementAuditFailed)?;
        serde_json::to_writer(file.as_file_mut(), record).map_err(|_| EnablementAuditFailed)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| EnablementAuditFailed)?;
        file.publish(destination)
            .map_err(|_| EnablementAuditFailed)?;
        sync_directory(&self.directory).map_err(|_| EnablementAuditFailed)
    }
}

fn fact(command: &EnablementCommand, on: &'static str, off: &'static str) -> Fact {
    Fact::new(if command.enabled { on } else { off }).id("agent", command.agent.name())
}

fn requested(command: &EnablementCommand) -> Value {
    json!({ "enabled": command.enabled, "launchDigest": command.launch_digest })
}

fn asked(stored: &Value) -> Option<(&str, bool, Option<&str>)> {
    let requested = &stored["transition"]["requested"];
    Some((
        stored["target"]["agent"].as_str()?,
        requested["enabled"].as_bool()?,
        requested["launchDigest"].as_str(),
    ))
}

fn outcome(stored: &Value) -> Result<Option<EnablementOutcome>, EnablementAuditFailed> {
    let after = &stored["transition"]["after"];
    if after.is_null() {
        return Ok(None);
    }
    Ok(Some(EnablementOutcome {
        agent: stored["target"]["agent"]
            .as_str()
            .and_then(AgentId::parse)
            .ok_or(EnablementAuditFailed)?,
        enabled: after["enabled"].as_bool().ok_or(EnablementAuditFailed)?,
        launch_digest: after["launchDigest"]
            .as_str()
            .ok_or(EnablementAuditFailed)?
            .to_owned(),
        previous_digest: stored["transition"]["before"]["enabledDigest"]
            .as_str()
            .map(str::to_owned),
        snapshot: after["snapshotId"].as_u64().ok_or(EnablementAuditFailed)?,
        gateway_epoch: after["gatewayEpoch"]
            .as_str()
            .ok_or(EnablementAuditFailed)?
            .to_owned(),
    }))
}

impl EnablementAudit for DurableEnablementAudit {
    fn requested(
        &self,
        command: &EnablementCommand,
        before: Option<&EnablementState>,
    ) -> Result<EnablementAttempt, EnablementAuditFailed> {
        let same = Some((
            command.agent.name(),
            command.enabled,
            command.launch_digest.as_deref(),
        ));
        let mut attempt = 1;
        while let Some(stored) = Self::stored(&self.path(command, attempt, REQUESTED).1)? {
            if asked(&stored) != same {
                return Ok(EnablementAttempt::Reused);
            }
            match Self::stored(&self.path(command, attempt, OUTCOME).1)? {
                None => return Ok(EnablementAttempt::Reused),
                Some(stored) => {
                    if let Some(finished) = outcome(&stored)? {
                        return Ok(EnablementAttempt::Finished(finished));
                    }
                }
            }
            attempt += 1;
            if attempt > MAX_ATTEMPTS {
                return Ok(EnablementAttempt::Reused);
            }
        }
        let record = self.record(
            command,
            attempt,
            REQUESTED,
            json!({
                "phase": REQUESTED,
                "observedBefore": {
                    "launchDigest": before.and_then(|state| state.launch_digest.as_deref()),
                    "enabledDigest": before.and_then(|state| state.enabled_digest.as_deref()),
                },
                "requested": requested(command),
            }),
        );
        self.write(&self.path(command, attempt, REQUESTED).1, &record)?;
        Run::here().raise(fact(
            command,
            "agent.enable_requested",
            "agent.disable_requested",
        ));
        Ok(EnablementAttempt::Run(attempt))
    }

    fn finished(
        &self,
        command: &EnablementCommand,
        attempt: u32,
        result: &Result<EnablementOutcome, EnablementRefusal>,
    ) -> Result<(), EnablementAuditFailed> {
        let transition = match result {
            Ok(outcome) => json!({
                "phase": OUTCOME,
                "outcome": "applied",
                "requested": requested(command),
                "before": { "enabledDigest": outcome.previous_digest },
                "after": {
                    "enabled": outcome.enabled,
                    "launchDigest": outcome.launch_digest,
                    "snapshotId": outcome.snapshot,
                    "gatewayEpoch": outcome.gateway_epoch,
                },
            }),
            Err(refusal) => json!({
                "phase": OUTCOME,
                "outcome": "refused",
                "requested": requested(command),
                "refusal": refusal.name(),
                "after": null,
            }),
        };
        let record = self.record(command, attempt, OUTCOME, transition);
        self.write(&self.path(command, attempt, OUTCOME).1, &record)?;
        Run::here().raise(match result {
            Ok(_) => fact(command, "agent.enabled", "agent.disabled"),
            Err(refusal) => fact(command, "agent.enable_failed", "agent.disable_failed")
                .word("failure", refusal.name()),
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::application::CommandInitiator;

    struct Fixed;

    impl Clock for Fixed {
        fn unix_milliseconds(&self) -> u64 {
            1_000
        }
    }

    fn command(enabled: bool, request_id: &str) -> EnablementCommand {
        EnablementCommand {
            agent: AgentId::parse("quokka").unwrap(),
            enabled,
            launch_digest: enabled.then(|| "digest-a".to_owned()),
            request_id: request_id.into(),
            initiator: CommandInitiator {
                organization_id: "org".into(),
                principal_id: "admin".into(),
                surface_id: "window".into(),
                caller_kind: "person".into(),
            },
            gateway_epoch: "epoch-1".into(),
        }
    }

    fn before() -> EnablementState {
        EnablementState {
            launch_digest: Some("digest-a".into()),
            enabled_digest: None,
        }
    }

    #[tokio::test]
    async fn spec_devrun_010_an_agent_turned_on_or_off_is_told_once_recorded() {
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableEnablementAudit::new(directory.path(), Arc::new(Fixed)).unwrap();
        let (on, off) = (command(true, "on"), command(false, "off"));
        let told = nessa_telemetry::testing::told_in(async {
            audit.requested(&on, Some(&before())).unwrap();
            audit.requested(&on, Some(&before())).unwrap();
            let outcome = EnablementOutcome {
                agent: on.agent,
                enabled: true,
                launch_digest: "digest-a".into(),
                previous_digest: None,
                snapshot: 4,
                gateway_epoch: "epoch-1".into(),
            };
            audit.finished(&on, 1, &Ok(outcome)).unwrap();
            audit.requested(&off, None).unwrap();
            audit
                .finished(&off, 1, &Err(EnablementRefusal::Storage))
                .unwrap();
        })
        .await;
        assert_eq!(
            told,
            [
                "agent.enable_requested",
                "agent.enabled",
                "agent.disable_requested",
                "agent.disable_failed"
            ]
        );
    }

    #[test]
    fn spec_agent_037_the_record_names_initiator_agent_digest_and_outcome() {
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableEnablementAudit::new(directory.path(), Arc::new(Fixed)).unwrap();
        let on = command(true, "on");
        assert_eq!(
            audit.requested(&on, Some(&before())).unwrap(),
            EnablementAttempt::Run(1)
        );
        assert_eq!(
            audit.requested(&on, Some(&before())).unwrap(),
            EnablementAttempt::Reused
        );
        audit
            .finished(&on, 1, &Err(EnablementRefusal::Storage))
            .unwrap();
        assert_eq!(
            audit
                .requested(&command(false, "on"), Some(&before()))
                .unwrap(),
            EnablementAttempt::Reused
        );
        assert_eq!(
            audit.requested(&on, Some(&before())).unwrap(),
            EnablementAttempt::Run(2)
        );
        let outcome = EnablementOutcome {
            agent: on.agent,
            enabled: true,
            launch_digest: "digest-a".into(),
            previous_digest: None,
            snapshot: 4,
            gateway_epoch: "epoch-1".into(),
        };
        audit.finished(&on, 2, &Ok(outcome.clone())).unwrap();
        assert_eq!(
            audit.requested(&on, Some(&before())).unwrap(),
            EnablementAttempt::Finished(outcome)
        );
        let (_, requested) = audit.path(&on, 1, REQUESTED);
        let record = DurableEnablementAudit::stored(&requested).unwrap().unwrap();
        assert_eq!(record["target"]["agent"], "quokka");
        assert_eq!(record["initiator"]["principalId"], "admin");
        assert_eq!(record["correlationId"], r#"["admin","on"]"#);
        assert_eq!(
            record["transition"]["observedBefore"]["launchDigest"],
            "digest-a"
        );
        assert_eq!(
            record["transition"]["requested"]["launchDigest"],
            "digest-a"
        );
        let (_, refused) = audit.path(&on, 1, OUTCOME);
        let record = DurableEnablementAudit::stored(&refused).unwrap().unwrap();
        assert_eq!(record["transition"]["outcome"], "refused");
        assert_eq!(
            record["transition"]["refusal"],
            "agent_runtime_storage_failed"
        );
        let (_, applied) = audit.path(&on, 2, OUTCOME);
        let record = DurableEnablementAudit::stored(&applied).unwrap().unwrap();
        assert_eq!(record["transition"]["after"]["launchDigest"], "digest-a");
        assert_eq!(record["transition"]["after"]["snapshotId"], 4);
    }
}
