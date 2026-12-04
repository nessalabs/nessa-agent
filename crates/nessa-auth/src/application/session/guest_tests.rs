use super::*;
use crate::application::{
    org_link::{OrgLink, OrgLinkParts},
    ports::PortFuture,
};
use crate::domain::{
    org_statement::{OrgStatement, StatementBody},
    GroupId,
};
use std::{
    future::Future,
    sync::Mutex,
    task::{Context, Poll, Waker},
};

const NOW: u64 = 1_000_000;

fn ready<T>(future: impl Future<Output = T>) -> T {
    match std::pin::pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("pending"),
    }
}

fn key(byte: u8) -> DeviceKey {
    DeviceKey::new([byte; DeviceKey::LENGTH])
}

struct Linked(Option<OrgLink>);
impl OrgLinks for Linked {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError> {
        let link = self.0.clone();
        Box::pin(async move { Ok(link) })
    }
}

struct Now;
impl Clock for Now {
    fn unix_milliseconds(&self) -> u64 {
        NOW
    }
}

fn acme() -> Linked {
    Linked(OrgLink::restore(OrgLinkParts {
        organization: OrganizationId::new("acme").unwrap(),
        organization_name: "Acme".to_owned(),
        keys: vec![key(1)],
        registration: "sealed".to_owned(),
        registration_issued_at_ms: 1,
        registered_until_ms: 2,
        relay: None,
    }))
}

fn statement(issued: u64, revision: u64) -> VerifiedStatement {
    VerifiedStatement::signature_checked(
        OrgStatement::new(
            OrganizationId::new("acme").unwrap(),
            key(1),
            issued,
            issued + 60_000,
            StatementBody::GuestSession {
                person: PrincipalId::new("kai").unwrap(),
                guest_key: key(5),
                gateway_key: key(9),
                groups: vec![GroupId::new("platform").unwrap()],
                registry_revision: revision,
            },
        )
        .unwrap(),
        String::new(),
    )
}

#[derive(Default)]
struct Journal {
    records: Mutex<Vec<SessionRecord>>,
    broken: bool,
}
impl SessionJournal for Journal {
    fn record(&self, record: SessionRecord) -> PortFuture<'_, ()> {
        let result = if self.broken {
            Err(AccessError::Unavailable)
        } else {
            self.records.lock().unwrap().push(record);
            Ok(())
        };
        Box::pin(async move { result })
    }
}

impl Journal {
    fn events(&self) -> Vec<SessionEvent> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .map(|record| record.event)
            .collect()
    }
}

#[derive(Default)]
struct Held(Option<GuestSessionFacts>);
impl HeldGuests for Held {
    fn held_facts(&self, _: &PrincipalId) -> Option<GuestSessionFacts> {
        self.0.clone()
    }
}

fn enter(
    links: &Linked,
    statement: &VerifiedStatement,
    proved: u8,
    held: Option<&GuestSession>,
) -> Result<GuestSession, GuestRefusal> {
    enter_into(&Journal::default(), links, statement, proved, held)
}

fn enter_into(
    journal: &Journal,
    links: &Linked,
    statement: &VerifiedStatement,
    proved: u8,
    held: Option<&GuestSession>,
) -> Result<GuestSession, GuestRefusal> {
    enter_beside(&Held::default(), journal, links, statement, proved, held)
}

fn enter_beside(
    others: &Held,
    journal: &Journal,
    links: &Linked,
    statement: &VerifiedStatement,
    proved: u8,
    held: Option<&GuestSession>,
) -> Result<GuestSession, GuestRefusal> {
    let ticket = CredentialId::new(format!("guest:{}.1", key(proved).hex())).unwrap();
    let entry = held.map_or(GuestEntry::New(&ticket), GuestEntry::Refresh);
    ready(
        EnterGuestSession {
            links,
            clock: &Now,
            this_gateway: &key(9),
            organization: &OrganizationId::new("personal").unwrap(),
            audience: &AudienceId::new("gateway-p").unwrap(),
            journal,
            held: others,
        }
        .execute(statement, &key(proved), entry),
    )
}

#[test]
fn a_guest_enters_as_the_org_qualified_person_of_this_gateways_organization() {
    let session = enter(&acme(), &statement(NOW, 3), 5, None).unwrap();
    let context = session.identity().context();
    assert_eq!(context.principal_id().as_str(), "org:acme/kai");
    assert_eq!(context.organization_id().as_str(), "personal");
    assert_eq!(
        context.credential_id().as_str(),
        format!("guest:{}.1", key(5).hex())
    );
    assert_eq!(session.identity().expires_at(), Some((NOW + 60_000) / 1000));
    assert_eq!(session.facts().qualified_groups(), ["org:acme/platform"]);
}

#[test]
fn an_unlinked_gateway_admits_no_guest() {
    assert_eq!(
        enter(&Linked(None), &statement(NOW, 3), 5, None),
        Err(GuestRefusal::NotLinked)
    );
}

