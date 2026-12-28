use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use nessa_auth::adapters::guest_roster::GuestRoster;
use nessa_auth::{
    application::group_admin::GroupClosure, application::group_admin::GroupClosureReader,
};
use nessa_auth::{
    application::org_link::OrgLink, application::org_link::OrgLinkParts,
    application::org_link::OrgLinks,
};
use nessa_auth::{
    application::ports::AccessError, application::ports::Clock, application::ports::PortFuture,
};
use nessa_auth::{
    application::session::EnterGuestSession, application::session::GuestEntry,
    application::session::SessionEvent, application::session::SessionJournal,
    application::session::SessionRecord,
};
use nessa_auth::{domain::org_statement::OrgStatement, domain::org_statement::StatementBody};
use nessa_auth::{
    domain::AudienceId, domain::CredentialId, domain::OrganizationId, domain::PrincipalId,
};
use nessa_auth_pairing::adapters::pairing::NativeIdentity;
use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_pairing::{adapters::org_statement::open, adapters::org_statement::seal};
use nessa_contract_people::methods::GuestsRefresh;
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::Caller;
use nessa_gateway_people::{GuestSessionArea, GuestSessions};
use serde_json::{json, Value};
use zeroize::Zeroizing;

const NOW: u64 = 1_000_000;
const LIFE: u64 = 60_000;
const SIGNER: u8 = 1;
const HERE: u8 = 9;
const GUEST: u8 = 5;

fn identity(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap()
}

fn key(seed: u8) -> DeviceKey {
    DeviceKey::new(identity(seed).public_key())
}

fn org(id: &str) -> OrganizationId {
    OrganizationId::new(id).unwrap()
}

#[derive(Clone, Copy)]
struct Vouched {
    signer: u8,
    guest: u8,
    gateway: u8,
    issued: u64,
}

const FIRST: Vouched = Vouched {
    signer: SIGNER,
    guest: GUEST,
    gateway: HERE,
    issued: NOW,
};

const NEXT: Vouched = Vouched {
    issued: NOW + 1,
    ..FIRST
};

impl Vouched {
    fn sealed(self) -> String {
        let statement = OrgStatement::new(
            org("acme"),
            key(self.signer),
            self.issued,
            self.issued + LIFE,
            StatementBody::GuestSession {
                person: PrincipalId::new("grace").unwrap(),
                guest_key: key(self.guest),
                gateway_key: key(self.gateway),
                groups: Vec::new(),
                registry_revision: 1,
            },
        );
        seal(&statement.unwrap(), &identity(self.signer)).unwrap()
    }
}

struct At(AtomicU64);

impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct NoGroups;

impl GroupClosureReader for NoGroups {
    fn closure(&self, _: &OrganizationId, _: &PrincipalId) -> Result<GroupClosure, AccessError> {
        Err(AccessError::Unavailable)
    }
}

struct Links(Mutex<Result<Option<OrgLink>, AccessError>>);

impl OrgLinks for Links {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError> {
        let link = self.0.lock().unwrap().clone();
        Box::pin(async move { link })
    }
}

#[derive(Default)]
struct Journal {
    broken: Mutex<bool>,
    kept: Mutex<Vec<SessionEvent>>,
}

impl SessionJournal for Journal {
    fn record(&self, record: SessionRecord) -> PortFuture<'_, ()> {
        Box::pin(async move {
            if *self.broken.lock().unwrap() {
                return Err(AccessError::Unavailable);
            }
            self.kept.lock().unwrap().push(record.event);
            Ok(())
        })
    }
}

struct World {
    clock: Arc<At>,
    links: Arc<Links>,
    journal: Arc<Journal>,
    sessions: Arc<GuestSessions>,
    guest: Caller,
}

impl World {
    async fn new() -> Self {
        let clock = Arc::new(At(AtomicU64::new(NOW)));
        let link = OrgLink::restore(OrgLinkParts {
            organization: org("acme"),
            organization_name: "Acme".to_owned(),
            keys: vec![key(SIGNER)],
            registration: "sealed".to_owned(),
            registration_issued_at_ms: NOW,
            registered_until_ms: NOW + LIFE,
            relay: None,
        });
        let link = link.unwrap();
        let links = Arc::new(Links(Mutex::new(Ok(Some(link)))));
        let journal = Arc::new(Journal::default());
        let roster = GuestRoster::new(org("here"), Arc::new(NoGroups), clock.clone());
        let sessions = Arc::new(GuestSessions {
            roster: Arc::new(roster),
            this_gateway: key(HERE),
            organization: org("here"),
            audience: AudienceId::new("gateway").unwrap(),
            links: links.clone(),
            journal: journal.clone(),
            clock: clock.clone(),
        });
        let guest = sessions.clone();
        let roster = guest.roster.clone();
        let entered = roster.transact(move |transition| async move {
            let ticket = guest.roster.mint(&transition, &key(GUEST)).unwrap();
            let enter = EnterGuestSession {
                links: guest.links.as_ref(),
                clock: guest.clock.as_ref(),
                this_gateway: &guest.this_gateway,
                organization: &guest.organization,
                audience: &guest.audience,
                journal: guest.journal.as_ref(),
                held: guest.roster.as_ref(),
            };
            let statement = open(&FIRST.sealed()).unwrap();
            let credential = CredentialId::new("way-in").unwrap();
            let session = enter
                .execute(&statement, &key(GUEST), GuestEntry::New(&credential))
                .await
                .unwrap();
            guest.roster.hold(&transition, ticket, session).1
        });
        let guest = owner(entered.await.identity().clone());
        Self {
            clock,
            links,
            journal,
            sessions,
            guest,
        }
    }

