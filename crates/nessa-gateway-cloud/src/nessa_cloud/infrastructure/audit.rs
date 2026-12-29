use std::{
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::nessa_cloud::application::{
    AuditUnavailable, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller, CloudEndCause,
};
use crate::nessa_cloud::domain::CloudAccount;

const RECORD_ID: &str = "recordId";
const OBSERVED_AT: &str = "observedAtMs";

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
        let told = serialize_record(record);
        let name = format!(
            "nessa-cloud-{}-{}",
            record.operation_id,
            event_slug(&record.event)
        );
        let content = serde_json::to_vec(&told).map_err(|_| AuditUnavailable)?;
        let digest = hex::encode(Sha256::digest(content));
        let other_name = format!("{name}-{}", &digest[..16]);
        for record_id in [name, other_name] {
            let path = self.directory.join(format!("{record_id}.json"));
            let is_told = match self.publishes(&path, &record_id, &told) {
                Ok(()) => true,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => is_told_in(&path, &told)?,
                Err(_) => return Err(AuditUnavailable),
            };
            if is_told {
                return sync_directory(&self.directory).map_err(|_| AuditUnavailable);
            }
        }
        Err(AuditUnavailable)
    }

    fn publishes(&self, path: &Path, record_id: &str, told: &Value) -> std::io::Result<()> {
        let mut value = told.clone();
        if let Value::Object(fields) = &mut value {
            fields.insert(RECORD_ID.into(), json!(record_id));
            fields.insert(OBSERVED_AT.into(), json!(self.clock.unix_milliseconds()));
        }
        let mut file = PrivateTempFile::new_in(&self.directory)?;
        serde_json::to_writer(file.as_file_mut(), &value)?;
        file.as_file_mut().write_all(b"\n")?;
        file.as_file().sync_all()?;
        file.publish(path)
    }
}

fn is_told_in(path: &Path, told: &Value) -> Result<bool, AuditUnavailable> {
    let content = std::fs::read(path).map_err(|_| AuditUnavailable)?;
    let Ok(Value::Object(mut fields)) = serde_json::from_slice(&content) else {
        return Ok(false);
    };
    fields.remove(RECORD_ID);
    fields.remove(OBSERVED_AT);
    Ok(Value::Object(fields) == *told)
}

#[async_trait]
impl CloudAudit for DurableNessaCloudAudit {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        let writer = Self::new(self.directory.clone(), self.clock.clone());
        let written = record.clone();
        nessa_telemetry::blocking(move || writer.write_sync(&written))
            .await
            .map_err(|_| AuditUnavailable)?
            .inspect_err(|_| {
                tracing::error!("a record of the Nessa Cloud account could not be written");
            })?;
        Run::here().raise(fact(record));
        Ok(())
    }
}

const OPERATIONS: [&str; 4] = [
    "introduce-refused-",
    "introduce-",
    "directory-list-",
    "remove-device-",
];

fn fact(record: &CloudAuditRecord) -> Fact {
    let fact = Fact::new(event_name(&record.event))
        .word("cause", cause_slug(&record.event))
        .id_some("hook", hook(&record.event));
    let fact = match &record.event {
        CloudAuditEvent::HookDeliveryAdmitted { seq, .. }
        | CloudAuditEvent::HookDeliveryDeadLettered { seq, .. } => fact.number("seq", *seq),
        CloudAuditEvent::HookDeliveriesMissed { first, through } => {
            fact.number("first", *first).number("through", *through)
        }
        _ => {
            let operation = record.operation_id.as_str();
            let request = OPERATIONS
                .iter()
                .find_map(|kind| operation.strip_prefix(kind))
                .unwrap_or(operation);
            fact.id("request", request)
        }
    };
    match failure(&record.event) {
        Some(failure) => fact.word("failure", failure),
        None => fact,
    }
}

const ENOUGH_OF_A_HOOK: usize = 12;

