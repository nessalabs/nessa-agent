use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeyAudit, Action, AuditRecord, AuditUnavailable, Initiator, Outcome,
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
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
        let (writer, record) = (self.clone(), record.clone());
        tokio::task::spawn_blocking(move || writer.write(&record))
            .await
            .map_err(|_| AuditUnavailable)?
            .map_err(|_| AuditUnavailable)
    }

    async fn can_record(&self) -> Result<(), AuditUnavailable> {
        let writer = self.clone();
        tokio::task::spawn_blocking(move || writer.tries())
            .await
            .map_err(|_| AuditUnavailable)?
            .map_err(|_| AuditUnavailable)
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

fn action_json(action: &Action) -> (&'static str, Value) {
    let nothing = Value::Null;
    match action {
        Action::MakeAccountKey => ("make-account-key", nothing),
        Action::AskToBeLetIn => ("ask-to-be-let-in", nothing),
        Action::ConfirmNumber { approval } => ("confirm-number", json!({ "approval": approval })),
        Action::StopAsking => ("stop-asking", nothing),
        Action::LetIn { approval, device } => {
            ("let-in", json!({ "approval": approval, "device": device }))
        }
        Action::TurnAway { approval } => ("turn-away", json!({ "approval": approval })),
        Action::Recover => ("recover", nothing),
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
