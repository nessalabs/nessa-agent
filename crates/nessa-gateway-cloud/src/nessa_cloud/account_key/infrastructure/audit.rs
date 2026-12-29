use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeyAudit, Action, AuditRecord, AuditUnavailable, Initiator, LockedThing, Outcome,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};

#[derive(Clone)]
pub struct DurableAccountKeyAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableAccountKeyAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }

    fn tries(&self) -> std::io::Result<()> {
        create_directory(&self.directory)?;
        let mut file = PrivateTempFile::new_in(&self.directory)?;
        file.as_file_mut().write_all(b"{}\n")?;
        file.as_file().sync_all()
    }

    fn write(&self, record: &AuditRecord) -> std::io::Result<()> {
        create_directory(&self.directory)?;
        let (outcome, cause) = match record.outcome {
            Outcome::Requested => ("requested", None),
            Outcome::Done => ("done", None),
            Outcome::Failed { cause } => ("failed", Some(cause)),
        };
        let ending = if record.outcome == Outcome::Requested {
            "requested"
        } else {
            "ended"
        };
        let record_id = format!("account-key-{}-{ending}", record.operation_id);
        let (action, target) = action_json(&record.action);
        let value = json!({
            "recordId": record_id,
            "observedAtMs": self.clock.unix_milliseconds(),
            "operationId": record.operation_id,
            "account": record.account,
            "device": record.device,
            "initiator": initiator_json(&record.initiator),
            "action": action,
            "target": target,
            "outcome": outcome,
            "cause": cause,
        });
        let mut file = PrivateTempFile::new_in(&self.directory)?;
        serde_json::to_writer(file.as_file_mut(), &value)?;
        file.as_file_mut().write_all(b"\n")?;
        file.as_file().sync_all()?;
        file.publish(&self.directory.join(format!("{record_id}.json")))?;
        sync_directory(&self.directory)
    }
}

#[async_trait]
impl AccountKeyAudit for DurableAccountKeyAudit {
    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable> {
        let (writer, written) = (self.clone(), record.clone());
        nessa_telemetry::blocking(move || writer.write(&written))
            .await
            .map_err(|_| AuditUnavailable)?
            .map_err(|error| {
                tracing::error!(%error, "a record of an account key could not be written");
                AuditUnavailable
            })?;
        Run::here().raise(fact(record));
        Ok(())
    }

    async fn can_record(&self) -> Result<(), AuditUnavailable> {
        let writer = self.clone();
        nessa_telemetry::blocking(move || writer.tries())
            .await
            .map_err(|_| AuditUnavailable)?
            .map_err(|_| AuditUnavailable)
    }
}

fn fact(record: &AuditRecord) -> Fact {
    let (name, cause) = match record.outcome {
        Outcome::Requested => ("account_key.change_requested", None),
        Outcome::Done => ("account_key.changed", None),
        Outcome::Failed { cause } => ("account_key.change_failed", Some(cause)),
    };
    let fact = Fact::new(name)
        .word("act", action_json(&record.action).0)
        .id(
            "request",
            record
                .operation_id
                .strip_prefix("operation_")
                .unwrap_or(&record.operation_id),
        );
    match cause {
        Some(cause) => fact.word("cause", cause),
        None => fact,
    }
}

fn initiator_json(initiator: &Initiator) -> Value {
    match initiator {
        Initiator::Person(caller) => json!({
            "kind": "caller",
            "organizationId": caller.organization_id,
            "principalId": caller.principal_id,
            "credentialId": caller.credential_id,
            "agentId": caller.agent,
        }),
        Initiator::Upkeep => json!({ "kind": "upkeep" }),
    }
}

fn thing_json(thing: &LockedThing) -> Value {
    match thing {
        LockedThing::Copies { gateway, run } => json!({ "copiesOf": gateway, "run": run }),
        LockedThing::Page { page, revision } => json!({ "page": page, "revision": revision }),
    }
}

