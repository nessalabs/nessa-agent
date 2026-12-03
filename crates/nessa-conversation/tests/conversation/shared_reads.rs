//! A chat shared with a person (phase 8A): they read it as a follower, so
//! the read never opens its agent, and every command stays the owner's.
use super::*;
use crate::application::RequestedConversation;
use crate::conversation_test_support::fixture_with_policy;
use crate::infrastructure::CedarConversationAccessPolicy;
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::resource_shares::{ShareRole, ShareRow, ShareRows, SharedResource};
use nessa_auth::domain::{OrganizationId, OwnerRef, PrincipalId};
use std::sync::atomic::Ordering;

struct SharedWithKai;

impl ShareRows for SharedWithKai {
    fn reaching(
        &self,
        _: &OrganizationId,
        _: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        Ok(vec![ShareRow {
            subject: OwnerRef::Person(PrincipalId::new("kai").unwrap()),
            role: ShareRole::Use,
            ends_at_ms: None,
        }])
    }
}

fn as_person(who: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(who).unwrap(),
        surface_id: "panel".into(),
        action_id: action.into(),
    }
}

#[tokio::test]
async fn a_person_a_chat_is_shared_with_reads_it_without_opening_it_and_changes_nothing() {
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_shares(Arc::new(SharedWithKai));
    let (service, provider) = fixture_with_policy(Arc::new(policy));
    let id = ConversationId::new(&uuid::Uuid::from_u128(81).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .close(id.clone(), as_person("person", "close"))
        .await
        .unwrap();
    let opens = provider.open_calls.load(Ordering::SeqCst);

    let read = service.read(id.clone(), as_person("kai", "read")).await;
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(
        provider.open_calls.load(Ordering::SeqCst),
        opens,
        "a sharee's read never starts the owner's agent"
    );
    assert!(matches!(
        service.read(id.clone(), as_person("ana", "read")).await,
        Err(ConversationError::NotFound)
    ));
    assert!(service
        .archive(id.clone(), as_person("kai", "archive"), true)
        .await
        .is_err());
    assert!(service
        .set_approval_mode(
            id.clone(),
            as_person("kai", "mode"),
            ConversationApprovalMode::Auto
        )
        .await
        .is_err());

    assert!(service
        .read(id.clone(), as_person("person", "read"))
        .await
        .is_ok());
    assert!(
        provider.open_calls.load(Ordering::SeqCst) > opens,
        "the owner's read opens it"
    );
    service.shutdown().await.unwrap();
}
