use crate::application::{
    LinkingApply, LinkingAudit, LinkingAuditPhase, LinkingAuditRecord, LinkingAuditUnavailable,
    LinkingError, LinkingInitiator, LinkingRestart, LinkingSubject, TunnelSnapshot,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};
use std::{io::Write, path::PathBuf, sync::Arc};

pub struct DurableLinkingAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableLinkingAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }
}

fn snapshot(tunnel: &TunnelSnapshot) -> Value {
    json!({
        "enabled": tunnel.enabled,
        "mode": tunnel.mode.as_str(),
        "hostname": tunnel.hostname,
        "tokenFingerprint": tunnel.token,
    })
}

const fn reason_word(reason: &LinkingError) -> &'static str {
    match reason {
        LinkingError::Busy => "busy",
        LinkingError::AddressInUse => "address_in_use",
        LinkingError::Unavailable => "unavailable",
        LinkingError::AuditUnavailable => "audit_unavailable",
        LinkingError::LinkingOff => "linking_off",
        LinkingError::TunnelIncomplete => "tunnel_incomplete",
    }
}

fn fact(record: &LinkingAuditRecord) -> Fact {
    let fact = match &record.phase {
        LinkingAuditPhase::Requested => Fact::new("device_linking.change_requested"),
        LinkingAuditPhase::Applied { applies, .. } => {
            Fact::new("device_linking.changed").word("applies", applies_word(*applies))
        }
        LinkingAuditPhase::Refused(reason) => {
            Fact::new("device_linking.change_refused").word("cause", reason_word(reason))
        }
        LinkingAuditPhase::Restart(LinkingRestart::Exec) => Fact::new("device_linking.restarting"),
        LinkingAuditPhase::Restart(LinkingRestart::ExecFailed) => {
            Fact::new("device_linking.restart_failed")
        }
        LinkingAuditPhase::Restart(LinkingRestart::Cancelled) => {
            Fact::new("device_linking.restart_cancelled")
        }
    };
    fact.word(
        "setting",
        match record.subject {
            LinkingSubject::Linking => "linking",
            LinkingSubject::AccountDevices { .. } => "account_devices_always",
            LinkingSubject::Tunnel { .. } => "tunnel",
        },
    )
    .word("to", if record.enabled { "on" } else { "off" })
    .id("request", &record.operation_id)
}

const fn applies_word(applies: LinkingApply) -> &'static str {
    match applies {
        LinkingApply::Unchanged => "unchanged",
        LinkingApply::Started => "started",
        LinkingApply::Restarting => "restarting",
    }
}

fn stored(record: &LinkingAuditRecord) -> Value {
    let (phase, outcome) = match &record.phase {
        LinkingAuditPhase::Requested => ("requested", Value::Null),
        LinkingAuditPhase::Applied {
            applies,
            written,
            moved,
            tunnel,
            relay_named,
        } => (
            "outcome",
            json!({
                "outcome": "applied",
                "applies": applies_word(*applies),
                "written": written,
                "listenMoved": moved.map(|moved| json!({
                    "from": moved.from.to_string(),
                    "to": moved.to.to_string(),
                })),
                "tunnel": tunnel.as_ref().map(|tunnel| json!({
                    "before": tunnel.before.as_ref().map(snapshot),
                    "after": snapshot(&tunnel.after),
                })),
                "relayNamed": relay_named.as_ref().map(|relay| relay.as_str()),
            }),
        ),
        LinkingAuditPhase::Restart(end) => (
            "restart",
            json!({
                "restart": match end {
                    LinkingRestart::Exec => "exec",
                    LinkingRestart::ExecFailed => "exec_failed",
                    LinkingRestart::Cancelled => "cancelled",
                },
            }),
        ),
        LinkingAuditPhase::Refused(reason) => (
            "outcome",
            json!({
                "outcome": "refused",
                "reason": reason_word(reason),
            }),
        ),
    };
    let (kind, target) = match &record.subject {
        LinkingSubject::Linking => ("native_linking", vec![]),
        LinkingSubject::AccountDevices { request_id } => (
            "account_devices_always",
            vec![("correlationId", json!(request_id))],
        ),
        LinkingSubject::Tunnel { mode } => (
            "native_tunnel",
            vec![(
                "mode",
                mode.map_or(Value::Null, |mode| json!(mode.as_str())),
            )],
        ),
    };
    let (cause, initiator) = match &record.initiator {
        LinkingInitiator::Caller(caller) => (
            "caller_requested",
            json!({
                "kind": "caller",
                "organizationId": caller.organization_id,
                "principalId": caller.principal_id,
                "credentialId": caller.credential_id,
            }),
        ),
        LinkingInitiator::SignIn => ("nessa_cloud_sign_in", json!({ "kind": "system" })),
    };
    let mut value = json!({
        "kind": kind,
        "operationId": record.operation_id,
        "phase": phase,
        "enabled": record.enabled,
        "running": record.running,
        "outcome": outcome,
        "cause": cause,
        "initiator": initiator,
    });
    if let Value::Object(fields) = &mut value {
        for (key, target) in target {
            fields.insert(key.into(), target);
        }
    }
    value
}

