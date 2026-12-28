use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use nessa_auth::application::org_link::{LinkRefusal, OrgLink, OrgLinkParts};
use nessa_auth::domain::org_statement::StatementRefusal;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ConversationError, ConversationFuture, ConversationLimits, ConversationWiring, HeldOrgLink,
    OrgLinkShares, OrgLinkStore,
};
use nessa_conversation_stores::conversation_test_support::{
    fixture_with_summaries, fixture_with_summaries_and_wiring,
};
use nessa_gateway_people::{NotLinked, OrgLinkKeeper};

const WORKS: u8 = 0;
const CANT_READ: u8 = 1;
const CANT_SAVE: u8 = 2;
const HOLDS_ANOTHER: u8 = 3;
const HOLDS_A_NEWER: u8 = 4;

#[derive(Default)]
struct Store(AtomicU8);

impl Store {
    fn read<T>(&self, answer: T) -> Result<T, ConversationError> {
        match self.0.load(Ordering::SeqCst) {
            CANT_READ => Err(ConversationError::Metadata),
            _ => Ok(answer),
        }
    }

    fn save<T>(&self, answer: T) -> Result<T, ConversationError> {
        match self.0.load(Ordering::SeqCst) {
            CANT_SAVE => Err(ConversationError::Metadata),
            HOLDS_ANOTHER => Err(ConversationError::IdempotencyConflict),
            HOLDS_A_NEWER => Err(ConversationError::OrgLinkStale),
            _ => Ok(answer),
        }
    }
}

impl OrgLinkStore for Store {
    fn held_org_link(&self) -> ConversationFuture<'_, Option<HeldOrgLink>> {
        Box::pin(async {
            self.read(Some(HeldOrgLink {
                link: acme(),
                linked_by: kai(),
            }))
        })
    }

    fn org_link_shares(&self, _: u64, _: usize) -> ConversationFuture<'_, Option<OrgLinkShares>> {
        Box::pin(async {
            self.read(Some(OrgLinkShares {
                link: acme(),
                shared_with: Vec::new(),
                complete: true,
            }))
        })
    }

    fn link_org<'a>(
        &'a self,
        _: OrgLink,
        _: &'a PrincipalId,
        _: u64,
    ) -> ConversationFuture<'a, ()> {
        Box::pin(async { self.save(()) })
    }

    fn unlink_org<'a>(&'a self, _: &'a PrincipalId, _: u64) -> ConversationFuture<'a, usize> {
        Box::pin(async { self.save(2) })
    }
}

fn kai() -> PrincipalId {
    PrincipalId::new("kai").unwrap()
}

fn acme() -> OrgLink {
    OrgLink::restore(OrgLinkParts {
        organization: OrganizationId::new("acme").unwrap(),
        organization_name: "Acme".to_owned(),
        keys: vec![DeviceKey::new([1; DeviceKey::LENGTH])],
        registration: "sealed".to_owned(),
        registration_issued_at_ms: 1,
        registered_until_ms: 2,
        relay: None,
    })
    .unwrap()
}

#[tokio::test]
async fn what_the_chat_service_says_of_a_link_keeps_whether_it_happened() {
    let (unbound, _, _) = fixture_with_summaries(ConversationLimits::default());
    async fn link(keeper: &dyn OrgLinkKeeper) -> Result<OrgLink, NotLinked> {
        let decide = |held: Option<&OrgLink>| {
            assert_eq!(held, Some(&acme()));
            Ok(acme())
        };
        keeper.link(Box::new(decide), &kai(), 1).await
    }
    assert_eq!(link(&unbound).await, Err(NotLinked::OutcomeUnknown));
    let store = Arc::new(Store::default());
    let (service, _, _) = fixture_with_summaries_and_wiring(
        ConversationLimits::default(),
        ConversationWiring {
            org_links: Some(store.clone()),
            ..ConversationWiring::default()
        },
    );
    let keeper: &dyn OrgLinkKeeper = &service;

    assert_eq!(link(keeper).await, Ok(acme()));
    assert_eq!(keeper.current().await, Ok(Some(acme())));
    let shares = keeper.with_shares(1, 1).await.unwrap().unwrap();
    assert_eq!((shares.link, shares.complete), (acme(), true));
    assert_eq!(keeper.unlink(&kai(), 1).await, Ok(2));

    let stale = LinkRefusal::Statement(StatementRefusal::Older);
    for (fault, said) in [
        (CANT_READ, NotLinked::OutcomeUnknown),
        (CANT_SAVE, NotLinked::OutcomeUnknown),
        (
            HOLDS_ANOTHER,
            NotLinked::Refused(LinkRefusal::OtherOrganization),
        ),
        (HOLDS_A_NEWER, NotLinked::Refused(stale)),
    ] {
        store.0.store(fault, Ordering::SeqCst);
        assert_eq!(link(keeper).await, Err(said));
    }
    assert!(keeper.unlink(&kai(), 1).await.is_err());
    store.0.store(CANT_READ, Ordering::SeqCst);
    assert!(keeper.current().await.is_err());
    assert!(keeper.with_shares(1, 1).await.is_err());

    store.0.store(WORKS, Ordering::SeqCst);
    let unreadable = Box::new(|_: Option<&OrgLink>| Err(NotLinked::HeldLinkUnreadable));
    let refused = keeper.link(unreadable, &kai(), 1).await;
    assert_eq!(refused, Err(NotLinked::HeldLinkUnreadable));
}