    async fn refresh(&self, statement: String) -> Result<Value, Said> {
        let area = GuestSessionArea {
            sessions: Some(self.sessions.clone()),
            visitors: None,
        };
        ask::<GuestsRefresh>(&area, &self.guest, json!({ "statement": statement })).await
    }

    fn held_until(&self) -> Option<u64> {
        let held = self
            .sessions
            .roster
            .current_by_credential(self.guest.credential());
        held.map(|held| held.until_ms())
    }
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

#[tokio::test]
async fn a_guest_stays_on_with_a_newer_statement() {
    let world = World::new().await;
    let refreshed = world.refresh(NEXT.sealed()).await;
    assert_eq!(refreshed.unwrap(), json!({ "untilMs": NOW + 1 + LIFE }));
    assert_eq!(world.held_until(), Some(NOW + 1 + LIFE));
    let kept = world.journal.kept.lock().unwrap();
    assert_eq!(*kept, [SessionEvent::Entered, SessionEvent::Refreshed]);
}

#[tokio::test]
async fn a_statement_that_does_not_fit_leaves_the_session_as_it_was() {
    let world = World::new().await;
    for (statement, code) in [
        ("nonsense".to_owned(), "statement_malformed"),
        (FIRST.sealed(), "statement_older"),
        (
            Vouched { signer: 2, ..NEXT }.sealed(),
            "statement_unknown_signer",
        ),
        (
            Vouched { gateway: 8, ..NEXT }.sealed(),
            "statement_other_gateway",
        ),
        (Vouched { guest: 6, ..NEXT }.sealed(), "statement_other_key"),
    ] {
        assert_eq!(world.refresh(statement).await, nothing(code));
        assert_eq!(world.held_until(), Some(NOW + LIFE));
    }
    let kept = world.journal.kept.lock().unwrap();
    let told = kept[1..].iter().map(|event| match event {
        SessionEvent::Refused(code) => *code,
        other => panic!("not a refusal: {other:?}"),
    });
    let told: Vec<_> = told.collect();
    assert_eq!(
        told,
        [
            "statement_older",
            "statement_other_gateway",
            "statement_other_key"
        ]
    );
}

#[tokio::test]
async fn an_ended_session_is_not_brought_back() {
    let world = World::new().await;
    let link = std::mem::replace(&mut *world.links.0.lock().unwrap(), Ok(None));
    assert_eq!(world.refresh(NEXT.sealed()).await, nothing("guest_ended"));
    *world.links.0.lock().unwrap() = link;
    world.clock.0.store(NOW + LIFE, Ordering::SeqCst);
    let late = Vouched {
        issued: NOW + LIFE,
        ..FIRST
    };
    assert_eq!(world.refresh(late.sealed()).await, nothing("guest_ended"));
    assert_eq!(world.held_until(), None);
}

#[tokio::test]
async fn nothing_is_refreshed_that_could_not_be_checked_or_written_down() {
    let world = World::new().await;
    *world.journal.broken.lock().unwrap() = true;
    let unwritten = world.refresh(NEXT.sealed()).await;
    assert_eq!(unwritten, nothing("unavailable"));
    *world.journal.broken.lock().unwrap() = false;
    *world.links.0.lock().unwrap() = Err(AccessError::Unavailable);
    let unread = world.refresh(NEXT.sealed()).await;
    assert_eq!(unread, nothing("unavailable"));
    assert_eq!(world.held_until(), Some(NOW + LIFE));
}

#[tokio::test]
async fn only_a_guest_refreshes_a_visit() {
    let mut world = World::new().await;
    let guest = std::mem::replace(&mut world.guest, owner(person("ada", "here")));
    assert_eq!(world.refresh(NEXT.sealed()).await, nothing("not_a_guest"));
    let area = GuestSessionArea {
        sessions: None,
        visitors: None,
    };
    let params = json!({ "statement": NEXT.sealed() });
    let refused = ask::<GuestsRefresh>(&area, &guest, params).await;
    assert_eq!(refused, nothing("unavailable"));
}
