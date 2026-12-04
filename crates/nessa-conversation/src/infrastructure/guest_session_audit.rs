use super::mode_audit::write_once;
use crate::application::ConversationError;
use nessa_auth::application::{
    ports::{AccessError, Clock, PortFuture},
    session::{GuestSessionAudit, GuestSessionRecord},
};
use nessa_auth::domain::{GroupId, PrincipalId};
use nessa_local_storage::create_directory;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

pub struct DurableGuestSessionAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableGuestSessionAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

pub fn stored(record: &GuestSessionRecord) -> Value {
    json!({
        "kind": "guest_session",
        "event": record.event.as_str(),
        "code": record.event.code(),
        "sessionId": record.session.as_str(),
        "initiatorId": record.initiator.as_ref().map(PrincipalId::as_str),
        "organizationId": record.organization.as_str(),
        "personId": record.person.as_str(),
        "guestKey": record.guest_key.hex(),
        "groups": record.groups.iter().map(GroupId::as_str).collect::<Vec<_>>(),
        "registryRevision": record.registry_revision,
        "untilMs": record.until_ms,
    })
}

impl GuestSessionAudit for DurableGuestSessionAudit {
    fn record(&self, record: GuestSessionRecord) -> PortFuture<'_, ()> {
        let observed_at_ms = self.clock.unix_milliseconds();
        let id = format!(
            "guest-session-{observed_at_ms:013}-{}-{}",
            record.event.as_str(),
            uuid::Uuid::new_v4()
        );
        let mut value = stored(&record);
        value["recordId"] = json!(id);
        value["observedAtMs"] = json!(observed_at_ms);
        let directory = self.directory.clone();
        Box::pin(async move {
            write_once(directory, id, value)
                .await
                .map_err(|_| AccessError::Unavailable)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth::application::session::{GuestSessionEnd, GuestSessionEvent};
    use nessa_auth::domain::{
        org_statement::StatementRefusal, pairing::DeviceKey, CredentialId, OrganizationId,
    };

    struct ClockAt(u64);
    impl Clock for ClockAt {
        fn unix_milliseconds(&self) -> u64 {
            self.0
        }
    }

    fn record(event: GuestSessionEvent) -> GuestSessionRecord {
        GuestSessionRecord {
            event,
            session: CredentialId::new("guest:05.1").unwrap(),
            organization: OrganizationId::new("acme").unwrap(),
            person: PrincipalId::new("kai").unwrap(),
            guest_key: DeviceKey::new([5; DeviceKey::LENGTH]),
            groups: vec![GroupId::new("platform").unwrap()],
            registry_revision: 3,
            until_ms: 60_000,
            initiator: None,
        }
    }

    #[tokio::test]
    async fn each_guest_session_event_is_its_own_durable_record() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("guest-sessions");
        let audit = DurableGuestSessionAudit::new(directory.clone(), Arc::new(ClockAt(7))).unwrap();
        audit
            .record(record(GuestSessionEvent::Entered))
            .await
            .unwrap();
        let mut unlinked = record(GuestSessionEvent::Ended(GuestSessionEnd::Unlinked));
        unlinked.initiator = Some(PrincipalId::new("owner").unwrap());
        audit.record(unlinked).await.unwrap();
        audit
            .record(record(GuestSessionEvent::Refused(
                StatementRefusal::OtherKey,
            )))
            .await
            .unwrap();
        let mut kept: Vec<Value> = std::fs::read_dir(&directory)
            .unwrap()
            .map(|entry| {
                serde_json::from_slice(&std::fs::read(entry.unwrap().path()).unwrap()).unwrap()
            })
            .collect();
        kept.sort_by_key(|value| value["event"].as_str().unwrap().to_owned());
        assert_eq!(kept.len(), 3);
        assert_eq!(kept[0]["event"], "ended");
        assert_eq!(kept[0]["code"], "unlinked");
        assert_eq!(kept[0]["initiatorId"], "owner");
        assert_eq!(kept[1]["event"], "entered");
        assert_eq!(kept[1]["code"], Value::Null);
        assert_eq!(
            kept[1]["guestKey"],
            DeviceKey::new([5; DeviceKey::LENGTH]).hex()
        );
        assert_eq!(kept[1]["observedAtMs"], 7);
        assert_eq!(kept[2]["event"], "refused");
        assert_eq!(kept[2]["code"], StatementRefusal::OtherKey.as_str());
        assert_eq!(kept[2]["personId"], "kai");
        assert_eq!(kept[2]["groups"], json!(["platform"]));
    }
}
