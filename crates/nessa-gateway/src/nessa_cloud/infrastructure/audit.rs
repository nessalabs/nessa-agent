use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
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
        let written = record.clone();
        tokio::task::spawn_blocking(move || writer.write_sync(&written))
            .await
            .map_err(|_| AuditUnavailable)?
            .inspect_err(|_| {
                tracing::error!("a record of the Nessa Cloud account could not be written");
            })?;
        Run::here().raise(fact(record));
        Ok(())
    }
}

fn fact(record: &CloudAuditRecord) -> Fact {
    Fact::new("cloud.event")
        .word("act", event_slug(&record.event))
        .word("cause", cause_slug(&record.event))
        .id("request", &record.operation_id)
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
        CloudAuditEvent::HookCreateRequested { .. } => "hook-create-requested",
        CloudAuditEvent::HookCreated { .. } => "hook-created",
        CloudAuditEvent::HookCreateFailed { .. } => "hook-create-failed",
        CloudAuditEvent::HookRevokeRequested { .. } => "hook-revoke-requested",
        CloudAuditEvent::HookRevoked { .. } => "hook-revoked",
        CloudAuditEvent::HookRevokeFailed { .. } => "hook-revoke-failed",
        CloudAuditEvent::HookDeliveryAdmitted { .. } => "hook-delivery-admitted",
        CloudAuditEvent::HookDeliveryDeadLettered { .. } => "hook-delivery-dead-lettered",
        CloudAuditEvent::PhoneIntroduced { .. } => "phone-introduced",
        CloudAuditEvent::PhoneIntroductionRefused { .. } => "phone-introduction-refused",
        CloudAuditEvent::DirectoryListed { .. } => "directory-listed",
        CloudAuditEvent::DirectoryListFailed { .. } => "directory-list-failed",
        CloudAuditEvent::DirectoryRemoved => "directory-removed",
        CloudAuditEvent::DirectoryRemoveFailed { .. } => "directory-remove-failed",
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
        | CloudAuditEvent::DisconnectFailed
        | CloudAuditEvent::HookCreateRequested { .. }
        | CloudAuditEvent::HookCreated { .. }
        | CloudAuditEvent::HookCreateFailed { .. }
        | CloudAuditEvent::HookRevokeRequested { .. }
        | CloudAuditEvent::HookRevoked { .. }
        | CloudAuditEvent::HookRevokeFailed { .. } => "caller_requested",
        CloudAuditEvent::HookDeliveryAdmitted { .. }
        | CloudAuditEvent::HookDeliveryDeadLettered { .. } => "webhook_delivered",
        CloudAuditEvent::PhoneIntroduced { .. }
        | CloudAuditEvent::PhoneIntroductionRefused { .. } => "phone_introduced_itself",
        CloudAuditEvent::DirectoryListed { .. }
        | CloudAuditEvent::DirectoryListFailed { .. }
        | CloudAuditEvent::DirectoryRemoved
        | CloudAuditEvent::DirectoryRemoveFailed { .. } => "directory_reconciled",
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
        CloudAuditEvent::HookCreateRequested {
            provider,
            conversation_id,
        } => json!({
            "provider": provider.as_str(),
            "conversationId": conversation_id,
        }),
        CloudAuditEvent::HookCreated {
            hook_id,
            provider,
            conversation_id,
        } => json!({
            "hookId": hook_id,
            "provider": provider.as_str(),
            "conversationId": conversation_id,
        }),
        CloudAuditEvent::HookCreateFailed {
            provider,
            conversation_id,
            cause,
        } => json!({
            "provider": provider.as_str(),
            "conversationId": conversation_id,
            "failure": cause,
        }),
        CloudAuditEvent::HookRevokeRequested { hook_id }
        | CloudAuditEvent::HookRevoked { hook_id } => json!({
            "hookId": hook_id,
        }),
        CloudAuditEvent::HookRevokeFailed { hook_id, cause } => json!({
            "hookId": hook_id,
            "failure": cause,
        }),
        CloudAuditEvent::HookDeliveryAdmitted {
            hook_id,
            conversation_id,
            seq,
            execution_id,
        } => json!({
            "hookId": hook_id,
            "conversationId": conversation_id,
            "seq": seq,
            "executionId": execution_id,
        }),
        CloudAuditEvent::HookDeliveryDeadLettered {
            hook_id,
            seq,
            reason,
        } => json!({
            "hookId": hook_id,
            "seq": seq,
            "reason": reason.as_str(),
        }),
        CloudAuditEvent::PhoneIntroduced {
            invitation,
            short_fingerprint,
        } => json!({
            "invitation": invitation,
            "shortFingerprint": short_fingerprint,
        }),
        CloudAuditEvent::PhoneIntroductionRefused { cause }
        | CloudAuditEvent::DirectoryListFailed { cause }
        | CloudAuditEvent::DirectoryRemoveFailed { cause } => json!({ "failure": cause }),
        CloudAuditEvent::DirectoryListed { seq } => json!({ "seq": seq }),
        CloudAuditEvent::DirectoryRemoved => json!({}),
    };

    json!({
        "operationId": record.operation_id,
        "event": event_slug(&record.event),
        "cause": cause_slug(&record.event),
        "initiator": caller_json(&record.caller),
        "detail": detail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_devrun_010_a_sign_in_tells_what_happened_and_not_who() {
        let record = CloudAuditRecord {
            operation_id: "b3b2f7de-9a55-4d2e-8d8a-0c5d3f0e2a11".into(),
            caller: CloudCaller {
                organization_id: "org".into(),
                principal_id: "sam".into(),
                credential_id: "credential".into(),
            },
            event: CloudAuditEvent::ConnectEnded {
                end: crate::nessa_cloud::domain::ConnectEnd::Expired,
                cause: CloudEndCause::DeadlinePassed,
            },
        };
        assert_eq!(
            fact(&record),
            Fact::new("cloud.event")
                .word("act", "connect-ended")
                .word("cause", "deadline_passed")
                .id("request", "b3b2f7de-9a55-4d2e-8d8a-0c5d3f0e2a11")
        );
    }
}
