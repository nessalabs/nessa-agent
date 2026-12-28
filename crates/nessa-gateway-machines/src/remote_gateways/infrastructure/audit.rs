use crate::remote_gateways::application::{AuditUnavailable, RemoteAudit, RemoteRecord};
use crate::remote_gateways::domain::{RemoteChange, RemoteGateway};
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};
use std::{io::Write, path::PathBuf, sync::Arc};

pub struct DurableRemoteAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableRemoteAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }
}

fn entry(entry: &RemoteGateway) -> Value {
    json!({
        "id": entry.id,
        "sshAlias": entry.ssh_alias,
        "gatewayId": entry.gateway_id,
        "buildVersion": entry.build_version,
        "localPort": entry.local_port,
        "addedAt": entry.added_at,
    })
}

fn stored(record: &RemoteRecord) -> Value {
    let (kind, before, after) = match &record.change {
        RemoteChange::Added(added) => ("remote_added", Value::Null, entry(added)),
        RemoteChange::Updated { before, after } => ("remote_updated", entry(before), entry(after)),
        RemoteChange::Removed(removed) => ("remote_removed", entry(removed), Value::Null),
    };
    json!({
        "kind": kind,
        "operationId": record.operation_id,
        "target": record.change.entry().id,
        "before": before,
        "after": after,
        "cause": "caller_requested",
        "initiator": {
            "kind": "caller",
            "organizationId": record.caller.organization_id,
            "principalId": record.caller.principal_id,
            "credentialId": record.caller.credential_id,
        },
    })
}

impl RemoteAudit for DurableRemoteAudit {
    fn record(&self, record: &RemoteRecord) -> Result<(), AuditUnavailable> {
        let mut value = stored(record);
        create_directory(&self.directory).map_err(|_| AuditUnavailable)?;
        let id = format!("remote-{}", record.operation_id);
        if let Value::Object(fields) = &mut value {
            fields.insert("recordId".into(), json!(id));
            fields.insert("observedAtMs".into(), json!(self.clock.unix_milliseconds()));
        }
        let mut file = PrivateTempFile::new_in(&self.directory).map_err(|_| AuditUnavailable)?;
        serde_json::to_writer(file.as_file_mut(), &value).map_err(|_| AuditUnavailable)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| AuditUnavailable)?;
        file.publish(&self.directory.join(format!("{id}.json")))
            .map_err(|_| AuditUnavailable)?;
        sync_directory(&self.directory).map_err(|_| AuditUnavailable)?;
        Run::here().raise(fact(record));
        Ok(())
    }
}

fn fact(record: &RemoteRecord) -> Fact {
    let name = match &record.change {
        RemoteChange::Added(_) => "remote_gateway.added",
        RemoteChange::Updated { .. } => "remote_gateway.updated",
        RemoteChange::Removed(_) => "remote_gateway.removed",
    };
    Fact::new(name)
        .id("gateway", &record.change.entry().id)
        .id("request", &record.operation_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote_gateways::application::RemoteCaller;

    struct Fixed;
    impl Clock for Fixed {
        fn unix_milliseconds(&self) -> u64 {
            7
        }
    }

    #[tokio::test]
    async fn spec_devrun_010_a_remote_gateway_is_told_by_its_id_alone() {
        let directory = tempfile::tempdir().unwrap();
        let gateway = RemoteGateway {
            id: "r1".into(),
            ssh_alias: "box".into(),
            gateway_id: "g1".into(),
            build_version: "0.2.2".into(),
            local_port: 5000,
            added_at: 1,
            credential: "secret-value".into(),
        };
        let record = |operation: &str, change| RemoteRecord {
            operation_id: operation.into(),
            caller: RemoteCaller {
                organization_id: "org".into(),
                principal_id: "owner".into(),
                credential_id: "panel".into(),
            },
            change,
        };
        let added = record("op1", RemoteChange::Added(gateway.clone()));
        let audit = DurableRemoteAudit::new(directory.path().join("remote"), Arc::new(Fixed));
        let told = nessa_telemetry::testing::told_in(async {
            audit.record(&added).unwrap();
            assert_eq!(audit.record(&added), Err(AuditUnavailable));
            audit
                .record(&record("op2", RemoteChange::Removed(gateway.clone())))
                .unwrap();
        })
        .await;
        assert_eq!(told, ["remote_gateway.added", "remote_gateway.removed"]);
        assert_eq!(
            fact(&added),
            Fact::new("remote_gateway.added")
                .id("gateway", "r1")
                .id("request", "op1")
        );
    }

    #[test]
    fn each_change_is_one_file_naming_the_caller_and_never_the_credential() {
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableRemoteAudit::new(directory.path().join("remote"), Arc::new(Fixed));
        let gateway = RemoteGateway {
            id: "r1".into(),
            ssh_alias: "box".into(),
            gateway_id: "g1".into(),
            build_version: "0.2.2".into(),
            local_port: 5000,
            added_at: 1,
            credential: "secret-value".into(),
        };
        audit
            .record(&RemoteRecord {
                operation_id: "op1".into(),
                caller: RemoteCaller {
                    organization_id: "org".into(),
                    principal_id: "owner".into(),
                    credential_id: "cli".into(),
                },
                change: RemoteChange::Added(gateway),
            })
            .unwrap();
        let text =
            std::fs::read_to_string(directory.path().join("remote/remote-op1.json")).unwrap();
        assert!(!text.contains("secret-value"));
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["kind"], "remote_added");
        assert_eq!(value["after"]["sshAlias"], "box");
        assert_eq!(value["initiator"]["principalId"], "owner");
        assert_eq!(value["observedAtMs"], 7);
    }
}
