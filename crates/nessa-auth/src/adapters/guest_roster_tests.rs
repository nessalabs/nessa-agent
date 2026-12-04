use super::*;
use crate::application::{
    org_link::{OrgLink, OrgLinkParts, OrgLinks},
    ports::PortFuture,
    session::{
        EnterGuestSession, GuestEntry, GuestSessionAudit, GuestSessionEnd, GuestSessionRecord,
        HeldGuests,
    },
};
use crate::domain::{
    org_statement::{GuestSessionFacts, OrgStatement, StatementBody, VerifiedStatement},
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

struct NoneHeld;
impl HeldGuests for NoneHeld {
    fn held_facts(&self, _: &PrincipalId) -> Option<GuestSessionFacts> {
        None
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
        held: &NoneHeld,
    };
    let ticket = CredentialId::new(format!("guest:{}.0", proved.hex())).unwrap();
    let entered = match std::pin::pin!(entry.execute(&statement, &proved, GuestEntry::New(&ticket)))
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(session) => session.unwrap(),
        Poll::Pending => panic!("pending"),
    };
    entered
}

fn hold(roster: &GuestRoster, session: GuestSession) -> (GuestSlot, GuestSession) {
    let transition = begin(roster);
    let ticket = roster.mint(&transition, session.guest_key()).unwrap();
    roster.hold(&transition, ticket, session)
}

fn begin(roster: &GuestRoster) -> Transition {
    match std::pin::pin!(roster.begin()).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(transition) => transition,
        Poll::Pending => panic!("pending"),
    }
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
    let (slot, _) = hold(&roster, guest("kai", 5, 3));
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
    hold(&roster, guest("kai", 5, 3));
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
    let (older, _) = hold(&roster, guest("kai", 5, 3));
    let (newer, _) = hold(&roster, guest("kai", 6, 3));
    assert_eq!(roster.current(&older), None);
    assert!(!roster.refresh(&begin(&roster), &older, guest("kai", 5, 4)));
    roster.release(&begin(&roster), &older);
    assert!(roster.current(&newer).is_some());
    assert!(roster.refresh(&begin(&roster), &newer, guest("kai", 6, 4)));
    assert_eq!(roster.closure(&personal(), &kai()).unwrap().revision, 4);
}

#[test]
fn a_refresh_cannot_change_the_person_or_key() {
    let (roster, _) = roster();
    let (slot, _) = hold(&roster, guest("kai", 5, 3));
    assert!(!roster.refresh(&begin(&roster), &slot, guest("kai", 6, 4)));
    assert!(!roster.refresh(&begin(&roster), &slot, guest("eve", 5, 4)));
}

#[test]
fn a_late_older_refresh_never_replaces_a_newer_one() {
    let (roster, _) = roster();
    let (slot, _) = hold(&roster, guest("kai", 5, 3));
    let older = guest("kai", 5, 4);
    let newer = guest("kai", 5, 5);
    assert!(roster.refresh(&begin(&roster), &slot, newer));
    assert!(!roster.refresh(&begin(&roster), &slot, older));
    assert!(!roster.refresh(&begin(&roster), &slot, guest("kai", 5, 5)));
    assert_eq!(roster.closure(&personal(), &kai()).unwrap().revision, 5);
}

#[test]
fn unlink_releases_everyone_and_wakes_watchers() {
    let (roster, _) = roster();
    let mut changes = roster.changes();
    let (slot, _) = hold(&roster, guest("kai", 5, 3));
    changes.borrow_and_update();
    roster.release_all(&begin(&roster), &PrincipalId::new("owner").unwrap());
    assert!(changes.has_changed().unwrap());
    assert_eq!(roster.current(&slot), None);
    assert_eq!(
        roster.closure(&personal(), &kai()),
        Err(AccessError::Denied)
    );
}

