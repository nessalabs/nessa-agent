use super::*;
use nessa_auth::application::org_link::OrgLinkParts;
use nessa_auth::{application::ports::AccessError, application::ports::PortFuture};
use nessa_auth::{domain::org_statement::OrgStatement, domain::org_statement::StatementBody};
use nessa_auth::{domain::GroupId, domain::OrganizationId};
use nessa_auth_pairing::adapters::pairing::NativeIdentity;
use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
use nessa_auth_pairing::{adapters::org_statement::open, adapters::org_statement::seal};
use std::sync::atomic::{AtomicU64, Ordering};
use zeroize::Zeroizing;

const NOW: u64 = 1_000_000;

fn identity(byte: u8) -> Arc<NativeIdentity> {
    Arc::new(NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([byte; 32]))).unwrap())
}

fn org() -> Arc<NativeIdentity> {
    identity(1)
}

fn guest() -> Arc<NativeIdentity> {
    identity(2)
}

fn laptop() -> DeviceKey {
    identity(3).device_key()
}

fn personal(byte: u8) -> DeviceKey {
    DeviceKey::new([byte; DeviceKey::LENGTH])
}

fn acme() -> OrganizationId {
    OrganizationId::new("acme").unwrap()
}

fn kai() -> PrincipalId {
    PrincipalId::new("kai").unwrap()
}

struct Linked(Option<OrgLink>, PrincipalId);

impl HeldLinks for Linked {
    fn held(&self) -> PortFuture<'_, Option<HeldLink>, AccessError> {
        let held = self.0.clone().map(|link| HeldLink {
            link,
            linked_by: self.1.clone(),
        });
        Box::pin(async move { Ok(held) })
    }
}

fn owner() -> PrincipalId {
    PrincipalId::new("owner").unwrap()
}

fn linked_with(relay: Option<&str>) -> Linked {
    linked_as(relay, kai())
}

fn linked_as(relay: Option<&str>, person: PrincipalId) -> Linked {
    linked_by(relay, person, owner())
}

fn linked_by(relay: Option<&str>, person: PrincipalId, by: PrincipalId) -> Linked {
    let registration = OrgStatement::new(
        acme(),
        org().device_key(),
        NOW - 1_000,
        NOW + 60_000,
        StatementBody::GatewayRegistration {
            gateway_key: laptop(),
            owner: person,
        },
    )
    .unwrap();
    Linked(
        OrgLink::restore(OrgLinkParts {
            organization: acme(),
            organization_name: "Acme".to_owned(),
            keys: vec![org().device_key()],
            registration: seal(&registration, org().as_ref()).unwrap(),
            registration_issued_at_ms: NOW - 1_000,
            registered_until_ms: NOW + 60_000,
            relay: relay.map(str::to_owned),
        }),
        by,
    )
}

fn linked() -> Linked {
    linked_with(Some("relay.acme:7443"))
}

struct Statement {
    person: PrincipalId,
    guest_key: DeviceKey,
    gateway: DeviceKey,
    issued: u64,
    until: u64,
    revision: u64,
}

impl Statement {
    fn for_gateway(gateway: DeviceKey) -> Self {
        Self {
            person: kai(),
            guest_key: guest().device_key(),
            gateway,
            issued: NOW - 1_000,
            until: NOW + 60_000,
            revision: 1,
        }
    }

    fn sealed(self) -> String {
        let statement = OrgStatement::new(
            acme(),
            org().device_key(),
            self.issued,
            self.until,
            StatementBody::GuestSession {
                person: self.person,
                guest_key: self.guest_key,
                gateway_key: self.gateway,
                groups: vec![GroupId::new("platform").unwrap()],
                registry_revision: self.revision,
            },
        )
        .unwrap();
        seal(&statement, org().as_ref()).unwrap()
    }
}

struct Wall(AtomicU64);

