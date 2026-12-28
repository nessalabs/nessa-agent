use super::*;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_ports::application::org_link::OrgLinkParts;
use nessa_auth_ports::domain::OrganizationId;
use std::sync::Mutex;

#[derive(Default)]
struct Links {
    link: Mutex<Option<OrgLink>>,
    broken: Mutex<bool>,
}

impl OrgLinkStore for Links {
    fn held_org_link(&self) -> ConversationFuture<'_, Option<HeldOrgLink>> {
        let read = if *self.broken.lock().unwrap() {
            Err(ConversationError::Metadata)
        } else {
            Ok(self.link.lock().unwrap().clone().map(|link| HeldOrgLink {
                link,
                linked_by: PrincipalId::new("owner").unwrap(),
            }))
        };
        Box::pin(async move { read })
    }

    fn org_link_shares(&self, _: u64, _: usize) -> ConversationFuture<'_, Option<OrgLinkShares>> {
        let link = self.link.lock().unwrap().clone();
        Box::pin(async move {
            Ok(link.map(|link| OrgLinkShares {
                link,
                shared_with: Vec::new(),
                complete: true,
            }))
        })
    }

    fn link_org<'a>(
        &'a self,
        link: OrgLink,
        _: &'a PrincipalId,
        _: u64,
    ) -> ConversationFuture<'a, ()> {
        *self.link.lock().unwrap() = Some(link);
        Box::pin(async { Ok(()) })
    }

    fn unlink_org<'a>(&'a self, _: &'a PrincipalId, _: u64) -> ConversationFuture<'a, usize> {
        *self.link.lock().unwrap() = None;
        Box::pin(async { Ok(0) })
    }
}

fn link(relay: Option<&str>, registration: &str) -> OrgLink {
    OrgLink::restore(OrgLinkParts {
        organization: OrganizationId::new("acme").unwrap(),
        organization_name: "Acme".to_owned(),
        keys: vec![DeviceKey::new([7; DeviceKey::LENGTH])],
        registration: registration.to_owned(),
        registration_issued_at_ms: 1,
        registered_until_ms: 2,
        relay: relay.map(str::to_owned),
    })
    .unwrap()
}

fn serving(relay: &str, registration: &str) -> Option<OrgRelayServe> {
    Some(OrgRelayServe {
        relay: relay.to_owned(),
        registration: registration.to_owned(),
    })
}

#[tokio::test]
async fn the_relay_follows_the_stored_link_through_link_replacement_and_unlink() {
    let store = Arc::new(Links::default());
    *store.link.lock().unwrap() = Some(link(Some("relay.acme:443"), "r1"));
    let relay = OrgRelayWatch::new();
    let links = PublishedOrgLinks::open(store.clone(), relay.clone())
        .await
        .unwrap();
    let serve = relay.watch();
    assert_eq!(*serve.borrow(), serving("relay.acme:443", "r1"));
    let owner = PrincipalId::new("owner").unwrap();
    links
        .link_org(link(Some("relay2.acme:443"), "r2"), &owner, 3)
        .await
        .unwrap();
    assert_eq!(*serve.borrow(), serving("relay2.acme:443", "r2"));
    links.link_org(link(None, "r3"), &owner, 4).await.unwrap();
    assert_eq!(*serve.borrow(), None);
    links
        .link_org(link(Some("relay.acme:443"), "r4"), &owner, 5)
        .await
        .unwrap();
    links.unlink_org(&owner, 6).await.unwrap();
    assert_eq!(*serve.borrow(), None);
}

#[tokio::test]
async fn an_unreadable_link_stops_the_relay() {
    let store = Arc::new(Links::default());
    let relay = OrgRelayWatch::new();
    let links = PublishedOrgLinks::open(store.clone(), relay.clone())
        .await
        .unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    links
        .link_org(link(Some("relay.acme:443"), "r1"), &owner, 3)
        .await
        .unwrap();
    assert!(relay.watch().borrow().is_some());
    *store.broken.lock().unwrap() = true;
    let _ = links.unlink_org(&owner, 4).await;
    assert_eq!(*relay.watch().borrow(), None);
}