impl LinkingAudit for DurableLinkingAudit {
    fn record(&self, record: &LinkingAuditRecord) -> Result<(), LinkingAuditUnavailable> {
        let phase = match record.phase {
            LinkingAuditPhase::Requested => "requested",
            LinkingAuditPhase::Applied { .. } | LinkingAuditPhase::Refused(_) => "outcome",
            LinkingAuditPhase::Restart(LinkingRestart::Exec) => "exec",
            LinkingAuditPhase::Restart(LinkingRestart::ExecFailed) => "exec-failed",
            LinkingAuditPhase::Restart(LinkingRestart::Cancelled) => "cancelled",
        };
        create_directory(&self.directory).map_err(|_| LinkingAuditUnavailable)?;
        let subject = match record.subject {
            LinkingSubject::Linking => "native-linking",
            LinkingSubject::AccountDevices { .. } => "account-devices",
            LinkingSubject::Tunnel { .. } => "native-tunnel",
        };
        let id = format!("{subject}-{}-{phase}", record.operation_id);
        let mut value = stored(record);
        if let Value::Object(fields) = &mut value {
            fields.insert("recordId".into(), json!(id));
            fields.insert("observedAtMs".into(), json!(self.clock.unix_milliseconds()));
        }
        let mut file =
            PrivateTempFile::new_in(&self.directory).map_err(|_| LinkingAuditUnavailable)?;
        serde_json::to_writer(file.as_file_mut(), &value).map_err(|_| LinkingAuditUnavailable)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| LinkingAuditUnavailable)?;
        file.publish(&self.directory.join(format!("{id}.json")))
            .map_err(|_| LinkingAuditUnavailable)?;
        sync_directory(&self.directory).map_err(|_| LinkingAuditUnavailable)?;
        Run::here().raise(fact(record));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{LinkingCaller, ListenMoved};

    fn owner() -> LinkingInitiator {
        LinkingInitiator::Caller(LinkingCaller {
            organization_id: "org".into(),
            principal_id: "owner".into(),
            credential_id: "panel".into(),
        })
    }

    struct Fixed;
    impl Clock for Fixed {
        fn unix_milliseconds(&self) -> u64 {
            7
        }
    }

    #[test]
    fn each_phase_is_one_private_file_naming_the_caller() {
        let directory = tempfile::tempdir().unwrap();
        let audit =
            DurableLinkingAudit::new(directory.path().join("native-linking"), Arc::new(Fixed));
        assert!(!directory.path().join("native-linking").exists());
        let mut record = LinkingAuditRecord {
            operation_id: "op".into(),
            initiator: owner(),
            subject: LinkingSubject::Linking,
            enabled: true,
            running: false,
            phase: LinkingAuditPhase::Requested,
        };
        audit.record(&record).unwrap();
        record.phase = LinkingAuditPhase::Applied {
            applies: LinkingApply::Restarting,
            written: true,
            moved: Some(ListenMoved {
                from: "127.0.0.1:47650".parse().unwrap(),
                to: "0.0.0.0:47650".parse().unwrap(),
            }),
            tunnel: None,
            relay_named: Some(nessa_protocol::relay::RelayAddress::default_hosted()),
        };
        audit.record(&record).unwrap();
        assert_eq!(
            audit.record(&record),
            Err(LinkingAuditUnavailable),
            "one outcome per change"
        );
        let read = |name: &str| -> Value {
            serde_json::from_slice(
                &std::fs::read(directory.path().join("native-linking").join(name)).unwrap(),
            )
            .unwrap()
        };
        let requested = read("native-linking-op-requested.json");
        assert_eq!(requested["initiator"]["principalId"], "owner");
        assert_eq!(requested["enabled"], true);
        let outcome = read("native-linking-op-outcome.json");
        assert_eq!(outcome["outcome"]["applies"], "restarting");
        assert_eq!(outcome["observedAtMs"], 7);
        assert_eq!(outcome["outcome"]["written"], true);
        assert_eq!(outcome["outcome"]["listenMoved"]["from"], "127.0.0.1:47650");
        assert_eq!(outcome["outcome"]["listenMoved"]["to"], "0.0.0.0:47650");
        assert_eq!(
            outcome["outcome"]["relayNamed"],
            nessa_protocol::relay::DEFAULT_NATIVE_RELAY
        );
        record.phase = LinkingAuditPhase::Restart(LinkingRestart::Exec);
        audit.record(&record).unwrap();
        assert_eq!(
            read("native-linking-op-exec.json")["outcome"]["restart"],
            "exec"
        );
    }