impl Clock for Wall {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct NoDial;

impl GuestDialer for NoDial {
    fn dial(&self, _: GuestRoute) -> BoxFuture<'static, Result<GuestLink, DialFailure>> {
        Box::pin(async { Err(DialFailure::Unreachable) })
    }
}

fn bridges() -> (GuestBridges, Arc<Wall>) {
    let wall = Arc::new(Wall(AtomicU64::new(NOW)));
    (
        GuestBridges::new(
            guest().device_key(),
            open,
            wall.clone(),
            Arc::new(NoDial),
            Arc::new(nessa_auth_adapters::cedar::guest_bridge::CedarLinkUsePolicy::new().unwrap()),
        ),
        wall,
    )
}

#[tokio::test]
async fn an_unlinked_gateway_or_a_link_without_a_relay_answers_not_linked() {
    let (bridges, _) = bridges();
    let sealed = Statement::for_gateway(personal(9)).sealed();
    for links in [Linked(None, owner()), linked_with(None)] {
        assert_eq!(
            bridges.key(&links, &owner()).await,
            Err(DialRefusal::NotLinked)
        );
        assert_eq!(
            bridges
                .dial(&links, &owner(), personal(9), sealed.clone())
                .await,
            Err(DialRefusal::NotLinked)
        );
        assert_eq!(
            bridges.hang_up(&links, &personal(9), &owner()).await,
            Err(DialRefusal::NotLinked)
        );
        assert!(bridges
            .open_bridge(&links, &owner(), &personal(9))
            .await
            .is_err());
    }
    assert_eq!(
        bridges.key(&linked(), &owner()).await,
        Ok(guest().device_key())
    );
}

#[tokio::test]
async fn a_dial_takes_only_a_live_statement_for_this_link_person_guest_key_and_gateway() {
    let (bridges, _) = bridges();
    let links = linked();
    let cases = [
        (
            Statement {
                person: PrincipalId::new("mia").unwrap(),
                ..Statement::for_gateway(personal(9))
            },
            StatementRefusal::OtherKey,
        ),
        (
            Statement {
                guest_key: personal(4),
                ..Statement::for_gateway(personal(9))
            },
            StatementRefusal::OtherKey,
        ),
        (
            Statement {
                gateway: personal(8),
                ..Statement::for_gateway(personal(9))
            },
            StatementRefusal::OtherGateway,
        ),
        (
            Statement {
                issued: NOW - 120_000,
                until: NOW - 60_000,
                ..Statement::for_gateway(personal(9))
            },
            StatementRefusal::Expired,
        ),
    ];
    for (statement, refusal) in cases {
        assert_eq!(
            bridges
                .dial(&links, &owner(), personal(9), statement.sealed())
                .await,
            Err(DialRefusal::Statement(refusal))
        );
    }
    assert_eq!(bridges.held(), 0);
    assert_eq!(
        bridges
            .dial(
                &links,
                &owner(),
                personal(9),
                Statement::for_gateway(personal(9)).sealed()
            )
            .await,
        Ok(())
    );
    assert_eq!(bridges.held(), 1);
}

#[tokio::test]
async fn an_older_statement_answers_but_the_newer_one_stays_held() {
    let (bridges, _) = bridges();
    let links = linked();
    let newer = Statement {
        revision: 2,
        ..Statement::for_gateway(personal(9))
    }
    .sealed();
    bridges
        .dial(&links, &owner(), personal(9), newer.clone())
        .await
        .unwrap();
    bridges
        .dial(
            &links,
            &owner(),
            personal(9),
            Statement::for_gateway(personal(9)).sealed(),
        )
        .await
        .unwrap();
    let lease = bridges
        .open_bridge(&links, &owner(), &personal(9))
        .await
        .unwrap();
    assert_eq!(lease.route.statement, newer);
    assert_eq!(lease.route.relay, "relay.acme:7443");
    assert_eq!(lease.route.gateway, personal(9));
}

