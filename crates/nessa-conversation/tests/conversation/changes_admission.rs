use super::*;
use crate::application::ChangesAudit;
use crate::application::{
    ConversationFuture, ConversationLimits, ConversationWiring, RequestedConversation,
    VoiceReadFailure,
};
use crate::conversation_test_support::{fixture, fixture_with_wiring, ProviderFactory};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use std::sync::Mutex;
use uuid::Uuid;

mod kept_turns;
mod pushes;

#[derive(Default)]
struct Audit {
    records: Mutex<Vec<ChangesAuditRecord>>,
    fail: bool,
}

impl ChangesAudit for Audit {
    fn record(&self, record: ChangesAuditRecord) -> ConversationFuture<'_, ()> {
        self.records.lock().unwrap().push(record);
        Box::pin(async move {
            if self.fail {
                Err(ConversationError::Audit)
            } else {
                Ok(())
            }
        })
    }
}

fn caller(principal: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "desktop".into(),
        action_id: Uuid::new_v4().to_string(),
        person: None,
    }
}

#[tokio::test]
async fn each_person_changes_decision_is_audited_before_it_is_served() {
    let (service, _, _, _) = fixture(ConversationLimits::default());
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            id.clone(),
            caller("person"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();

    assert_eq!(
        service.read_changes(&caller("person"), &id, None).await,
        Err(ChangesFailure::Unavailable),
        "no audit bound refuses"
    );

    let audit = Arc::new(Audit::default());
    let (service, _, _, _) = fixture_with_wiring(
        ConversationLimits::default(),
        ConversationWiring {
            changes_audit: Some(audit.clone()),
            ..Default::default()
        },
    );
    service
        .create(
            id.clone(),
            caller("person"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let owner = caller("person");
    assert_eq!(
        service
            .set_change_guide(&owner, &id, &"a".repeat(64), Value::Null)
            .await,
        Err(ChangesFailure::Unavailable),
        "admitted, then no changes service is bound"
    );
    assert_eq!(
        service.read_changes(&caller("stranger"), &id, None).await,
        Err(ChangesFailure::NotFound)
    );
    let records = audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].action, "changes.guide_write");
    assert_eq!(records[0].principal, "person");
    assert_eq!(records[0].action_id, owner.action_id);
    assert!(records[0].allowed);
    assert!(!records[0].policies.is_empty());
    assert_eq!(records[1].action, "changes.read");
    assert_eq!(records[1].principal, "stranger");
    assert!(!records[1].allowed);
}

#[tokio::test]
async fn an_audit_that_fails_refuses_the_changes_command() {
    let (service, _, _, _) = fixture_with_wiring(
        ConversationLimits::default(),
        ConversationWiring {
            changes_audit: Some(Arc::new(Audit {
                fail: true,
                ..Audit::default()
            })),
            ..Default::default()
        },
    );
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            id.clone(),
            caller("person"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(
        service.read_change_guide(&caller("person"), &id).await,
        Err(ChangesFailure::Unavailable)
    );
}

#[tokio::test]
async fn dvoice_001_a_call_and_its_reads_need_the_ask_to_be_waiting() {
    use crate::application::VoiceRead;
    let (service, _, _, _) = fixture(ConversationLimits::default());
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            id.clone(),
            caller("person"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let ask = "a".repeat(32);
    assert!(service
        .decisions_for_call(&caller("person"))
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        service.ask_conversation(&caller("person"), &ask).await,
        Err(VoiceReadFailure::NotWaiting)
    );
    for read in [
        VoiceRead::Chat { skip: 0 },
        VoiceRead::Files {
            path: String::new(),
        },
        VoiceRead::File {
            path: "a.txt".into(),
            offset: 0,
        },
        VoiceRead::Search { query: "a".into() },
        VoiceRead::Changes,
        VoiceRead::Change {
            path: "a.txt".into(),
            offset: 0,
        },
    ] {
        assert_eq!(
            service
                .voice_read(&caller("person"), &id, &ask, read.clone())
                .await,
            Err(VoiceReadFailure::NotWaiting),
            "{read:?}"
        );
        assert!(service
            .voice_read(&caller("stranger"), &id, &ask, read)
            .await
            .is_err());
    }
}
