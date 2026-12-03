//! A chat shared with a person (phase 8A): they read it as a follower, so
//! the read never opens its agent, and every command stays the owner's.
use super::*;
use crate::application::{
    ConversationFuture, ReceivedCursor, RequestedConversation, ResourceShare, ResourceShareChange,
    ResourceShareReceipt, ResourceShareTransition, ResourceShares, ShareAsk, SharedTarget,
};
use crate::conversation_test_support::fixture_with_policy;
use crate::infrastructure::CedarConversationAccessPolicy;
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::resource_shares::SharedKind;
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

#[derive(Default)]
struct CountedShares(std::sync::atomic::AtomicUsize);

impl ResourceShares for CountedShares {
    fn change_share(&self, _: ResourceShareChange) -> ConversationFuture<'_, ResourceShareReceipt> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            Ok(ResourceShareReceipt {
                applied: true,
                revision: Some(1),
            })
        })
    }

    fn shares_of<'a>(&'a self, _: &'a SharedTarget) -> ConversationFuture<'a, Vec<ResourceShare>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn shared_with<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a [OwnerRef],
        _: Option<&'a ReceivedCursor>,
        _: usize,
    ) -> ConversationFuture<'a, Vec<ResourceShare>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

/// A share is admitted and written while no owner moves, so the owner it
/// was checked against is still the owner when it lands.
#[tokio::test]
async fn a_share_change_waits_for_an_owner_move_to_finish() {
    let (service, _) = fixture_with_policy(crate::conversation_test_support::access_policy());
    let shares = Arc::new(CountedShares::default());
    service.bind_resource_shares(shares.clone());
    let id = ConversationId::new(&uuid::Uuid::from_u128(82).to_string()).unwrap();
    service
        .create(
            id.clone(),
            as_person("person", "create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let moving = service.inner.owner_moves.clone().write_owned().await;
    let ask = ShareAsk {
        kind: SharedKind::Conversation,
        id: id.to_string(),
        subject: OwnerRef::Person(PrincipalId::new("kai").unwrap()),
        transition: ResourceShareTransition::Grant {
            role: ShareRole::Read,
            ends_at_ms: None,
        },
        expected_revision: None,
    };
    let change = {
        let service = service.clone();
        tokio::spawn(async move {
            service
                .share_change(&as_person("person", "share"), ask, 1_000)
                .await
        })
    };
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(
        shares.0.load(Ordering::SeqCst),
        0,
        "written during an owner move"
    );
    drop(moving);
    assert!(change.await.unwrap().unwrap().applied);
    assert_eq!(shares.0.load(Ordering::SeqCst), 1);
    service.shutdown().await.unwrap();
}
