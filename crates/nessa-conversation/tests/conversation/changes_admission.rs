use super::*;
use crate::application::{ConversationFuture, ConversationLimits, RequestedConversation};
use crate::conversation_test_support::fixture;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use std::sync::Mutex;
use uuid::Uuid;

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
    service.bind_changes_audit(audit.clone());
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
    service.bind_changes_audit(Arc::new(Audit {
        fail: true,
        ..Audit::default()
    }));
    assert_eq!(
        service.read_change_guide(&caller("person"), &id).await,
        Err(ChangesFailure::Unavailable)
    );
}
