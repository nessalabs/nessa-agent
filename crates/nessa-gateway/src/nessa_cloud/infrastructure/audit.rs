use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use serde_json::{json, Value};

use crate::nessa_cloud::application::{
    AuditUnavailable, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller, CloudEndCause,
};
use crate::nessa_cloud::domain::CloudAccount;

pub struct DurableNessaCloudAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableNessaCloudAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }

    fn write_sync(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        create_directory(&self.directory).map_err(|_| AuditUnavailable)?;
        let record_id = format!(
            "nessa-cloud-{}-{}",
            record.operation_id,
            event_slug(&record.event)
        );
        let mut value = serialize_record(record);
        if let Value::Object(fields) = &mut value {
            fields.insert("recordId".into(), json!(record_id));
            fields.insert("observedAtMs".into(), json!(self.clock.unix_milliseconds()));
        }
        let mut file = PrivateTempFile::new_in(&self.directory).map_err(|_| AuditUnavailable)?;
        serde_json::to_writer(file.as_file_mut(), &value).map_err(|_| AuditUnavailable)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|()| file.as_file().sync_all())
            .map_err(|_| AuditUnavailable)?;
        file.publish(&self.directory.join(format!("{record_id}.json")))
            .map_err(|_| AuditUnavailable)?;
        sync_directory(&self.directory).map_err(|_| AuditUnavailable)
    }
}

#[async_trait]
impl CloudAudit for DurableNessaCloudAudit {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        let writer = Self::new(self.directory.clone(), self.clock.clone());
        let record = record.clone();
        tokio::task::spawn_blocking(move || writer.write_sync(&record))
            .await
            .map_err(|_| AuditUnavailable)?
    }
}

fn event_slug(event: &CloudAuditEvent) -> &'static str {
    match event {
        CloudAuditEvent::ConnectRequested { .. } => "connect-requested",
        CloudAuditEvent::Connected { .. } => "connected",
        CloudAuditEvent::ConnectEnded { .. } => "connect-ended",
        CloudAuditEvent::ConnectCancelled { .. } => "connect-cancelled",
        CloudAuditEvent::DisconnectRequested { .. } => "disconnect-requested",
        CloudAuditEvent::Disconnected => "disconnected",
        CloudAuditEvent::DisconnectFailed => "disconnect-failed",
    }
}

fn caller_json(caller: &CloudCaller) -> Value {
    json!({
        "kind": "caller",
        "organizationId": caller.organization_id,
        "principalId": caller.principal_id,
        "credentialId": caller.credential_id,
    })
}

fn account_json(account: &CloudAccount) -> Value {
    json!({
        "userId": account.user_id(),
        "username": account.username(),
        "email": account.email(),
        "tier": account.tier().as_str(),
        "expiresAt": account.expires_at_seconds(),
    })
}

fn cause_slug(event: &CloudAuditEvent) -> &'static str {
    match event {
        CloudAuditEvent::Connected { .. } => "cloud_answered",
        CloudAuditEvent::ConnectEnded { cause, .. } => match cause {
            CloudEndCause::BrowserAnswered => "cloud_answered",
            CloudEndCause::DeadlinePassed => "deadline_passed",
            CloudEndCause::CallbackOpenFailed => "callback_open_failed",
            CloudEndCause::StoreFailed => "store_failed",
            CloudEndCause::VaultLocked => "vault_locked",
        },
        CloudAuditEvent::ConnectRequested { .. }
        | CloudAuditEvent::ConnectCancelled { .. }
        | CloudAuditEvent::DisconnectRequested { .. }
        | CloudAuditEvent::Disconnected
        | CloudAuditEvent::DisconnectFailed => "caller_requested",
    }
}

fn serialize_record(record: &CloudAuditRecord) -> Value {
    let detail = match &record.event {
        CloudAuditEvent::ConnectRequested { provider } => {
            json!({ "provider": provider.map(|p| p.as_str()) })
        }
        CloudAuditEvent::Connected { account, provider } => {
            json!({
                "account": account_json(account),
                "provider": provider.map(|p| p.as_str()),
            })
        }
        CloudAuditEvent::ConnectEnded { end, .. } => {
            json!({ "end": end.as_str() })
        }
        CloudAuditEvent::ConnectCancelled { by } => {
            json!({ "cancelledBy": caller_json(by) })
        }
        CloudAuditEvent::DisconnectRequested { account } => {
            json!({ "account": account_json(account) })
        }
        CloudAuditEvent::Disconnected | CloudAuditEvent::DisconnectFailed => json!({}),
    };

    json!({
        "operationId": record.operation_id,
        "event": event_slug(&record.event),
        "cause": cause_slug(&record.event),
        "initiator": caller_json(&record.caller),
        "detail": detail,
    })
}
