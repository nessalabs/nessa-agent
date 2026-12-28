use super::mode_audit::write_once;
use crate::application::ConversationError;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_ports::{
    application::ports::AccessError, application::ports::Clock, application::ports::PortFuture,
    application::session::SessionJournal, application::session::SessionRecord,
};
use nessa_auth_ports::{
    domain::CredentialId, domain::GroupId, domain::OrganizationId, domain::PrincipalId,
};
use nessa_local_storage::create_directory;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

pub struct DurableSessionJournal {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableSessionJournal {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

pub fn stored(record: &SessionRecord) -> Value {
    json!({
        "kind": "session",
        "event": record.event.as_str(),
        "code": record.event.code(),
        "sessionKind": record.kind.as_str(),
        "sessionId": record.session,
        "credentialId": record.credential.as_ref().map(CredentialId::as_str),
        "principalId": record.principal.as_ref().map(PrincipalId::as_str),
        "organizationId": record.organization.as_ref().map(OrganizationId::as_str),
        "initiatorId": record.initiator.as_ref().map(PrincipalId::as_str),
        "method": record.method,
        "target": record.target,
        "askedBy": record.asked_by.as_ref().map(|ask| json!({
            "sessionId": ask.chat,
            "tool": ask.tool,
        })),
        "guest": record.guest.as_ref().map(|guest| json!({
            "personId": guest.person.as_str(),
            "guestKey": guest.guest_key.hex(),
            "groups": guest.groups.iter().map(GroupId::as_str).collect::<Vec<_>>(),
            "registryRevision": guest.registry_revision,
            "untilMs": guest.until_ms,
        })),
        "visitor": record.visitor.as_ref().map(|visitor| json!({
            "signer": visitor.signer.as_str(),
            "personId": visitor.person.as_str(),
            "windowKey": visitor.window_key.hex(),
            "enterprise": visitor.enterprise,
            "statementViewRevision": visitor.statement_view_revision,
            "registryRevision": visitor.registry_revision,
            "bViewRevision": visitor.b_view_revision,
            "subject": visitor.subject,
            "dialedRevision": visitor.dialed_revision,
            "rule": visitor.rule,
            "untilMs": visitor.until_ms,
        })),
        "bridgeGatewayKey": record.bridge.as_ref().map(DeviceKey::hex),
        "app": record.app.as_ref().map(|app| json!({
            "actsForId": app.acts_for.as_str(),
        })),
    })
}

impl SessionJournal for DurableSessionJournal {
    fn record(&self, record: SessionRecord) -> PortFuture<'_, ()> {
        let observed_at_ms = self.clock.unix_milliseconds();
        let id = format!(
            "session-{observed_at_ms:013}-{}-{}",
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

#[cfg(feature = "own-tests")]
#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth_ports::domain::org_statement::StatementRefusal;
    use nessa_auth_ports::{
        application::session::GuestRecordFacts, application::session::SessionEnd,
        application::session::SessionEvent, application::session::SessionKind,
    };

    struct ClockAt(u64);
    impl Clock for ClockAt {
        fn unix_milliseconds(&self) -> u64 {
            self.0
        }
    }

    fn guest(event: SessionEvent) -> SessionRecord {
        SessionRecord {
            event,
            kind: SessionKind::Guest,
            session: "guest:05.1".to_owned(),
            credential: Some(CredentialId::new("guest:05.1").unwrap()),
            principal: Some(PrincipalId::new("org:acme/kai").unwrap()),
            organization: Some(OrganizationId::new("acme").unwrap()),
            initiator: None,
            method: None,
            target: None,
            asked_by: None,
            guest: Some(GuestRecordFacts {
                person: PrincipalId::new("kai").unwrap(),
                guest_key: DeviceKey::new([5; DeviceKey::LENGTH]),
                groups: vec![GroupId::new("platform").unwrap()],
                registry_revision: 3,
                until_ms: 60_000,
            }),
            visitor: None,
            bridge: None,
            app: None,
        }
    }

    #[tokio::test]
    async fn each_session_event_is_its_own_durable_record() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("sessions");
        let journal = DurableSessionJournal::new(directory.clone(), Arc::new(ClockAt(7))).unwrap();
        journal.record(guest(SessionEvent::Entered)).await.unwrap();
        let mut unlinked = guest(SessionEvent::Ended(SessionEnd::Unlinked));
        unlinked.initiator = Some(PrincipalId::new("owner").unwrap());
        journal.record(unlinked).await.unwrap();
        journal
            .record(guest(SessionEvent::Refused(
                StatementRefusal::OtherKey.as_str(),
            )))
            .await
            .unwrap();
        journal
            .record(SessionRecord {
                event: SessionEvent::Denied,
                kind: SessionKind::Person,
                session: "s-1".to_owned(),
                credential: Some(CredentialId::new("phone").unwrap()),
                principal: Some(PrincipalId::new("owner").unwrap()),
                organization: Some(OrganizationId::new("personal").unwrap()),
                initiator: None,
                method: Some("credentials.issue".to_owned()),
                target: None,
                asked_by: None,
                guest: None,
                visitor: None,
                bridge: None,
                app: None,
            })
            .await
            .unwrap();
        let mut kept: Vec<Value> = std::fs::read_dir(&directory)
            .unwrap()
            .map(|entry| {
                serde_json::from_slice(&std::fs::read(entry.unwrap().path()).unwrap()).unwrap()
            })
            .collect();
        kept.sort_by_key(|value| value["event"].as_str().unwrap().to_owned());
        assert_eq!(kept.len(), 4);
        assert_eq!(kept[0]["event"], "denied");
        assert_eq!(kept[0]["sessionKind"], "person");
        assert_eq!(kept[0]["method"], "credentials.issue");
        assert_eq!(kept[0]["guest"], Value::Null);
        assert_eq!(kept[1]["event"], "ended");
        assert_eq!(kept[1]["code"], "unlinked");
        assert_eq!(kept[1]["initiatorId"], "owner");
        assert_eq!(kept[2]["event"], "entered");
        assert_eq!(kept[2]["code"], Value::Null);
        assert_eq!(kept[2]["sessionKind"], "guest");
        assert_eq!(kept[2]["sessionId"], "guest:05.1");
        assert_eq!(
            kept[2]["guest"]["guestKey"],
            DeviceKey::new([5; DeviceKey::LENGTH]).hex()
        );
        assert_eq!(kept[2]["observedAtMs"], 7);
        assert_eq!(kept[3]["event"], "refused");
        assert_eq!(kept[3]["code"], StatementRefusal::OtherKey.as_str());
        assert_eq!(kept[3]["guest"]["personId"], "kai");
        assert_eq!(kept[3]["guest"]["groups"], json!(["platform"]));
    }
}