#[test]
fn a_session_is_found_by_its_own_slots_credential_only_while_it_is_current() {
    let (roster, time) = roster();
    let (_, older) = hold(&roster, guest("kai", 5, 3));
    let credential = older.identity().context().credential_id().clone();
    assert!(roster.current_by_credential(&credential).is_some());
    assert!(roster.refresh_by_credential(&begin(&roster), &credential, guest("kai", 5, 4)));
    assert_eq!(
        roster
            .current_by_credential(&credential)
            .unwrap()
            .identity()
            .context()
            .credential_id(),
        &credential
    );
    assert_eq!(roster.closure(&personal(), &kai()).unwrap().revision, 4);
    let (_, same_key) = hold(&roster, guest("kai", 5, 4));
    let newer = same_key.identity().context().credential_id().clone();
    assert_ne!(newer, credential);
    assert_eq!(roster.current_by_credential(&credential), None);
    assert!(!roster.refresh_by_credential(&begin(&roster), &credential, guest("kai", 5, 5)));
    assert!(roster.current_by_credential(&newer).is_some());
    time.0.store(NOW + 60_000, Ordering::SeqCst);
    assert_eq!(roster.current_by_credential(&newer), None);
}

#[test]
fn one_transition_at_a_time() {
    let (roster, _) = roster();
    let first = begin(&roster);
    assert!(std::pin::pin!(roster.begin())
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_pending());
    drop(first);
    drop(begin(&roster));
}

#[test]
fn release_returns_the_last_accepted_statement_and_why_it_ended() {
    let (roster, time) = roster();
    let ended = |slot: &GuestSlot| {
        roster.release(&begin(&roster), slot).map(|last| {
            (
                last.session.facts().registry_revision(),
                last.end,
                last.initiator,
            )
        })
    };
    let (closed, _) = hold(&roster, guest("ana", 4, 3));
    assert_eq!(ended(&closed), Some((3, GuestSessionEnd::Closed, None)));
    let (expired, _) = hold(&roster, guest("kai", 5, 3));
    assert!(roster.refresh(&begin(&roster), &expired, guest("kai", 5, 4)));
    time.0.store(NOW + 60_000, Ordering::SeqCst);
    assert_eq!(ended(&expired), Some((4, GuestSessionEnd::Expired, None)));
    time.0.store(NOW, Ordering::SeqCst);
    let (replaced, _) = hold(&roster, guest("kai", 5, 3));
    let (unlinked, _) = hold(&roster, guest("kai", 6, 3));
    assert_eq!(ended(&replaced), Some((3, GuestSessionEnd::Replaced, None)));
    assert!(roster.refresh(&begin(&roster), &unlinked, guest("kai", 6, 5)));
    let owner = PrincipalId::new("owner").unwrap();
    roster.release_all(&begin(&roster), &owner);
    assert_eq!(
        ended(&unlinked),
        Some((5, GuestSessionEnd::Unlinked, Some(owner)))
    );
    assert!(roster.release(&begin(&roster), &unlinked).is_none());
}

#[test]
fn a_transition_waits_for_every_check_holding_the_roster_still() {
    let (roster, _) = roster();
    let check = match std::pin::pin!(roster.steady()).poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(guard) => guard,
        Poll::Pending => panic!("pending"),
    };
    assert!(std::pin::pin!(roster.begin())
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_pending());
    drop(check);
    drop(begin(&roster));
}

#[tokio::test]
async fn a_transition_its_caller_gave_up_on_still_settles() {
    let (roster, _) = roster();
    let roster = Arc::new(roster);
    let (go, wait) = tokio::sync::oneshot::channel::<()>();
    let (done, settled) = tokio::sync::oneshot::channel();
    let held = Arc::clone(&roster);
    let caller = tokio::spawn({
        let roster = Arc::clone(&roster);
        async move {
            roster
                .transact(move |transition| async move {
                    let _ = wait.await;
                    let session = guest("ana", 4, 3);
                    let ticket = held.mint(&transition, session.guest_key()).unwrap();
                    let (slot, _) = held.hold(&transition, ticket, session);
                    let _ = done.send(slot);
                })
                .await
        }
    });
    tokio::task::yield_now().await;
    caller.abort();
    let _ = caller.await;
    let _ = go.send(());
    let slot = settled.await.unwrap();
    let released = roster
        .transact({
            let roster = Arc::clone(&roster);
            move |transition| async move { roster.release(&transition, &slot) }
        })
        .await;
    assert_eq!(released.map(|last| last.end), Some(GuestSessionEnd::Closed));
}