fn hook(event: &CloudAuditEvent) -> Option<&str> {
    let (CloudAuditEvent::HookCreated { hook_id, .. }
    | CloudAuditEvent::HookRevokeRequested { hook_id }
    | CloudAuditEvent::HookSecretGiven { hook_id }
    | CloudAuditEvent::HookSecretNotSaved { hook_id }
    | CloudAuditEvent::HookRevoked { hook_id }
    | CloudAuditEvent::HookGoneFromCloud { hook_id }
    | CloudAuditEvent::HookRevokeFailed { hook_id, .. }
    | CloudAuditEvent::HookDeliveryAdmitted { hook_id, .. }
    | CloudAuditEvent::HookDeliveryDeadLettered { hook_id, .. }) = event
    else {
        return None;
    };
    Some(hook_id.get(..ENOUGH_OF_A_HOOK).unwrap_or(hook_id))
}

fn failure(event: &CloudAuditEvent) -> Option<&'static str> {
    match event {
        CloudAuditEvent::ConnectEnded { end, .. } => Some(end.as_str()),
        CloudAuditEvent::HookCreateFailed { cause, .. }
        | CloudAuditEvent::HookRevokeFailed { cause, .. }
        | CloudAuditEvent::PhoneIntroductionRefused { cause }
        | CloudAuditEvent::DeviceRemovalFailed { cause, .. }
        | CloudAuditEvent::DeviceRemovalUnconfirmed { cause, .. }
        | CloudAuditEvent::DirectoryListFailed { cause } => Some(cause),
        CloudAuditEvent::HookDeliveryDeadLettered { reason, .. } => Some(reason.as_str()),
        CloudAuditEvent::HookSecretNotSaved { .. }
        | CloudAuditEvent::HookDeadLetterNotDismissed { .. } => Some("not_saved"),
        CloudAuditEvent::ConnectRequested
        | CloudAuditEvent::Connected { .. }
        | CloudAuditEvent::ConnectCancelled { .. }
        | CloudAuditEvent::DisconnectRequested { .. }
        | CloudAuditEvent::Disconnected
        | CloudAuditEvent::DisconnectFailed
        | CloudAuditEvent::HookCreateRequested { .. }
        | CloudAuditEvent::HookCreated { .. }
        | CloudAuditEvent::HookRevokeRequested { .. }
        | CloudAuditEvent::HookSecretGiven { .. }
        | CloudAuditEvent::HookRevoked { .. }
        | CloudAuditEvent::HookGoneFromCloud { .. }
        | CloudAuditEvent::HookDeliveryAdmitted { .. }
        | CloudAuditEvent::HookDeliveriesMissed { .. }
        | CloudAuditEvent::HookDeadLetterDismissed { .. }
        | CloudAuditEvent::PhoneIntroduced { .. }
        | CloudAuditEvent::PhoneAllowedByChoice { .. }
        | CloudAuditEvent::SignedOutByCloud { .. }
        | CloudAuditEvent::DeviceRemovalRequested { .. }
        | CloudAuditEvent::DeviceRemoved { .. }
        | CloudAuditEvent::DeviceNotSignedIn { .. }
        | CloudAuditEvent::DirectoryListed { .. } => None,
    }
}