    #[test]
    fn spec_ndev_076_a_change_by_the_sign_in_names_no_caller() {
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableLinkingAudit::new(directory.path().join("audit"), Arc::new(Fixed));
        let record = LinkingAuditRecord {
            operation_id: "op".into(),
            initiator: LinkingInitiator::SignIn,
            subject: LinkingSubject::Linking,
            enabled: true,
            running: false,
            phase: LinkingAuditPhase::Applied {
                applies: LinkingApply::Started,
                written: true,
                moved: None,
                tunnel: None,
                relay_named: None,
            },
        };
        audit.record(&record).unwrap();
        let outcome: Value = serde_json::from_slice(
            &std::fs::read(
                directory
                    .path()
                    .join("audit/native-linking-op-outcome.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(outcome["cause"], "nessa_cloud_sign_in");
        assert_eq!(outcome["initiator"], json!({ "kind": "system" }));
        assert_eq!(outcome["outcome"]["applies"], "started");
    }

    #[test]
    fn spec_ndev_079_the_choices_record_names_its_request() {
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableLinkingAudit::new(directory.path().join("audit"), Arc::new(Fixed));
        let record = LinkingAuditRecord {
            operation_id: "op".into(),
            initiator: owner(),
            subject: LinkingSubject::AccountDevices {
                request_id: "request-1".into(),
            },
            enabled: true,
            running: false,
            phase: LinkingAuditPhase::Requested,
        };
        audit.record(&record).unwrap();
        let kept = std::fs::read(
            directory
                .path()
                .join("audit/account-devices-op-requested.json"),
        );
        let requested: Value = serde_json::from_slice(&kept.unwrap()).unwrap();
        assert_eq!(requested["kind"], "account_devices_always");
        assert_eq!(requested["correlationId"], "request-1");
        assert_eq!(requested["initiator"]["principalId"], "owner");
    }

    #[test]
    fn a_tunnel_change_is_its_own_kind_with_its_mode() {
        use crate::tunnel::application::TunnelMode;
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableLinkingAudit::new(directory.path().join("audit"), Arc::new(Fixed));
        let record = LinkingAuditRecord {
            operation_id: "op".into(),
            initiator: owner(),
            subject: LinkingSubject::Tunnel {
                mode: Some(TunnelMode::Named),
            },
            enabled: true,
            running: false,
            phase: LinkingAuditPhase::Refused(LinkingError::TunnelIncomplete),
        };
        audit.record(&record).unwrap();
        let outcome: Value = serde_json::from_slice(
            &std::fs::read(directory.path().join("audit/native-tunnel-op-outcome.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(outcome["kind"], "native_tunnel");
        assert_eq!(outcome["mode"], "named");
        assert_eq!(outcome["outcome"]["reason"], "tunnel_incomplete");
    }

    #[test]
    fn a_tunnel_outcome_keeps_its_setting_before_and_after() {
        use crate::application::TunnelReplaced;
        use crate::tunnel::application::TunnelMode;
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableLinkingAudit::new(directory.path().join("audit"), Arc::new(Fixed));
        let snapshot = |hostname: &str, token: &str| TunnelSnapshot {
            enabled: true,
            mode: TunnelMode::Named,
            hostname: Some(hostname.into()),
            token: Some(token.into()),
        };
        let record = LinkingAuditRecord {
            operation_id: "op".into(),
            initiator: owner(),
            subject: LinkingSubject::Tunnel { mode: None },
            enabled: true,
            running: true,
            phase: LinkingAuditPhase::Applied {
                applies: LinkingApply::Restarting,
                written: true,
                moved: None,
                tunnel: Some(Box::new(TunnelReplaced {
                    before: Some(snapshot("https://old.example.com", "0011223344556677")),
                    after: snapshot("https://new.example.com", "8899aabbccddeeff"),
                })),
                relay_named: None,
            },
        };
        audit.record(&record).unwrap();
        let outcome: Value = serde_json::from_slice(
            &std::fs::read(directory.path().join("audit/native-tunnel-op-outcome.json")).unwrap(),
        )
        .unwrap();
        let tunnel = &outcome["outcome"]["tunnel"];
        assert_eq!(tunnel["before"]["hostname"], "https://old.example.com");
        assert_eq!(tunnel["before"]["tokenFingerprint"], "0011223344556677");
        assert_eq!(tunnel["after"]["hostname"], "https://new.example.com");
        assert_eq!(tunnel["after"]["tokenFingerprint"], "8899aabbccddeeff");
        assert_eq!(tunnel["after"]["mode"], "named");
    }

    #[tokio::test]
    async fn spec_devrun_010_a_change_of_device_linking_is_told_once_it_is_kept() {
        let directory = tempfile::tempdir().unwrap();
        let audit =
            DurableLinkingAudit::new(directory.path().join("native-linking"), Arc::new(Fixed));
        let mut record = LinkingAuditRecord {
            operation_id: "op".into(),
            initiator: owner(),
            subject: LinkingSubject::Linking,
            enabled: true,
            running: false,
            phase: LinkingAuditPhase::Requested,
        };
        let told = nessa_telemetry::testing::told_lines_in(async {
            audit.record(&record).unwrap();
            record.phase = LinkingAuditPhase::Refused(LinkingError::AddressInUse);
            audit.record(&record).unwrap();
            audit.record(&record).unwrap_err();
        })
        .await;
        assert_eq!(
            told,
            [
                "device_linking.change_requested setting=linking to=on request=op",
                "device_linking.change_refused cause=address_in_use setting=linking to=on \
                 request=op",
            ]
        );
    }
}
