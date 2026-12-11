use crate::agents::application::{
    EnablementAttempt, EnablementAudit, EnablementAuditFailed, EnablementCommand,
    EnablementOutcome, EnablementState,
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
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

    fn path(&self, command: &EnablementCommand, phase: &str) -> (String, PathBuf) {
        let correlation =
            json!([command.initiator.principal_id, command.request_id, phase]).to_string();
        let name = format!("enablement-{:x}", Sha256::digest(correlation.as_bytes()));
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

    fn record(&self, command: &EnablementCommand, phase: &str, transition: Value) -> Value {
        let (name, _) = self.path(command, phase);
        json!({
            "recordId": name,
            "kind": "agent_enablement",
            "target": { "agent": command.agent.name() },
            "transition": transition,
            "cause": "caller_requested",
            "initiator": {
                "kind": command.initiator.caller_kind,
                "principalId": command.initiator.principal_id,
                "surfaceId": command.initiator.surface_id,
                "organizationId": command.initiator.organization_id,
            },
            "correlationId": command.request_id,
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

fn asked(stored: &Value) -> Option<(&str, bool, Option<&str>)> {
    let requested = &stored["transition"]["requested"];
    Some((
        stored["target"]["agent"].as_str()?,
        requested["enabled"].as_bool()?,
        requested["launchDigest"].as_str(),
    ))
}

fn requested(command: &EnablementCommand) -> Value {
    json!({ "enabled": command.enabled, "launchDigest": command.launch_digest })
}

fn outcome(stored: &Value) -> Result<EnablementOutcome, EnablementAuditFailed> {
    let after = &stored["transition"]["after"];
    Ok(EnablementOutcome {
        agent: stored["target"]["agent"]
            .as_str()
            .and_then(AgentId::parse)
            .ok_or(EnablementAuditFailed)?,
        enabled: after["enabled"].as_bool().ok_or(EnablementAuditFailed)?,
        launch_digest: after["launchDigest"]
            .as_str()
            .ok_or(EnablementAuditFailed)?
            .to_owned(),
        snapshot: after["snapshotId"].as_u64().ok_or(EnablementAuditFailed)?,
    })
}

impl EnablementAudit for DurableEnablementAudit {
    fn requested(
        &self,
        command: &EnablementCommand,
        before: &EnablementState,
    ) -> Result<EnablementAttempt, EnablementAuditFailed> {
        let (_, requested_path) = self.path(command, REQUESTED);
        if let Some(stored) = Self::stored(&requested_path)? {
            let same = Some((
                command.agent.name(),
                command.enabled,
                command.launch_digest.as_deref(),
            ));
            if asked(&stored) != same {
                return Ok(EnablementAttempt::Reused);
            }
            let (_, finished) = self.path(command, OUTCOME);
            return match Self::stored(&finished)? {
                Some(stored) => outcome(&stored).map(EnablementAttempt::Finished),
                None => Ok(EnablementAttempt::Reused),
            };
        }
        let record = self.record(
            command,
            REQUESTED,
            json!({
                "phase": REQUESTED,
                "before": {
                    "launchDigest": before.launch_digest,
                    "enabledDigest": before.enabled_digest,
                },
                "requested": requested(command),
            }),
        );
        self.write(&requested_path, &record)?;
        Ok(EnablementAttempt::First)
    }

    fn finished(
        &self,
        command: &EnablementCommand,
        outcome: &EnablementOutcome,
    ) -> Result<(), EnablementAuditFailed> {
        let (_, finished) = self.path(command, OUTCOME);
        let record = self.record(
            command,
            OUTCOME,
            json!({
                "phase": OUTCOME,
                "requested": requested(command),
                "after": {
                    "enabled": outcome.enabled,
                    "launchDigest": outcome.launch_digest,
                    "snapshotId": outcome.snapshot,
                },
            }),
        );
        self.write(&finished, &record)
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
        }
    }

    fn before() -> EnablementState {
        EnablementState {
            launch_digest: Some("digest-a".into()),
            enabled_digest: None,
        }
    }

    #[test]
    fn spec_agent_037_the_record_names_initiator_agent_digest_and_outcome() {
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableEnablementAudit::new(directory.path(), Arc::new(Fixed)).unwrap();
        let on = command(true, "on");
        assert_eq!(
            audit.requested(&on, &before()).unwrap(),
            EnablementAttempt::First
        );
        assert_eq!(
            audit.requested(&on, &before()).unwrap(),
            EnablementAttempt::Reused
        );
        assert_eq!(
            audit.requested(&command(false, "on"), &before()).unwrap(),
            EnablementAttempt::Reused
        );
        let outcome = EnablementOutcome {
            agent: on.agent,
            enabled: true,
            launch_digest: "digest-a".into(),
            snapshot: 4,
        };
        audit.finished(&on, &outcome).unwrap();
        assert_eq!(
            audit.requested(&on, &before()).unwrap(),
            EnablementAttempt::Finished(outcome)
        );
        let (_, requested) = audit.path(&on, REQUESTED);
        let record = DurableEnablementAudit::stored(&requested).unwrap().unwrap();
        assert_eq!(record["target"]["agent"], "quokka");
        assert_eq!(record["initiator"]["principalId"], "admin");
        assert_eq!(record["transition"]["before"]["launchDigest"], "digest-a");
        assert_eq!(record["transition"]["requested"]["enabled"], true);
        assert_eq!(
            record["transition"]["requested"]["launchDigest"],
            "digest-a"
        );
        let (_, finished) = audit.path(&on, OUTCOME);
        let record = DurableEnablementAudit::stored(&finished).unwrap().unwrap();
        assert_eq!(record["transition"]["after"]["enabled"], true);
        assert_eq!(record["transition"]["after"]["launchDigest"], "digest-a");
    }
}