fn action_json(action: &Action) -> (&'static str, Value) {
    let nothing = Value::Null;
    match action {
        Action::MakeAccountKey { nessa_helps } => {
            ("make-account-key", json!({ "nessaHelps": nessa_helps }))
        }
        Action::SetNessaHelp { on } => ("set-nessa-help", json!({ "on": on })),
        Action::GetInWithNessa => ("get-in-with-nessa", nothing),
        Action::AskToBeLetIn => ("ask-to-be-let-in", nothing),
        Action::ConfirmNumber { approval } => ("confirm-number", json!({ "approval": approval })),
        Action::StopAsking => ("stop-asking", nothing),
        Action::LetIn { approval, device } => {
            ("let-in", json!({ "approval": approval, "device": device }))
        }
        Action::TurnAway { approval } => ("turn-away", json!({ "approval": approval })),
        Action::Recover => ("recover", nothing),
        Action::StartOver { version } => ("start-over", json!({ "version": version })),
        Action::DeleteLocked { thing } => ("delete-locked", thing_json(thing)),
        Action::RemoveDevice { device } => ("remove-device", json!({ "device": device })),
        Action::LeaveOutDevices { devices } => ("leave-out-devices", json!({ "devices": devices })),
        Action::SetServerAccess { on } => ("set-server-access", json!({ "on": on })),
        Action::ReplaceRecoveryCode { approved } => (
            "replace-recovery-code",
            json!({ "withTheOldCode": approved }),
        ),
        Action::NoticeReplaced { version } => {
            ("notice-replaced-key", json!({ "version": version }))
        }
        Action::AcceptReplaced { version } => {
            ("accept-replaced-key", json!({ "version": version }))
        }
        Action::TakeRecoveryCode => ("take-recovery-code", nothing),
        Action::ClearRecoveryMark => ("clear-recovery-mark", nothing),
        Action::AskForApproval => ("ask-for-approval", nothing),
        Action::ShowApproval { approval } => ("show-approval", json!({ "approval": approval })),
        Action::AnswerApproval { approval, device } => (
            "answer-approval",
            json!({ "approval": approval, "device": device }),
        ),
        Action::GetIn => ("get-in", nothing),
        Action::DropAccountKey => ("drop-account-key", nothing),
        Action::LockKeyAgain { key } => ("lock-key-again", json!({ "key": key })),
        Action::LeaveOutPerson { key, person } => {
            ("leave-out-person", json!({ "key": key, "person": person }))
        }
        Action::TrustPerson { person, version } => (
            "trust-person",
            json!({ "person": person, "version": version }),
        ),
        Action::MakeArtifactKey { key } => ("make-artifact-key", json!({ "key": key })),
        Action::RemoveArtifactKey { key } => ("remove-artifact-key", json!({ "key": key })),
        Action::ShareArtifactKey { key, person } => (
            "share-artifact-key",
            json!({ "key": key, "person": person }),
        ),
        Action::StopSharingArtifactKey { key, person } => (
            "stop-sharing-artifact-key",
            json!({ "key": key, "person": person }),
        ),
        Action::TrustPersonAgain { person } => ("trust-person-again", json!({ "person": person })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::told_facts::told_in;

    fn record(outcome: Outcome) -> AuditRecord {
        AuditRecord {
            operation_id: "operation_0123456789abcdef0123456789abcdef".into(),
            account: "sam".into(),
            device: "laptop".into(),
            initiator: Initiator::Upkeep,
            action: Action::LetIn {
                approval: "approval".into(),
                device: Some("phone".into()),
            },
            outcome,
        }
    }

    #[test]
    fn spec_devrun_010_an_account_key_tells_what_happened_and_not_who() {
        let told = |name| {
            Fact::new(name)
                .word("act", "let-in")
                .id("request", "0123456789abcdef0123456789abcdef")
        };
        for (outcome, expected) in [
            (Outcome::Requested, told("account_key.change_requested")),
            (Outcome::Done, told("account_key.changed")),
            (
                Outcome::Failed { cause: "refused" },
                told("account_key.change_failed").word("cause", "refused"),
            ),
        ] {
            assert_eq!(fact(&record(outcome)), expected);
        }
    }

    #[test]
    fn spec_acctkey_034_the_stored_record_names_the_lost_version() {
        let stored = action_json(&Action::StartOver { version: 3 });
        assert_eq!(stored, ("start-over", json!({ "version": 3 })));
    }

    #[tokio::test]
    async fn spec_devrun_010_an_account_key_is_told_once_its_record_is_kept() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("file");
        std::fs::write(&file, "").unwrap();
        let clock: Arc<dyn Clock> = Arc::new(crate::told_facts::Stopped);
        let kept = DurableAccountKeyAudit::new(home.path().join("audit"), clock.clone());
        let lost = DurableAccountKeyAudit::new(file.join("audit"), clock);
        let told = told_in(async {
            assert!(lost.record(&record(Outcome::Done)).await.is_err());
            assert!(kept.record(&record(Outcome::Done)).await.is_ok());
        });
        assert_eq!(told.await, ["account_key.changed"]);
    }
}