#[tokio::test]
async fn a_newer_statement_refreshes_the_open_bridge_and_a_full_queue_ends_it() {
    let (bridges, _) = bridges();
    let links = linked();
    bridges
        .dial(
            &links,
            &owner(),
            personal(9),
            Statement::for_gateway(personal(9)).sealed(),
        )
        .await
        .unwrap();
    let mut lease = bridges
        .open_bridge(&links, &owner(), &personal(9))
        .await
        .unwrap();
    let mut sent = Vec::new();
    for revision in 2..(2 + REFRESHES_WAITING as u64) {
        let sealed = Statement {
            revision,
            ..Statement::for_gateway(personal(9))
        }
        .sealed();
        sent.push(sealed.clone());
        bridges
            .dial(&links, &owner(), personal(9), sealed)
            .await
            .unwrap();
    }
    assert_eq!(*lease.ended.borrow(), None);
    for sealed in &sent {
        assert_eq!(lease.refreshes.try_recv().ok().as_ref(), Some(sealed));
    }
    for revision in 10..(11 + REFRESHES_WAITING as u64) {
        let sealed = Statement {
            revision,
            ..Statement::for_gateway(personal(9))
        }
        .sealed();
        bridges
            .dial(&links, &owner(), personal(9), sealed)
            .await
            .unwrap();
    }
    assert_eq!(*lease.ended.borrow(), Some(BridgeEnd::RefreshRefused));
}

#[tokio::test]
async fn a_second_bridge_replaces_the_first_and_its_close_does_not_clear_the_second() {
    let (bridges, _) = bridges();
    let links = linked();
    bridges
        .dial(
            &links,
            &owner(),
            personal(9),
            Statement::for_gateway(personal(9)).sealed(),
        )
        .await
        .unwrap();
    let first = bridges
        .open_bridge(&links, &owner(), &personal(9))
        .await
        .unwrap();
    let second = bridges
        .open_bridge(&links, &owner(), &personal(9))
        .await
        .unwrap();
    assert_eq!(*first.ended.borrow(), Some(BridgeEnd::Replaced));
    assert_eq!(*second.ended.borrow(), None);
    bridges.bridge_closed(&personal(9), first.id);
    bridges.refresh_refused(&personal(9), first.id);
    assert_eq!(*second.ended.borrow(), None);
    bridges.refresh_refused(&personal(9), second.id);
    assert_eq!(*second.ended.borrow(), Some(BridgeEnd::RefreshRefused));
}

#[tokio::test]
async fn hang_up_ends_the_bridge_and_no_bridge_opens_without_a_dial() {
    let (bridges, _) = bridges();
    let links = linked();
    assert!(bridges
        .open_bridge(&links, &owner(), &personal(9))
        .await
        .is_err());
    bridges
        .dial(
            &links,
            &owner(),
            personal(9),
            Statement::for_gateway(personal(9)).sealed(),
        )
        .await
        .unwrap();
    let lease = bridges
        .open_bridge(&links, &owner(), &personal(9))
        .await
        .unwrap();
    bridges
        .hang_up(&links, &personal(9), &owner())
        .await
        .unwrap();
    assert_eq!(
        *lease.ended.borrow(),
        Some(BridgeEnd::HungUp { by: owner() })
    );
    assert_eq!(bridges.held(), 0);
    assert!(bridges
        .open_bridge(&links, &owner(), &personal(9))
        .await
        .is_err());
}

#[tokio::test]
async fn an_expired_dial_opens_no_bridge_and_is_swept_unless_a_bridge_holds_it() {
    let (bridges, wall) = bridges();
    let links = linked();
    bridges
        .dial(
            &links,
            &owner(),
            personal(9),
            Statement::for_gateway(personal(9)).sealed(),
        )
        .await
        .unwrap();
    bridges
        .dial(
            &links,
            &owner(),
            personal(8),
            Statement::for_gateway(personal(8)).sealed(),
        )
        .await
        .unwrap();
    let held = bridges
        .open_bridge(&links, &owner(), &personal(8))
        .await
        .unwrap();
    wall.0.store(NOW + 60_000, Ordering::SeqCst);
    assert!(bridges
        .open_bridge(&links, &owner(), &personal(9))
        .await
        .is_err());
    assert_eq!(bridges.held(), 1);
    assert!(bridges
        .open_bridge(&links, &owner(), &personal(8))
        .await
        .is_err());
    assert_eq!(*held.ended.borrow(), None);
    bridges.bridge_closed(&personal(8), held.id);
    assert!(bridges
        .open_bridge(&links, &owner(), &personal(8))
        .await
        .is_err());
    assert_eq!(bridges.held(), 0);
}

