use super::*;
use crate::application::{
    org_link::{OrgLink, OrgLinkParts, OrgLinks},
    ports::PortFuture,
    session::{EnterGuestSession, GuestSessionAudit, GuestSessionRecord},
};
use crate::domain::{
    org_statement::{OrgStatement, StatementBody, VerifiedStatement},
    pairing::DeviceKey,
    AudienceId,
};
use std::{
    future::Future,
    sync::atomic::{AtomicU64, Ordering},
    task::{Context, Poll, Waker},
};

const NOW: u64 = 1_000_000;

fn key(byte: u8) -> DeviceKey {
    DeviceKey::new([byte; DeviceKey::LENGTH])
}

struct Linked;
impl OrgLinks for Linked {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError> {
        Box::pin(async {
            Ok(OrgLink::restore(OrgLinkParts {
                organization: OrganizationId::new("acme").unwrap(),
                organization_name: "Acme".to_owned(),
                keys: vec![key(1)],
                registration: "sealed".to_owned(),
                registration_issued_at_ms: 1,
                registered_until_ms: 2,
                relay: None,
            }))
        })
    }
}

struct Unrecorded;
impl GuestSessionAudit for Unrecorded {
    fn record(&self, _: GuestSessionRecord) -> PortFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

struct Time(AtomicU64);
impl Clock for Time {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct Registry;
impl GroupClosureReader for Registry {
    fn closure(
        &self,
        _: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        if principal.as_str() == "saurav" {
            Ok(GroupClosure {
                revision: 1,
                groups: vec![GroupId::new("home").unwrap()],
            })
        } else {
            Err(AccessError::Denied)
        }
    }
}

fn personal() -> OrganizationId {
    OrganizationId::new("personal").unwrap()
}

fn guest(person: &str, guest: u8, revision: u64) -> GuestSession {
    let statement = VerifiedStatement::signature_checked(
        OrgStatement::new(
            OrganizationId::new("acme").unwrap(),
            key(1),
            NOW,
            NOW + 60_000,
            StatementBody::GuestSession {
                person: PrincipalId::new(person).unwrap(),
                guest_key: key(guest),
                gateway_key: key(9),
                groups: vec![GroupId::new("platform").unwrap()],
                registry_revision: revision,
            },
        )
        .unwrap(),
        String::new(),
    );
    let (clock, gateway, organization) = (Time(AtomicU64::new(NOW)), key(9), personal());
    let audience = AudienceId::new("gateway-p").unwrap();
    let proved = key(guest);
    let entry = EnterGuestSession {
        links: &Linked,
        clock: &clock,
        this_gateway: &gateway,
        organization: &organization,
        audience: &audience,
        audit: &Unrecorded,
    };
    let entered = match std::pin::pin!(entry.execute(&statement, &proved, None))
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(session) => session.unwrap(),
        Poll::Pending => panic!("pending"),
    };
    entered
}

fn roster() -> (GuestRoster, Arc<Time>) {
    let time = Arc::new(Time(AtomicU64::new(NOW)));
    (
        GuestRoster::new(personal(), Arc::new(Registry), time.clone()),
        time,
    )
}

fn kai() -> PrincipalId {
    PrincipalId::new("org:acme/kai").unwrap()
}

#[test]
fn a_held_guest_reaches_its_qualified_groups_until_expiry() {
    let (roster, time) = roster();
    assert_eq!(
        roster.closure(&personal(), &kai()),
        Err(AccessError::Denied)
    );
    let slot = roster.hold(roster.epoch(), guest("kai", 5, 3)).unwrap();
    let closure = roster.closure(&personal(), &kai()).unwrap();
    assert_eq!(closure.groups, [GroupId::new("org:acme/platform").unwrap()]);
    assert_eq!(roster.earliest_until_ms(), Some(NOW + 60_000));
    time.0.store(NOW + 60_000, Ordering::SeqCst);
    assert_eq!(
        roster.closure(&personal(), &kai()),
        Err(AccessError::InactiveMembership)
    );
    assert_eq!(roster.current(&slot), None);
}

#[test]
fn a_guest_is_read_only_for_this_gateways_organization() {
    let (roster, _) = roster();
    roster.hold(roster.epoch(), guest("kai", 5, 3)).unwrap();
    assert_eq!(
        roster.closure(&OrganizationId::new("other").unwrap(), &kai()),
        Err(AccessError::Denied)
    );
}

#[test]
fn registry_principals_are_answered_by_the_registry() {
    let (roster, _) = roster();
    assert_eq!(
        roster
            .closure(&personal(), &PrincipalId::new("saurav").unwrap())
            .unwrap()
            .revision,
        1
    );
}

#[test]
fn the_newest_session_of_a_person_replaces_the_older() {
    let (roster, _) = roster();
    let older = roster.hold(roster.epoch(), guest("kai", 5, 3)).unwrap();
    let newer = roster.hold(roster.epoch(), guest("kai", 6, 3)).unwrap();
    assert_eq!(roster.current(&older), None);
    assert!(!roster.refresh(&older, guest("kai", 5, 4)));
    roster.release(&older);
    assert!(roster.current(&newer).is_some());
    assert!(roster.refresh(&newer, guest("kai", 6, 4)));
    assert_eq!(roster.closure(&personal(), &kai()).unwrap().revision, 4);
}

#[test]
fn a_refresh_cannot_change_the_person_or_key() {
    let (roster, _) = roster();
    let slot = roster.hold(roster.epoch(), guest("kai", 5, 3)).unwrap();
    assert!(!roster.refresh(&slot, guest("kai", 6, 4)));
    assert!(!roster.refresh(&slot, guest("eve", 5, 4)));
}

#[test]
fn a_late_older_refresh_never_replaces_a_newer_one() {
    let (roster, _) = roster();
    let slot = roster.hold(roster.epoch(), guest("kai", 5, 3)).unwrap();
    let older = guest("kai", 5, 4);
    let newer = guest("kai", 5, 5);
    assert!(roster.refresh(&slot, newer));
    assert!(!roster.refresh(&slot, older));
    assert!(!roster.refresh(&slot, guest("kai", 5, 5)));
    assert_eq!(roster.closure(&personal(), &kai()).unwrap().revision, 5);
}

#[test]
fn unlink_releases_everyone_and_wakes_watchers() {
    let (roster, _) = roster();
    let mut changes = roster.changes();
    let slot = roster.hold(roster.epoch(), guest("kai", 5, 3)).unwrap();
    changes.borrow_and_update();
    roster.release_all();
    assert!(changes.has_changed().unwrap());
    assert_eq!(roster.current(&slot), None);
    assert_eq!(
        roster.closure(&personal(), &kai()),
        Err(AccessError::Denied)
    );
}

#[test]
fn a_session_is_found_by_its_credential_only_while_it_is_the_current_one() {
    let (roster, time) = roster();
    let older = guest("kai", 5, 3);
    let credential = older.identity().context().credential_id().clone();
    roster.hold(roster.epoch(), older).unwrap();
    assert!(roster.current_by_credential(&credential).is_some());
    assert!(roster.refresh_by_credential(&credential, guest("kai", 5, 4)));
    assert_eq!(roster.closure(&personal(), &kai()).unwrap().revision, 4);
    roster.hold(roster.epoch(), guest("kai", 6, 4)).unwrap();
    assert_eq!(roster.current_by_credential(&credential), None);
    assert!(!roster.refresh_by_credential(&credential, guest("kai", 5, 5)));
    let newer = guest("kai", 6, 4);
    let newer_credential = newer.identity().context().credential_id().clone();
    time.0.store(NOW + 60_000, Ordering::SeqCst);
    assert_eq!(roster.current_by_credential(&newer_credential), None);
}

#[test]
fn a_session_checked_before_an_unlink_is_not_held_after_it() {
    let (roster, _) = roster();
    let epoch = roster.epoch();
    roster.release_all();
    assert_eq!(roster.hold(epoch, guest("kai", 5, 3)), None);
    assert_eq!(
        roster.closure(&personal(), &kai()),
        Err(AccessError::Denied)
    );
    assert!(roster.hold(roster.epoch(), guest("kai", 5, 3)).is_some());
}

#[test]
fn release_returns_the_last_accepted_statement_whatever_ended_it() {
    let (roster, time) = roster();
    let expired = roster.hold(roster.epoch(), guest("kai", 5, 3)).unwrap();
    assert!(roster.refresh(&expired, guest("kai", 5, 4)));
    time.0.store(NOW + 60_000, Ordering::SeqCst);
    assert_eq!(
        roster
            .release(&expired)
            .map(|last| last.facts().registry_revision()),
        Some(4)
    );
    time.0.store(NOW, Ordering::SeqCst);
    let unlinked = roster.hold(roster.epoch(), guest("eve", 6, 3)).unwrap();
    assert!(roster.refresh(&unlinked, guest("eve", 6, 5)));
    roster.release_all();
    assert_eq!(
        roster
            .release(&unlinked)
            .map(|last| last.facts().registry_revision()),
        Some(5)
    );
    assert_eq!(roster.release(&unlinked), None);
}