fn event_name(event: &CloudAuditEvent) -> &'static str {
    match event {
        CloudAuditEvent::ConnectRequested => "cloud.connect_requested",
        CloudAuditEvent::Connected { .. } => "cloud.connected",
        CloudAuditEvent::ConnectEnded { .. } => "cloud.connect_ended",
        CloudAuditEvent::ConnectCancelled { .. } => "cloud.connect_cancelled",
        CloudAuditEvent::DisconnectRequested { .. } => "cloud.disconnect_requested",
        CloudAuditEvent::Disconnected => "cloud.disconnected",
        CloudAuditEvent::DisconnectFailed => "cloud.disconnect_failed",
        CloudAuditEvent::SignedOutByCloud { .. } => "cloud.signed_out_by_nessa_cloud",
        CloudAuditEvent::HookCreateRequested { .. } => "cloud.hook_create_requested",
        CloudAuditEvent::HookCreated { .. } => "cloud.hook_created",
        CloudAuditEvent::HookCreateFailed { .. } => "cloud.hook_create_failed",
        CloudAuditEvent::HookRevokeRequested { .. } => "cloud.hook_revoke_requested",
        CloudAuditEvent::HookSecretGiven { .. } => "cloud.hook_secret_given",
        CloudAuditEvent::HookSecretNotSaved { .. } => "cloud.hook_secret_not_saved",
        CloudAuditEvent::HookRevoked { .. } => "cloud.hook_revoked",
        CloudAuditEvent::HookGoneFromCloud { .. } => "cloud.hook_gone_from_cloud",
        CloudAuditEvent::HookRevokeFailed { .. } => "cloud.hook_revoke_failed",
        CloudAuditEvent::HookDeliveryAdmitted { .. } => "cloud.hook_delivery_admitted",
        CloudAuditEvent::HookDeliveryDeadLettered { .. } => "cloud.hook_delivery_dead_lettered",
        CloudAuditEvent::DeviceRemovalRequested { .. } => "cloud.device_removal_requested",
        CloudAuditEvent::DeviceRemoved { .. } => "cloud.device_removed",
        CloudAuditEvent::DeviceNotSignedIn { .. } => "cloud.device_not_signed_in",
        CloudAuditEvent::DeviceRemovalUnconfirmed { .. } => "cloud.device_removal_unconfirmed",
        CloudAuditEvent::DeviceRemovalFailed { .. } => "cloud.device_removal_failed",
        CloudAuditEvent::HookDeliveriesMissed { .. } => "cloud.hook_deliveries_missed",
        CloudAuditEvent::HookDeadLetterDismissed { .. } => "cloud.hook_dead_letter_dismissed",
        CloudAuditEvent::HookDeadLetterNotDismissed { .. } => {
            "cloud.hook_dead_letter_not_dismissed"
        }
        CloudAuditEvent::PhoneIntroduced { .. } => "cloud.phone_introduced",
        CloudAuditEvent::PhoneAllowedByChoice { .. } => "cloud.phone_allowed_by_choice",
        CloudAuditEvent::PhoneIntroductionRefused { .. } => "cloud.phone_introduction_refused",
        CloudAuditEvent::DirectoryListed { .. } => "cloud.directory_listed",
        CloudAuditEvent::DirectoryListFailed { .. } => "cloud.directory_list_failed",
    }
}

fn event_slug(event: &CloudAuditEvent) -> String {
    let name = event_name(event);
    name.strip_prefix("cloud.")
        .unwrap_or(name)
        .replace('_', "-")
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
        "account": account.id(),
        "name": account.name(),
        "email": account.email(),
    })
}

fn cause_slug(event: &CloudAuditEvent) -> &'static str {
    match event {
        CloudAuditEvent::Connected { .. } | CloudAuditEvent::SignedOutByCloud { .. } => {
            "cloud_answered"
        }
        CloudAuditEvent::ConnectEnded { cause, .. } => match cause {
            CloudEndCause::BrowserAnswered => "cloud_answered",
            CloudEndCause::DeadlinePassed => "deadline_passed",
            CloudEndCause::CallbackOpenFailed => "callback_open_failed",
            CloudEndCause::CloudRefused => "cloud_refused",
            CloudEndCause::CloudUnreachable => "cloud_unreachable",
            CloudEndCause::StoreFailed => "store_failed",
            CloudEndCause::VaultLocked => "vault_locked",
        },
        CloudAuditEvent::ConnectRequested
        | CloudAuditEvent::ConnectCancelled { .. }
        | CloudAuditEvent::DisconnectRequested { .. }
        | CloudAuditEvent::Disconnected
        | CloudAuditEvent::DisconnectFailed
        | CloudAuditEvent::HookCreateRequested { .. }
        | CloudAuditEvent::HookCreated { .. }
        | CloudAuditEvent::HookCreateFailed { .. }
        | CloudAuditEvent::HookRevokeRequested { .. }
        | CloudAuditEvent::HookSecretGiven { .. }
        | CloudAuditEvent::HookSecretNotSaved { .. }
        | CloudAuditEvent::HookDeadLetterDismissed { .. }
        | CloudAuditEvent::HookDeadLetterNotDismissed { .. }
        | CloudAuditEvent::HookRevoked { .. }
        | CloudAuditEvent::HookRevokeFailed { .. }
        | CloudAuditEvent::DeviceRemovalRequested { .. }
        | CloudAuditEvent::DeviceRemoved { .. }
        | CloudAuditEvent::DeviceNotSignedIn { .. }
        | CloudAuditEvent::DeviceRemovalUnconfirmed { .. }
        | CloudAuditEvent::DeviceRemovalFailed { .. } => "caller_requested",
        CloudAuditEvent::HookDeliveriesMissed { .. }
        | CloudAuditEvent::HookGoneFromCloud { .. } => "inbox_answered",
        CloudAuditEvent::HookDeliveryAdmitted { .. }
        | CloudAuditEvent::HookDeliveryDeadLettered { .. } => "webhook_delivered",
        CloudAuditEvent::PhoneIntroduced { .. }
        | CloudAuditEvent::PhoneIntroductionRefused { .. } => "phone_introduced_itself",
        CloudAuditEvent::PhoneAllowedByChoice { .. } => "account_devices_always",
        CloudAuditEvent::DirectoryListed { .. } | CloudAuditEvent::DirectoryListFailed { .. } => {
            "directory_reconciled"
        }
    }
}