#[test]
fn a_refresh_must_be_newer_and_for_the_same_key() {
    let held = enter(&acme(), &statement(NOW, 3), 5, None).unwrap();
    assert_eq!(
        enter(&acme(), &statement(NOW, 3), 5, Some(&held)),
        Err(GuestRefusal::Statement(StatementRefusal::Older))
    );
    assert_eq!(
        enter(&acme(), &statement(NOW, 4), 6, Some(&held)),
        Err(GuestRefusal::Statement(StatementRefusal::OtherKey))
    );
    assert!(enter(&acme(), &statement(NOW, 4), 5, Some(&held)).is_ok());
}

fn foreign(issued: u64) -> VerifiedStatement {
    VerifiedStatement::signature_checked(
        OrgStatement::new(
            OrganizationId::new("acme").unwrap(),
            key(2),
            issued,
            issued + 60_000,
            StatementBody::GuestSession {
                person: PrincipalId::new("kai").unwrap(),
                guest_key: key(5),
                gateway_key: key(9),
                groups: vec![],
                registry_revision: 3,
            },
        )
        .unwrap(),
        String::new(),
    )
}

#[test]
fn entry_refresh_and_signed_refusals_are_journaled_before_they_are_answered() {
    let journal = Journal::default();
    let held = enter_into(&journal, &acme(), &statement(NOW, 3), 5, None).unwrap();
    enter_into(&journal, &acme(), &statement(NOW, 4), 5, Some(&held)).unwrap();
    assert_eq!(
        enter_into(&journal, &acme(), &statement(NOW, 4), 6, None),
        Err(GuestRefusal::Statement(StatementRefusal::OtherKey))
    );
    assert_eq!(
        journal.events(),
        [
            SessionEvent::Entered,
            SessionEvent::Refreshed,
            SessionEvent::Refused(StatementRefusal::OtherKey.as_str()),
        ]
    );
    let records = journal.records.lock().unwrap().clone();
    let session = held.identity().context().credential_id();
    assert_eq!(records[0].session, session.as_str());
    assert_eq!(records[1].session, session.as_str());
    assert!(records
        .iter()
        .all(|record| record.kind == SessionKind::Guest));
    let entered = records[0].guest.clone().unwrap();
    assert_eq!(entered.groups, held.facts().groups());
    assert!(!entered.groups.is_empty());
    assert_eq!(
        records[2].principal.as_ref().map(PrincipalId::as_str),
        Some("org:acme/kai")
    );
    let refused = records[2].guest.clone().unwrap();
    assert_eq!(refused.person.as_str(), "kai");
    assert_eq!(refused.guest_key, key(5));
    assert_eq!(refused.registry_revision, 4);
}

#[test]
fn a_statement_the_linked_org_did_not_sign_is_refused_without_a_record() {
    let journal = Journal::default();
    assert_eq!(
        enter_into(&journal, &acme(), &foreign(NOW), 5, None),
        Err(GuestRefusal::Statement(StatementRefusal::UnknownSigner))
    );
    assert!(journal.events().is_empty());
}

#[test]
fn no_session_opens_when_its_record_cannot_be_kept() {
    let journal = Journal {
        broken: true,
        ..Journal::default()
    };
    assert_eq!(
        enter_into(&journal, &acme(), &statement(NOW, 3), 5, None),
        Err(GuestRefusal::Unavailable)
    );
}

#[test]
fn the_socket_deadline_never_ends_before_the_statement() {
    let statement = VerifiedStatement::signature_checked(
        OrgStatement::new(
            OrganizationId::new("acme").unwrap(),
            key(1),
            NOW,
            NOW + 60_500,
            StatementBody::GuestSession {
                person: PrincipalId::new("kai").unwrap(),
                guest_key: key(5),
                gateway_key: key(9),
                groups: vec![],
                registry_revision: 3,
            },
        )
        .unwrap(),
        String::new(),
    );
    let session = enter(&acme(), &statement, 5, None).unwrap();
    let deadline = session.identity().expires_at().unwrap();
    assert!(deadline * 1000 >= NOW + 60_500);
    assert!(deadline * 1000 < NOW + 61_500);
}

#[test]
fn a_new_session_never_rolls_back_the_persons_newer_held_statement() {
    let newer = enter(&acme(), &statement(NOW, 4), 5, None).unwrap();
    let others = Held(Some(newer.facts().clone()));
    let journal = Journal::default();
    assert_eq!(
        enter_beside(&others, &journal, &acme(), &statement(NOW, 3), 5, None),
        Err(GuestRefusal::Statement(StatementRefusal::Older))
    );
    assert_eq!(
        journal.events(),
        [SessionEvent::Refused(StatementRefusal::Older.as_str())]
    );
    assert!(enter_beside(&others, &journal, &acme(), &statement(NOW, 4), 5, None).is_ok());
}