#[tokio::test]
async fn dials_past_the_limit_answer_capacity_and_a_held_gateway_still_refreshes() {
    let (bridges, _) = bridges();
    let links = linked();
    for byte in 0..MAX_GUEST_DIALS as u8 {
        let gateway = personal(100 + byte);
        bridges
            .dial(
                &links,
                &owner(),
                gateway,
                Statement::for_gateway(gateway).sealed(),
            )
            .await
            .unwrap();
    }
    assert_eq!(
        bridges
            .dial(
                &links,
                &owner(),
                personal(9),
                Statement::for_gateway(personal(9)).sealed()
            )
            .await,
        Err(DialRefusal::Capacity)
    );
    let held = personal(100);
    assert_eq!(
        bridges
            .dial(
                &links,
                &owner(),
                held,
                Statement {
                    revision: 2,
                    ..Statement::for_gateway(held)
                }
                .sealed()
            )
            .await,
        Ok(())
    );
}

#[tokio::test]
async fn a_link_that_ends_or_names_another_person_drops_every_dial_and_ends_its_bridge() {
    let (bridges, _) = bridges();
    let links = linked();
    for (relink, label) in [
        (Linked(None, owner()), "unlinked"),
        (
            linked_as(Some("relay.acme:7443"), PrincipalId::new("mia").unwrap()),
            "relinked as another person",
        ),
        (
            linked_by(
                Some("relay.acme:7443"),
                kai(),
                PrincipalId::new("admin").unwrap(),
            ),
            "relinked by another of this gateway's people",
        ),
    ] {
        bridges
            .dial(
                &links,
                &owner(),
                personal(9),
                Statement::for_gateway(personal(9)).sealed(),
            )
            .await
            .unwrap();
        let lease = bridges
            .open_bridge(&links, &owner(), &personal(9))
            .await
            .unwrap();
        bridges.follow_link(&relink).await;
        assert_eq!(*lease.ended.borrow(), Some(BridgeEnd::Unlinked), "{label}");
        assert_eq!(bridges.held(), 0, "{label}");
        assert!(
            bridges
                .open_bridge(&relink, &owner(), &personal(9))
                .await
                .is_err(),
            "{label}"
        );
    }
}

#[tokio::test]
async fn only_the_person_who_linked_this_gateway_holds_its_key_dials_and_bridges() {
    let (bridges, _) = bridges();
    let links = linked();
    let admin = PrincipalId::new("admin").unwrap();
    bridges
        .dial(
            &links,
            &owner(),
            personal(9),
            Statement::for_gateway(personal(9)).sealed(),
        )
        .await
        .unwrap();
    assert_eq!(
        bridges.key(&links, &admin).await,
        Err(DialRefusal::NotTheLinker)
    );
    assert_eq!(
        bridges
            .dial(
                &links,
                &admin,
                personal(9),
                Statement::for_gateway(personal(9)).sealed(),
            )
            .await,
        Err(DialRefusal::NotTheLinker)
    );
    assert!(matches!(
        bridges.open_bridge(&links, &admin, &personal(9)).await,
        Err(DialRefusal::NotTheLinker)
    ));
    assert_eq!(
        bridges.hang_up(&links, &personal(9), &admin).await,
        Err(DialRefusal::NotTheLinker)
    );
    assert_eq!(bridges.held(), 1);
    assert!(bridges
        .open_bridge(&links, &owner(), &personal(9))
        .await
        .is_ok());
}