fn serialize_record(record: &CloudAuditRecord) -> Value {
    let detail = match &record.event {
        CloudAuditEvent::ConnectEnded { end, .. } => {
            json!({ "end": end.as_str() })
        }
        CloudAuditEvent::ConnectCancelled { by } => {
            json!({ "cancelledBy": caller_json(by) })
        }
        CloudAuditEvent::Connected { account }
        | CloudAuditEvent::DisconnectRequested { account }
        | CloudAuditEvent::SignedOutByCloud { account } => {
            json!({ "account": account_json(account) })
        }
        CloudAuditEvent::ConnectRequested
        | CloudAuditEvent::Disconnected
        | CloudAuditEvent::DisconnectFailed => json!({}),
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
        | CloudAuditEvent::HookSecretGiven { hook_id }
        | CloudAuditEvent::HookSecretNotSaved { hook_id }
        | CloudAuditEvent::HookGoneFromCloud { hook_id }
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
            conversation_id,
            seq,
            reason,
        } => json!({
            "hookId": hook_id,
            "conversationId": conversation_id,
            "seq": seq,
            "reason": reason.as_str(),
        }),
        CloudAuditEvent::DeviceRemovalRequested { device }
        | CloudAuditEvent::DeviceRemoved { device }
        | CloudAuditEvent::DeviceNotSignedIn { device } => json!({ "device": device }),
        CloudAuditEvent::DeviceRemovalFailed { device, cause }
        | CloudAuditEvent::DeviceRemovalUnconfirmed { device, cause } => json!({
            "device": device,
            "failure": cause,
        }),
        CloudAuditEvent::HookDeliveriesMissed { first, through } => json!({
            "first": first,
            "through": through,
        }),
        CloudAuditEvent::HookDeadLetterDismissed { entry }
        | CloudAuditEvent::HookDeadLetterNotDismissed { entry } => json!({ "entry": entry }),
        CloudAuditEvent::PhoneIntroduced {
            invitation,
            short_fingerprint,
        }
        | CloudAuditEvent::PhoneAllowedByChoice {
            invitation,
            short_fingerprint,
        } => json!({
            "invitation": invitation,
            "shortFingerprint": short_fingerprint,
        }),
        CloudAuditEvent::PhoneIntroductionRefused { cause }
        | CloudAuditEvent::DirectoryListFailed { cause } => json!({ "failure": cause }),
        CloudAuditEvent::DirectoryListed { revision } => json!({ "revision": revision }),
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
    use crate::nessa_cloud::domain::ConnectEnd;
    use crate::nessa_cloud::webhooks::domain::{DeadLetterReason, HookId, HookProvider};
    use crate::told_facts::told_in;

    fn record(operation_id: &str, event: CloudAuditEvent) -> CloudAuditRecord {
        CloudAuditRecord {
            operation_id: operation_id.into(),
            caller: CloudCaller {
                organization_id: "org".into(),
                principal_id: "sam".into(),
                credential_id: "credential".into(),
            },
            event,
        }
    }

    #[test]
    fn spec_devrun_010_a_sign_in_tells_what_happened_and_not_who() {
        let ended = CloudAuditEvent::ConnectEnded {
            end: ConnectEnd::Expired,
            cause: CloudEndCause::DeadlinePassed,
        };
        assert_eq!(
            fact(&record("q3XvT0b9Zr1mWc5sKd8yLw", ended)),
            Fact::new("cloud.connect_ended")
                .word("cause", "deadline_passed")
                .id("request", "q3XvT0b9Zr1mWc5sKd8yLw")
                .word("failure", "expired")
        );
    }

    #[test]
    fn spec_nchook_003_the_same_record_twice_is_one_record() {
        struct Ticking(std::sync::atomic::AtomicU64);
        impl Clock for Ticking {
            fn unix_milliseconds(&self) -> u64 {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            }
        }
        let directory = tempfile::tempdir().unwrap();
        let clock = Arc::new(Ticking(1.into()));
        let audit = DurableNessaCloudAudit::new(directory.path().join("audit"), clock);
        let files = || std::fs::read_dir(directory.path().join("audit")).unwrap();
        let missed = |first| {
            let event = CloudAuditEvent::HookDeliveriesMissed { first, through: 9 };
            record("inbox_1", event)
        };
        for _ in 0..3 {
            audit.write_sync(&missed(1)).unwrap();
        }
        assert_eq!(files().count(), 1);
        for _ in 0..3 {
            audit.write_sync(&missed(4)).unwrap();
        }
        assert_eq!(files().count(), 2);
        for file in files() {
            std::fs::write(file.unwrap().path(), b"half a rec").unwrap();
        }
        assert_eq!(audit.write_sync(&missed(4)), Err(AuditUnavailable));
    }

    #[test]
    fn spec_devrun_010_an_operation_of_the_cloud_is_told_by_a_readable_id() {
        let hex = "0123456789abcdef0123456789abcdef";
        let numbers = format!("1766466000000-{}", u64::MAX);
        for (operation, request) in [
            (format!("introduce-{hex}"), hex),
            (format!("introduce-refused-{hex}"), hex),
            (format!("directory-list-{numbers}"), numbers.as_str()),
        ] {
            let told = fact(&record(&operation, CloudAuditEvent::Disconnected));
            let expected = Fact::new("cloud.disconnected")
                .word("cause", "caller_requested")
                .id("request", request);
            assert_eq!(told, expected, "{operation}");
        }
    }

    #[test]
    fn a_kept_record_keeps_its_name_when_the_events_are_renamed() {
        let account = CloudAccount::of("account", None, None);
        let hook_id = String::from("whk");
        let conversation_id = String::from("conversation");
        let provider = HookProvider::Github;
        let cause = "unavailable";
        for (event, slug) in [
            (CloudAuditEvent::ConnectRequested, "connect-requested"),
            (
                CloudAuditEvent::Connected {
                    account: account.clone(),
                },
                "connected",
            ),
            (
                CloudAuditEvent::ConnectEnded {
                    end: ConnectEnd::Expired,
                    cause: CloudEndCause::DeadlinePassed,
                },
                "connect-ended",
            ),
            (
                CloudAuditEvent::ConnectCancelled {
                    by: record("one", CloudAuditEvent::Disconnected).caller,
                },
                "connect-cancelled",
            ),
            (
                CloudAuditEvent::DisconnectRequested {
                    account: account.clone(),
                },
                "disconnect-requested",
            ),
            (
                CloudAuditEvent::SignedOutByCloud { account },
                "signed-out-by-nessa-cloud",
            ),
            (CloudAuditEvent::Disconnected, "disconnected"),
            (CloudAuditEvent::DisconnectFailed, "disconnect-failed"),
            (
                CloudAuditEvent::HookCreateRequested {
                    provider,
                    conversation_id: conversation_id.clone(),
                },
                "hook-create-requested",
            ),
            (
                CloudAuditEvent::HookCreated {
                    hook_id: hook_id.clone(),
                    provider,
                    conversation_id: conversation_id.clone(),
                },
                "hook-created",
            ),
            (
                CloudAuditEvent::HookCreateFailed {
                    provider,
                    conversation_id: conversation_id.clone(),
                    cause,
                },
                "hook-create-failed",
            ),
            (
                CloudAuditEvent::HookRevokeRequested {
                    hook_id: hook_id.clone(),
                },
                "hook-revoke-requested",
            ),
            (
                CloudAuditEvent::HookSecretGiven {
                    hook_id: hook_id.clone(),
                },
                "hook-secret-given",
            ),
            (
                CloudAuditEvent::HookGoneFromCloud {
                    hook_id: hook_id.clone(),
                },
                "hook-gone-from-cloud",
            ),
            (
                CloudAuditEvent::HookSecretNotSaved {
                    hook_id: hook_id.clone(),
                },
                "hook-secret-not-saved",
            ),
            (
                CloudAuditEvent::HookDeliveriesMissed {
                    first: 1,
                    through: 3,
                },
                "hook-deliveries-missed",
            ),
            (
                CloudAuditEvent::HookDeadLetterDismissed {
                    entry: "webhook_1".into(),
                },
                "hook-dead-letter-dismissed",
            ),
            (
                CloudAuditEvent::HookDeadLetterNotDismissed {
                    entry: "webhook_1".into(),
                },
                "hook-dead-letter-not-dismissed",
            ),
            (
                CloudAuditEvent::HookRevoked {
                    hook_id: hook_id.clone(),
                },
                "hook-revoked",
            ),
            (
                CloudAuditEvent::HookRevokeFailed {
                    hook_id: hook_id.clone(),
                    cause,
                },
                "hook-revoke-failed",
            ),
            (
                CloudAuditEvent::HookDeliveryAdmitted {
                    hook_id: hook_id.clone(),
                    conversation_id,
                    seq: 1,
                    execution_id: "execution".into(),
                },
                "hook-delivery-admitted",
            ),
            (
                CloudAuditEvent::HookDeliveryDeadLettered {
                    hook_id,
                    seq: 1,
                    conversation_id: None,
                    reason: DeadLetterReason::UnknownHook,
                },
                "hook-delivery-dead-lettered",
            ),
            (
                CloudAuditEvent::PhoneIntroduced {
                    invitation: "invitation".into(),
                    short_fingerprint: "fingerprint".into(),
                },
                "phone-introduced",
            ),
            (
                CloudAuditEvent::PhoneAllowedByChoice {
                    invitation: "invitation".into(),
                    short_fingerprint: "fingerprint".into(),
                },
                "phone-allowed-by-choice",
            ),
            (
                CloudAuditEvent::PhoneIntroductionRefused { cause },
                "phone-introduction-refused",
            ),
            (
                CloudAuditEvent::DirectoryListed { revision: 1 },
                "directory-listed",
            ),
            (
                CloudAuditEvent::DirectoryListFailed { cause },
                "directory-list-failed",
            ),
        ] {
            assert_eq!(event_slug(&event), slug);
        }
    }

    #[test]
    fn spec_devrun_010_a_delivery_tells_its_number_and_only_the_start_of_its_hook() {
        let hook_id = format!("hook_{}", "a1b2".repeat(8));
        assert!(HookId::new(hook_id.clone()).is_ok());
        let operation = format!("deadletter-{hook_id}-{}", u64::MAX);
        let refused = CloudAuditEvent::HookDeliveryDeadLettered {
            hook_id,
            seq: 9_007_199_254_740_991,
            conversation_id: None,
            reason: DeadLetterReason::MissingSignature,
        };
        assert_eq!(
            fact(&record(&operation, refused)),
            Fact::new("cloud.hook_delivery_dead_lettered")
                .word("cause", "webhook_delivered")
                .id("hook", "hook_a1b2a1b")
                .number("seq", 9_007_199_254_740_991)
                .word("failure", "missing_signature")
        );
    }

    #[tokio::test]
    async fn spec_devrun_010_a_sign_in_is_told_once_its_record_is_kept() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("file");
        std::fs::write(&file, "").unwrap();
        let clock: Arc<dyn Clock> = Arc::new(crate::told_facts::Stopped);
        let kept = DurableNessaCloudAudit::new(home.path().join("audit"), clock.clone());
        let lost = DurableNessaCloudAudit::new(file.join("audit"), clock);
        let done = record("q3XvT0b9Zr1mWc5sKd8yLw", CloudAuditEvent::Disconnected);
        let told = told_in(async {
            assert!(lost.record(&done).await.is_err());
            assert!(kept.record(&done).await.is_ok());
        });
        assert_eq!(told.await, ["cloud.disconnected"]);
    }
}
