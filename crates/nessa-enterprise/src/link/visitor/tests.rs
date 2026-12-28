use super::*;
use crate::application::SignedView;
use crate::domain::{
    AuthorityTlsRoots, Binding, ClientId, EnterpriseId, EnterpriseName, EnterpriseView,
    IdentitySource, Issuer, Membership, MembershipSource, OrgEntry, OrgKeys, OrgName, OrgPolicy,
    OrgState, PersonId, PinnedKeys, Revision, ShareSubject, Sharing, Standing, Subject, ViewParts,
    ViewPerson, DEFAULT_MAX_AGE_MS, DIGEST_BYTES,
};
use crate::infrastructure::cedar::CedarVisitorPolicy;
use crate::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
use crate::link::application::ViewCache;
use nessa_auth::{
    application::ports::AccessError, application::ports::Clock, application::ports::PortFuture,
};
use nessa_auth::{
    application::session::SessionEnd, application::session::SessionEvent,
    application::session::SessionJournal, application::session::SessionRecord,
};
use nessa_auth::{
    domain::org_statement::OrgStatement, domain::org_statement::StatementBody,
    domain::org_statement::StatementKind, domain::org_statement::StatementRefusal,
    domain::org_statement::CLOCK_SKEW_MS, domain::org_statement::MAX_SESSION_LIFE_MS,
};
use nessa_auth::{
    domain::AudienceId, domain::GroupId, domain::OrganizationId, domain::PersonName,
    domain::PrincipalId,
};
use nessa_auth_pairing::adapters::pairing::NativeIdentity;
use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_pairing::{adapters::org_statement::seal, adapters::org_statement::StatementSigner};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use zeroize::Zeroizing;

struct FakeClock(AtomicU64);

impl FakeClock {
    fn new(now_ms: u64) -> Self {
        Self(AtomicU64::new(now_ms))
    }
    fn set(&self, now_ms: u64) {
        self.0.store(now_ms, Ordering::Release);
    }
}

impl Clock for FakeClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }
}

struct RecordingJournal {
    records: Mutex<Vec<SessionRecord>>,
    fail: AtomicBool,
}

impl RecordingJournal {
    fn new() -> Self {
        Self {
            records: Mutex::new(Vec::new()),
            fail: AtomicBool::new(false),
        }
    }
    fn records(&self) -> Vec<SessionRecord> {
        self.records.lock().unwrap().clone()
    }
    fn set_fail(&self, fail: bool) {
        self.fail.store(fail, Ordering::Release);
    }
}

impl SessionJournal for RecordingJournal {
    fn record(&self, record: SessionRecord) -> PortFuture<'_, ()> {
        let fail = self.fail.load(Ordering::Acquire);
        if !fail {
            self.records.lock().unwrap().push(record);
        }
        Box::pin(async move {
            if fail {
                Err(AccessError::Unavailable)
            } else {
                Ok(())
            }
        })
    }
}

struct IdentitySigner(NativeIdentity);

impl StatementSigner for IdentitySigner {
    fn public_key(&self) -> DeviceKey {
        StatementSigner::public_key(&self.0)
    }
    fn sign(
        &self,
        kind: StatementKind,
        body: &[u8],
    ) -> Result<[u8; 64], nessa_auth_pairing::adapters::org_statement::SignerError> {
        StatementSigner::sign(&self.0, kind, body)
    }
}

fn id_from_seed(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap()
}

fn org(name: &str) -> OrganizationId {
    OrganizationId::new(name).unwrap()
}

fn person(seed: u8) -> PersonId {
    PersonId::from_bytes([seed; 17])
}

fn group(id: &str) -> GroupId {
    GroupId::new(id).unwrap()
}

struct Fixture {
    roster: VisitorRoster,
    view_cache: Arc<ViewCache>,
    offers: Arc<OfferLedger>,
    journal: Arc<RecordingJournal>,
    clock: Arc<FakeClock>,
    signer_a: IdentitySigner,
    authority_signer: AuthoritySigner,
    enterprise_id: EnterpriseId,
    org_a: OrganizationId,
    org_b: OrganizationId,
    person_id: PersonId,
}

impl Fixture {
    async fn new(now_ms: u64) -> Self {
        let authority_signer = AuthoritySigner::ephemeral("org-b").unwrap();
        let signer_a = IdentitySigner(id_from_seed(11));
        let signer_b = IdentitySigner(id_from_seed(12));
        let enterprise_id = EnterpriseId::new("ent_test").unwrap();
        let org_a = org("org-a");
        let org_b = org("org-b");
        let person_id = person(1);

        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority_signer.key());
        let view_cache = Arc::new(ViewCache::new(pinned, Arc::new(Ed25519ViewCheck)));
        let offers = Arc::new(OfferLedger::new());
        let journal = Arc::new(RecordingJournal::new());
        let clock = Arc::new(FakeClock::new(now_ms));
        let policy = Arc::new(CedarVisitorPolicy::new().unwrap());

        let started_at_ms = now_ms.saturating_sub(MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS + 1_000);
        let roster = VisitorRoster::new(VisitorRosterConfig {
            view_cache: view_cache.clone(),
            offers: offers.clone(),
            policy,
            journal: Some(journal.clone()),
            clock: clock.clone(),
            audience: AudienceId::new("org-b").unwrap(),
            organization: org_b.clone(),
            started_at_ms,
        });

        let fixture = Self {
            roster,
            view_cache,
            offers,
            journal,
            clock,
            signer_a,
            authority_signer,
            enterprise_id,
            org_a,
            org_b,
            person_id,
        };
        fixture.push_view(1, now_ms, true, Sharing::On, signer_b.public_key());
        fixture
    }

    fn push_view(
        &self,
        rev: u64,
        issued_at_ms: u64,
        org_a_joined: bool,
        org_a_sharing_in: Sharing,
        key_b: DeviceKey,
    ) {
        let mut orgs = vec![OrgEntry {
            organization: self.org_b.clone(),
            name: OrgName::new("Org B").unwrap(),
            keys: OrgKeys::new(vec![key_b]).unwrap(),
            origin: None,
            state: OrgState::Joined,
            effective_policy: OrgPolicy::OPEN,
        }];
        let mut people = Vec::new();
        let mut memberships = BTreeSet::new();
        if org_a_joined {
            let mut policy_a = OrgPolicy::OPEN;
            policy_a.sharing_in = org_a_sharing_in;
            orgs.push(OrgEntry {
                organization: self.org_a.clone(),
                name: OrgName::new("Org A").unwrap(),
                keys: OrgKeys::new(vec![self.signer_a.public_key()]).unwrap(),
                origin: None,
                state: OrgState::Joined,
                effective_policy: policy_a,
            });
            people.push(ViewPerson::from_parts(
                self.person_id.clone(),
                BTreeSet::from([Binding {
                    issuer: Issuer::new("https://idp.example.com").unwrap(),
                    client: ClientId::new("client-1").unwrap(),
                    subject: Subject::new("sub-1").unwrap(),
                }]),
                None,
                PersonName::new("Ada").unwrap(),
                Standing::Active,
                None,
                Revision::FIRST,
            ));
            memberships.insert(Membership {
                person: self.person_id.clone(),
                organization: self.org_a.clone(),
            });
        }
        let view = EnterpriseView::new(ViewParts {
            enterprise: self.enterprise_id.clone(),
            name: EnterpriseName::new("Acme").unwrap(),
            of_one: false,
            organization: self.org_b.clone(),
            revision: Revision::new(rev).unwrap(),
            issued_at_ms,
            max_age_ms: DEFAULT_MAX_AGE_MS,
            identity: IdentitySource {
                issuer: Issuer::new("https://idp.example.com").unwrap(),
                client: ClientId::new("client-1").unwrap(),
                membership: MembershipSource::TokenClaim,
            },
            directory_caught_up: true,
            policy: OrgPolicy::OPEN,
            orgs,
            people,
            memberships,
            carried: BTreeSet::new(),
            admins: BTreeSet::new(),
            teams: Vec::new(),
            team_members: Vec::new(),
            offers: BTreeSet::new(),
            recovery: None,
            authority_tls_roots: AuthorityTlsRoots::single([0u8; DIGEST_BYTES]),
            invites: Vec::new(),
        });
        let signed: SignedView = self.authority_signer.sign_view(view).unwrap();
        let _ = self.view_cache.offer(&signed);
    }

    fn sign_statement(
        &self,
        window_key: DeviceKey,
        registry_revision: u64,
        issued_at_ms: u64,
        until_ms: u64,
        groups: Vec<GroupId>,
    ) -> nessa_auth::domain::org_statement::VerifiedStatement {
        let stmt = OrgStatement::new(
            self.org_a.clone(),
            self.signer_a.public_key(),
            issued_at_ms,
            until_ms,
            StatementBody::VisitorSession {
                person: PrincipalId::new(self.person_id.as_str()).unwrap(),
                window_key,
                toward: self.org_b.clone(),
                enterprise: self.enterprise_id.as_str().to_owned(),
                view_revision: 1,
                registry_revision,
                groups,
            },
        )
        .unwrap();
        let sealed = seal(&stmt, &self.signer_a).unwrap();
        nessa_auth_pairing::adapters::org_statement::open(&sealed).unwrap()
    }
}

#[tokio::test]
async fn spec_visit006_visitor_opens_session_and_offer_withdrawn_closes() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(20).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let mut admitted = fx
        .roster
        .admit(&stmt, &win_key, subject.clone(), offer.revision, true)
        .await
        .unwrap();
    assert_eq!(fx.roster.live_count().await, 1);
    assert!(fx
        .roster
        .check_call(
            &admitted.session.slot,
            &mut admitted.gate,
            "shares.listReceived",
            true
        )
        .await
        .is_ok());

    let expected_principal = admitted.session.identity.context().principal_id().clone();
    fx.offers.withdraw(&subject);
    assert_eq!(
        fx.roster
            .check_call(
                &admitted.session.slot,
                &mut admitted.gate,
                "shares.listReceived",
                true
            )
            .await
            .map(|_| ()),
        Err("no_offer".to_owned())
    );
    assert!(admitted.session.is_ended());
    assert_eq!(fx.roster.live_count().await, 0);
    assert!(fx
        .roster
        .release(&admitted.session.slot, SessionEnd::Closed, None, None)
        .await
        .is_none());
    let records = fx.journal.records();
    assert!(records.iter().any(|r| {
        r.event == SessionEvent::Denied
            && r.method.as_deref() == Some("shares.listReceived")
            && r.initiator.as_ref() == Some(&expected_principal)
            && r.visitor
                .as_ref()
                .is_some_and(|v| v.rule == Some("no_offer"))
    }));
    assert!(records.iter().any(|r| {
        r.event == SessionEvent::Ended(SessionEnd::OfferWithdrawn) && r.initiator.is_none()
    }));
}

#[tokio::test]
async fn spec_visit006_two_windows_and_replayed_older_statement_refused() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());

    let win1 = id_from_seed(21).device_key();
    let win2 = id_from_seed(22).device_key();
    let stmt1 = fx.sign_statement(win1, 5, now, now + 60_000, vec![]);
    let stmt2 = fx.sign_statement(win2, 5, now + 100, now + 60_100, vec![]);

    let a1 = fx
        .roster
        .admit(&stmt1, &win1, subject.clone(), offer.revision, true)
        .await
        .unwrap();
    let a2 = fx
        .roster
        .admit(&stmt2, &win2, subject.clone(), offer.revision, true)
        .await
        .unwrap();
    assert_eq!(fx.roster.live_count().await, 2);
    assert_ne!(a1.session.slot, a2.session.slot);

    let older_stmt = fx.sign_statement(
        id_from_seed(23).device_key(),
        4,
        now + 200,
        now + 60_200,
        vec![],
    );
    let err = fx
        .roster
        .admit(
            &older_stmt,
            &id_from_seed(23).device_key(),
            subject.clone(),
            offer.revision,
            true,
        )
        .await
        .unwrap_err();
    assert_eq!(
        err,
        VisitorAdmitError::Refused("older_statement".to_owned())
    );

    let older_same_rev = fx.sign_statement(win1, 5, now + 50, now + 60_050, vec![]);
    let same_rev_err = fx
        .roster
        .admit(
            &older_same_rev,
            &win1,
            subject.clone(),
            offer.revision,
            true,
        )
        .await
        .unwrap_err();
    assert_eq!(
        same_rev_err,
        VisitorAdmitError::Refused("older_statement".to_owned())
    );

    let initiator = a1.session.identity.context().principal_id().clone();
    let released = fx
        .roster
        .release(
            &a1.session.slot,
            SessionEnd::HungUp,
            Some(initiator.clone()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(released.initiator.as_ref(), Some(&initiator));
    assert!(fx.journal.records().iter().any(|r| {
        r.event == SessionEvent::Ended(SessionEnd::HungUp)
            && r.initiator.as_ref() == Some(&initiator)
    }));
}

#[tokio::test]
async fn spec_visit006_statement_refreshed_before_expiry_and_subject_gone_closes() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let team_subject = ShareSubject::Team {
        organization: fx.org_a.clone(),
        group: group("eng"),
    };
    let offer = fx.offers.offer(team_subject.clone());
    let win_key = id_from_seed(24).device_key();
    let stmt1 = fx.sign_statement(win_key, 1, now, now + 60_000, vec![group("eng")]);
    let mut admitted = fx
        .roster
        .admit(&stmt1, &win_key, team_subject.clone(), offer.revision, true)
        .await
        .unwrap();
    let expected_principal = admitted.session.identity.context().principal_id().clone();

    let stmt2 = fx.sign_statement(win_key, 2, now + 30_000, now + 90_000, vec![group("eng")]);
    fx.clock.set(now + 30_000);
    let refreshed = fx
        .roster
        .refresh(&admitted.session.slot, &stmt2, &win_key, true)
        .await
        .unwrap();
    assert_eq!(refreshed.claim.until_ms, now + 90_000);
    assert!(fx.journal.records().iter().any(|r| {
        r.event == SessionEvent::Refreshed && r.initiator.as_ref() == Some(&expected_principal)
    }));

    let win2 = id_from_seed(25).device_key();
    let stmt_dropped_group = fx.sign_statement(win2, 3, now + 35_000, now + 95_000, vec![]);
    let _ = fx
        .roster
        .admit(
            &stmt_dropped_group,
            &win2,
            team_subject,
            offer.revision,
            true,
        )
        .await;
    let sweep = fx.roster.sweep(true).await;
    assert!(sweep.released.is_empty());

    let stmt3 = fx.sign_statement(win_key, 3, now + 35_000, now + 95_000, vec![]);
    let err = fx
        .roster
        .refresh(&admitted.session.slot, &stmt3, &win_key, true)
        .await
        .unwrap_err();
    assert_eq!(
        err,
        VisitorAdmitError::Refused("subject_not_reaching".to_owned())
    );
    assert!(fx.journal.records().iter().any(|r| {
        r.event == SessionEvent::Denied
            && r.method.as_deref() == Some("guests.refresh")
            && r.initiator.as_ref() == Some(&expected_principal)
            && r.visitor
                .as_ref()
                .is_some_and(|v| v.rule == Some("subject_not_reaching"))
    }));
    assert!(fx
        .roster
        .check_call(
            &admitted.session.slot,
            &mut admitted.gate,
            "shares.listReceived",
            true
        )
        .await
        .is_ok());
}

#[tokio::test]
async fn spec_visit_007_a_refused_call_names_who_called_and_an_unasked_check_names_nobody() {
    for method in [Some("shares.listReceived"), None] {
        let now = 1_000_000;
        let fx = Fixture::new(now).await;
        let subject = ShareSubject::Person(fx.person_id.clone());
        let offer = fx.offers.offer(subject.clone());
        let key = id_from_seed(20).device_key();
        let statement = fx.sign_statement(key, 1, now, now + 60_000, vec![]);
        let admit = fx
            .roster
            .admit(&statement, &key, subject.clone(), offer.revision, true);
        let mut admitted = admit.await.unwrap();
        let visitor = admitted.session.identity.context().principal_id().clone();
        fx.offers.withdraw(&subject);
        let slot = &admitted.session.slot;
        let checked = fx.roster.check_call(slot, &mut admitted.gate, method, true);
        assert!(checked.await.is_err());
        let records = fx.journal.records();
        let mut denied = records.iter().filter(|r| r.event == SessionEvent::Denied);
        let denied = denied.next().unwrap();
        assert_eq!(denied.method.as_deref(), method);
        assert_eq!(denied.initiator, method.map(|_| visitor));
    }
}

#[tokio::test]
async fn spec_visit006_home_leaves_sharing_off_and_view_ages_closes() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(26).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let _admitted = fx
        .roster
        .admit(&stmt, &win_key, subject.clone(), offer.revision, true)
        .await
        .unwrap();
    let sweep = fx.roster.sweep(false).await;
    assert_eq!(sweep.released.len(), 1);
    assert_eq!(sweep.released[0].cause, SessionEnd::SharingOff);

    let win_key2 = id_from_seed(27).device_key();
    let near_age = now + DEFAULT_MAX_AGE_MS - 30_000;
    fx.clock.set(near_age);
    let stmt2 = fx.sign_statement(win_key2, 1, near_age, near_age + 60_000, vec![]);
    let _admitted2 = fx
        .roster
        .admit(&stmt2, &win_key2, subject.clone(), offer.revision, true)
        .await
        .unwrap();
    fx.clock.set(now + DEFAULT_MAX_AGE_MS + 1);
    let sweep_aged = fx.roster.sweep(true).await;
    assert_eq!(sweep_aged.released.len(), 1);
    assert_eq!(sweep_aged.released[0].cause, SessionEnd::ViewAged);
}

#[tokio::test]
async fn spec_visit006_restart_warms_up() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let warming_roster = VisitorRoster::new(VisitorRosterConfig {
        view_cache: fx.view_cache.clone(),
        offers: fx.offers.clone(),
        policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
        journal: Some(fx.journal.clone()),
        clock: fx.clock.clone(),
        audience: AudienceId::new("org-b").unwrap(),
        organization: fx.org_b.clone(),
        started_at_ms: now,
    });
    warming_roster.mark_started().await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(28).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let err = warming_roster
        .admit(&stmt, &win_key, subject.clone(), offer.revision, true)
        .await
        .unwrap_err();
    assert_eq!(err, VisitorAdmitError::Refused("roster_warming".to_owned()));
    assert!(fx
        .journal
        .records()
        .iter()
        .any(|r| r.event == SessionEvent::RosterStarted));
}

#[tokio::test]
async fn spec_visit007_journal_down_on_admission_and_sweep() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(29).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    fx.journal.set_fail(true);
    let err = fx
        .roster
        .admit(&stmt, &win_key, subject.clone(), offer.revision, true)
        .await
        .unwrap_err();
    assert_eq!(err, VisitorAdmitError::Unavailable);
    assert_eq!(fx.roster.live_count().await, 0);

    fx.journal.set_fail(false);
    let admitted = fx
        .roster
        .admit(&stmt, &win_key, subject.clone(), offer.revision, true)
        .await
        .unwrap();
    assert_eq!(fx.roster.live_count().await, 1);

    fx.journal.set_fail(true);
    fx.offers.withdraw(&subject);
    let sweep = fx.roster.sweep(true).await;
    assert_eq!(sweep.released.len(), 1);
    assert!(!sweep.released[0].journaled);
    assert!(admitted.session.is_ended());
    assert_eq!(fx.roster.live_count().await, 0);

    fx.journal.set_fail(false);
    let offer2 = fx.offers.offer(subject.clone());
    let admitted2 = fx
        .roster
        .admit(&stmt, &win_key, subject.clone(), offer2.revision, true)
        .await
        .unwrap();
    fx.journal.set_fail(true);
    let released = fx
        .roster
        .release(&admitted2.session.slot, SessionEnd::HungUp, None, None)
        .await
        .unwrap();
    assert!(!released.journaled);
    assert_eq!(fx.roster.live_count().await, 0);
}

#[tokio::test]
async fn spec_visit006_new_share_keeps_session() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer1 = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(30).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let mut admitted = fx
        .roster
        .admit(&stmt, &win_key, subject.clone(), offer1.revision, true)
        .await
        .unwrap();

    let offer2 = fx.offers.offer(subject.clone());
    assert_eq!(offer2.revision, offer1.revision);
    assert!(offer2.live);

    let sweep = fx.roster.sweep(true).await;
    assert!(sweep.released.is_empty());
    assert!(!admitted.session.is_ended());
    assert!(fx
        .roster
        .check_call(
            &admitted.session.slot,
            &mut admitted.gate,
            "shares.listReceived",
            true
        )
        .await
        .is_ok());
}

#[tokio::test]
async fn spec_visit008_unlink_leaves_visitors() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(31).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let mut admitted = fx
        .roster
        .admit(&stmt, &win_key, subject.clone(), offer.revision, true)
        .await
        .unwrap();

    let other_subject = ShareSubject::Person(PersonId::from_bytes([99; 17]));
    fx.offers.offer(other_subject.clone());
    fx.offers.withdraw(&other_subject);

    let sweep = fx.roster.sweep(true).await;
    assert!(sweep.released.is_empty());
    assert_eq!(fx.roster.live_count().await, 1);
    assert!(fx
        .roster
        .check_call(
            &admitted.session.slot,
            &mut admitted.gate,
            "shares.listReceived",
            true
        )
        .await
        .is_ok());
}

#[tokio::test]
async fn spec_visit013_kind_sites_exhaustive() {
    use nessa_auth::{
        application::session::SessionKind, application::session::VISITOR_CREDENTIAL_PREFIX,
    };

    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(32).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let admitted = fx
        .roster
        .admit(&stmt, &win_key, subject, offer.revision, true)
        .await
        .unwrap();

    let kind = admitted.session.identity.kind();
    assert_eq!(kind, SessionKind::Visitor);
    assert!(admitted
        .session
        .identity
        .context()
        .credential_id()
        .as_str()
        .starts_with(VISITOR_CREDENTIAL_PREFIX));

    let label = match kind {
        SessionKind::Person => "person",
        SessionKind::Guest => "guest",
        SessionKind::Visitor => "visitor",
        SessionKind::App => "app",
    };
    assert_eq!(label, "visitor");
}

#[tokio::test]
async fn spec_visit007_pre_policy_validation_refusals_journaled() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(33).device_key();
    let other_key = id_from_seed(34).device_key();
    let stmt_other = fx.sign_statement(other_key, 1, now, now + 60_000, vec![]);

    let err = fx
        .roster
        .admit(&stmt_other, &win_key, subject.clone(), offer.revision, true)
        .await
        .unwrap_err();
    assert_eq!(
        err,
        VisitorAdmitError::Statement(StatementRefusal::OtherKey)
    );
    let records = fx.journal.records();
    assert!(records.iter().any(|r| {
        r.event == SessionEvent::Refused("statement_other_key")
            && r.initiator.is_none()
            && r.visitor
                .as_ref()
                .is_some_and(|v| v.rule == Some("statement_other_key") && v.signer == fx.org_a)
    }));

    let stmt_ok = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);
    let admitted = fx
        .roster
        .admit(&stmt_ok, &win_key, subject, offer.revision, true)
        .await
        .unwrap();
    let expected_principal = admitted.session.identity.context().principal_id().clone();
    let refresh_err = fx
        .roster
        .refresh(&admitted.session.slot, &stmt_other, &win_key, true)
        .await
        .unwrap_err();
    assert_eq!(
        refresh_err,
        VisitorAdmitError::Statement(StatementRefusal::OtherKey)
    );
    let records = fx.journal.records();
    assert!(records.iter().any(|r| {
        r.event == SessionEvent::Denied
            && r.method.as_deref() == Some("guests.refresh")
            && r.initiator.as_ref() == Some(&expected_principal)
            && r.visitor
                .as_ref()
                .is_some_and(|v| v.rule == Some("statement_other_key"))
    }));
}

#[tokio::test]
async fn spec_visit007_check_call_missing_view_attributes_denied_initiator_not_end() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(35).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let mut admitted = fx
        .roster
        .admit(&stmt, &win_key, subject, offer.revision, true)
        .await
        .unwrap();
    let expected_principal = admitted.session.identity.context().principal_id().clone();

    let swapped_pins = PinnedKeys::new(
        fx.enterprise_id.clone(),
        fx.org_b.clone(),
        fx.authority_signer.key(),
    );
    fx.view_cache.swap_pins(swapped_pins, None).unwrap();

    assert_eq!(
        fx.roster
            .check_call(
                &admitted.session.slot,
                &mut admitted.gate,
                "shares.listReceived",
                true
            )
            .await
            .map(|_| ()),
        Err("view_too_old".to_owned())
    );
    assert!(admitted.session.is_ended());
    let records = fx.journal.records();
    assert!(records.iter().any(|r| {
        r.event == SessionEvent::Denied
            && r.method.as_deref() == Some("shares.listReceived")
            && r.initiator.as_ref() == Some(&expected_principal)
            && r.visitor
                .as_ref()
                .is_some_and(|v| v.rule == Some("view_too_old"))
    }));
    assert!(records.iter().any(|r| {
        r.event == SessionEvent::Ended(SessionEnd::ViewAged) && r.initiator.is_none()
    }));
}

struct GatedJournal {
    armed: AtomicBool,
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

impl GatedJournal {
    fn new() -> Self {
        Self {
            armed: AtomicBool::new(false),
            entered: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
        }
    }

    fn arm(&self) {
        self.armed.store(true, Ordering::Release);
    }
}

impl SessionJournal for GatedJournal {
    fn record(&self, _record: SessionRecord) -> PortFuture<'_, ()> {
        let should_gate = self.armed.swap(false, Ordering::AcqRel);
        Box::pin(async move {
            if should_gate {
                self.entered.notify_one();
                self.release.notified().await;
            }
            Ok(())
        })
    }
}

#[tokio::test]
async fn spec_visit006_sweep_resamples_view_after_acquiring_lock() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let gated_journal = Arc::new(GatedJournal::new());
    let started_at_ms = now.saturating_sub(MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS + 1_000);
    let roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
        view_cache: fx.view_cache.clone(),
        offers: fx.offers.clone(),
        policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
        journal: Some(gated_journal.clone()),
        clock: fx.clock.clone(),
        audience: AudienceId::new("org-b").unwrap(),
        organization: fx.org_b.clone(),
        started_at_ms,
    }));

    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let near_age = now + DEFAULT_MAX_AGE_MS - 30_000;
    fx.clock.set(near_age);

    let win_key1 = id_from_seed(36).device_key();
    let stmt1 = fx.sign_statement(win_key1, 1, near_age, near_age + 60_000, vec![]);
    let admitted1 = roster
        .admit(&stmt1, &win_key1, subject.clone(), offer.revision, true)
        .await
        .unwrap();
    assert_eq!(roster.live_count().await, 1);

    gated_journal.arm();
    let win_key2 = id_from_seed(37).device_key();
    let stmt2 = fx.sign_statement(win_key2, 2, near_age, near_age + 60_000, vec![]);
    let roster_for_admit = roster.clone();
    let subject_for_admit = subject.clone();
    let admit_task = tokio::spawn(async move {
        roster_for_admit
            .admit(&stmt2, &win_key2, subject_for_admit, offer.revision, true)
            .await
    });
    gated_journal.entered.notified().await;

    let aged_now = now + DEFAULT_MAX_AGE_MS + 1;
    fx.clock.set(aged_now);
    let roster_for_sweep = roster.clone();
    let sweep_task = tokio::spawn(async move { roster_for_sweep.sweep(true).await });
    tokio::task::yield_now().await;
    tokio::task::yield_now().await;

    let signer_b = IdentitySigner(id_from_seed(12));
    fx.push_view(2, aged_now, true, Sharing::On, signer_b.public_key());
    gated_journal.release.notify_one();

    let admitted2 = admit_task.await.unwrap().unwrap();
    let sweep = sweep_task.await.unwrap();
    assert!(sweep.released.is_empty());
    assert!(!admitted1.session.is_ended());
    assert!(!admitted2.session.is_ended());
    assert_eq!(roster.live_count().await, 2);
}

#[tokio::test]
async fn spec_visit007_reconnecting_same_window_key_across_roster_restarts_uses_distinct_session_ids(
) {
    use nessa_auth::application::session::VISITOR_CREDENTIAL_PREFIX;

    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(38).device_key();
    let stmt1 = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let admitted1 = fx
        .roster
        .admit(&stmt1, &win_key, subject.clone(), offer.revision, true)
        .await
        .unwrap();
    assert_eq!(admitted1.session.slot.generation, 1);

    fx.roster
        .release(&admitted1.session.slot, SessionEnd::Closed, None, None)
        .await;

    let restart_at = now + 10_000;
    let restarted_roster = VisitorRoster::new(VisitorRosterConfig {
        view_cache: fx.view_cache.clone(),
        offers: fx.offers.clone(),
        policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
        journal: Some(fx.journal.clone()),
        clock: fx.clock.clone(),
        audience: AudienceId::new("org-b").unwrap(),
        organization: fx.org_b.clone(),
        started_at_ms: restart_at,
    });

    let after_warmup = restart_at + MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS + 1_000;
    fx.clock.set(after_warmup);
    let signer_b = IdentitySigner(id_from_seed(12));
    fx.push_view(2, after_warmup, true, Sharing::On, signer_b.public_key());

    let stmt2 = fx.sign_statement(win_key, 2, after_warmup, after_warmup + 60_000, vec![]);
    let admitted2 = restarted_roster
        .admit(&stmt2, &win_key, subject, offer.revision, true)
        .await
        .unwrap();
    assert_eq!(admitted2.session.slot.generation, 1);

    let cred1 = admitted1.session.slot.credential_id().unwrap();
    let cred2 = admitted2.session.slot.credential_id().unwrap();
    assert!(cred1.as_str().starts_with(VISITOR_CREDENTIAL_PREFIX));
    assert!(cred2.as_str().starts_with(VISITOR_CREDENTIAL_PREFIX));
    assert_ne!(cred1, cred2);
    assert_ne!(
        admitted1.session.identity.context().credential_id(),
        admitted2.session.identity.context().credential_id()
    );

    let entered: Vec<SessionRecord> = fx
        .journal
        .records()
        .into_iter()
        .filter(|record| record.event == SessionEvent::Entered)
        .collect();
    assert_eq!(entered.len(), 2);
    assert_eq!(entered[0].session, cred1.as_str());
    assert_eq!(entered[0].credential.as_ref(), Some(&cred1));
    assert_eq!(entered[1].session, cred2.as_str());
    assert_eq!(entered[1].credential.as_ref(), Some(&cred2));
    assert_ne!(entered[0].session, entered[1].session);
    assert_ne!(entered[0].credential, entered[1].credential);
}

struct CancelTrackingJournal {
    fail_entered: bool,
    entered_in_flight: AtomicBool,
    ended_saw_entered_in_flight: AtomicBool,
    entered_started: tokio::sync::Notify,
    release_entered: tokio::sync::Notify,
    entered_done: tokio::sync::Notify,
    ended_done: tokio::sync::Notify,
    attempted: Mutex<Vec<SessionEvent>>,
    committed: Mutex<Vec<SessionRecord>>,
}

impl CancelTrackingJournal {
    fn new(fail_entered: bool) -> Self {
        Self {
            fail_entered,
            entered_in_flight: AtomicBool::new(false),
            ended_saw_entered_in_flight: AtomicBool::new(false),
            entered_started: tokio::sync::Notify::new(),
            release_entered: tokio::sync::Notify::new(),
            entered_done: tokio::sync::Notify::new(),
            ended_done: tokio::sync::Notify::new(),
            attempted: Mutex::new(Vec::new()),
            committed: Mutex::new(Vec::new()),
        }
    }

    fn attempted_events(&self) -> Vec<SessionEvent> {
        self.attempted.lock().unwrap().clone()
    }

    fn committed_records(&self) -> Vec<SessionRecord> {
        self.committed.lock().unwrap().clone()
    }

    fn ended_saw_entered_in_flight(&self) -> bool {
        self.ended_saw_entered_in_flight.load(Ordering::Acquire)
    }
}

impl SessionJournal for CancelTrackingJournal {
    fn record(&self, record: SessionRecord) -> PortFuture<'_, ()> {
        self.attempted.lock().unwrap().push(record.event);
        Box::pin(async move {
            match record.event {
                SessionEvent::Entered => {
                    self.entered_in_flight.store(true, Ordering::Release);
                    self.entered_started.notify_one();
                    self.release_entered.notified().await;
                    let result = if self.fail_entered {
                        Err(AccessError::Unavailable)
                    } else {
                        self.committed.lock().unwrap().push(record);
                        Ok(())
                    };
                    self.entered_in_flight.store(false, Ordering::Release);
                    self.entered_done.notify_one();
                    result
                }
                SessionEvent::Ended(_) => {
                    if self.entered_in_flight.load(Ordering::Acquire) {
                        self.ended_saw_entered_in_flight
                            .store(true, Ordering::Release);
                    }
                    self.committed.lock().unwrap().push(record);
                    self.ended_done.notify_one();
                    Ok(())
                }
                _ => {
                    self.committed.lock().unwrap().push(record);
                    Ok(())
                }
            }
        })
    }
}

#[tokio::test]
async fn spec_visit007_cancelled_admit_serializes_ended_after_committed_entered() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let journal = Arc::new(CancelTrackingJournal::new(false));
    let started_at_ms = now.saturating_sub(MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS + 1_000);
    let roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
        view_cache: fx.view_cache.clone(),
        offers: fx.offers.clone(),
        policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
        journal: Some(journal.clone()),
        clock: fx.clock.clone(),
        audience: AudienceId::new("org-b").unwrap(),
        organization: fx.org_b.clone(),
        started_at_ms,
    }));

    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(39).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let roster_for_admit = roster.clone();
    let admit_task = tokio::spawn(async move {
        roster_for_admit
            .admit(&stmt, &win_key, subject, offer.revision, true)
            .await
    });
    journal.entered_started.notified().await;

    admit_task.abort();
    assert!(admit_task.await.unwrap_err().is_cancelled());
    tokio::task::yield_now().await;
    assert_eq!(journal.attempted_events(), vec![SessionEvent::Entered]);

    journal.release_entered.notify_one();
    journal.ended_done.notified().await;

    assert!(!journal.ended_saw_entered_in_flight());
    assert_eq!(roster.live_count().await, 0);
    let committed = journal.committed_records();
    assert_eq!(committed.len(), 2);
    assert_eq!(committed[0].event, SessionEvent::Entered);
    assert_eq!(committed[1].event, SessionEvent::Ended(SessionEnd::Closed));
    assert_eq!(committed[0].session, committed[1].session);
    assert_eq!(committed[0].credential, committed[1].credential);
    assert!(committed[1].initiator.is_none());
}

#[tokio::test]
async fn spec_visit007_cancelled_admit_omits_ended_when_entered_fails() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let journal = Arc::new(CancelTrackingJournal::new(true));
    let started_at_ms = now.saturating_sub(MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS + 1_000);
    let roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
        view_cache: fx.view_cache.clone(),
        offers: fx.offers.clone(),
        policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
        journal: Some(journal.clone()),
        clock: fx.clock.clone(),
        audience: AudienceId::new("org-b").unwrap(),
        organization: fx.org_b.clone(),
        started_at_ms,
    }));

    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(40).device_key();
    let stmt = fx.sign_statement(win_key, 1, now, now + 60_000, vec![]);

    let roster_for_admit = roster.clone();
    let admit_task = tokio::spawn(async move {
        roster_for_admit
            .admit(&stmt, &win_key, subject, offer.revision, true)
            .await
    });
    journal.entered_started.notified().await;

    admit_task.abort();
    assert!(admit_task.await.unwrap_err().is_cancelled());

    journal.release_entered.notify_one();
    journal.entered_done.notified().await;
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }

    assert_eq!(roster.live_count().await, 0);
    assert!(journal.committed_records().is_empty());
    assert_eq!(journal.attempted_events(), vec![SessionEvent::Entered]);
}

struct StallingEndJournal {
    stall_next_ended: AtomicBool,
    ended_stalled: tokio::sync::Notify,
    release_ended: tokio::sync::Notify,
    ended_committed: tokio::sync::Notify,
    committed: Mutex<Vec<SessionRecord>>,
}

impl StallingEndJournal {
    fn new() -> Self {
        Self {
            stall_next_ended: AtomicBool::new(false),
            ended_stalled: tokio::sync::Notify::new(),
            release_ended: tokio::sync::Notify::new(),
            ended_committed: tokio::sync::Notify::new(),
            committed: Mutex::new(Vec::new()),
        }
    }

    fn arm_stall_next_ended(&self) {
        self.stall_next_ended.store(true, Ordering::Release);
    }

    fn committed_records(&self) -> Vec<SessionRecord> {
        self.committed.lock().unwrap().clone()
    }
}

impl SessionJournal for StallingEndJournal {
    fn record(&self, record: SessionRecord) -> PortFuture<'_, ()> {
        let should_stall = matches!(record.event, SessionEvent::Ended(_))
            && self.stall_next_ended.swap(false, Ordering::AcqRel);
        Box::pin(async move {
            if should_stall {
                self.ended_stalled.notify_one();
                self.release_ended.notified().await;
                self.committed.lock().unwrap().push(record);
                self.ended_committed.notify_one();
            } else {
                self.committed.lock().unwrap().push(record);
            }
            Ok(())
        })
    }
}

#[tokio::test]
async fn spec_visit007_stalled_sweep_journal_times_out_continues_sweeping_and_completes_write() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let journal = Arc::new(StallingEndJournal::new());
    let started_at_ms = now.saturating_sub(MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS + 1_000);
    let roster = VisitorRoster::new(VisitorRosterConfig {
        view_cache: fx.view_cache.clone(),
        offers: fx.offers.clone(),
        policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
        journal: Some(journal.clone()),
        clock: fx.clock.clone(),
        audience: AudienceId::new("org-b").unwrap(),
        organization: fx.org_b.clone(),
        started_at_ms,
    })
    .with_journal_wait(std::time::Duration::from_millis(20));

    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());

    let win_key1 = id_from_seed(41).device_key();
    let stmt1 = fx.sign_statement(win_key1, 1, now, now + 10_000, vec![]);
    let admitted1 = roster
        .admit(&stmt1, &win_key1, subject.clone(), offer.revision, true)
        .await
        .unwrap();

    let win_key2 = id_from_seed(42).device_key();
    let stmt2 = fx.sign_statement(win_key2, 2, now, now + 30_000, vec![]);
    let admitted2 = roster
        .admit(&stmt2, &win_key2, subject, offer.revision, true)
        .await
        .unwrap();
    assert_eq!(roster.live_count().await, 2);

    journal.arm_stall_next_ended();
    fx.clock.set(now + 15_000);
    let sweep1 = roster.sweep(true).await;
    journal.ended_stalled.notified().await;

    assert_eq!(sweep1.released.len(), 1);
    assert_eq!(sweep1.released[0].session.slot, admitted1.session.slot);
    assert_eq!(sweep1.released[0].cause, SessionEnd::Expired);
    assert!(!sweep1.released[0].journaled);
    assert!(admitted1.session.is_ended());
    assert!(!admitted2.session.is_ended());
    assert_eq!(roster.live_count().await, 1);
    assert_eq!(sweep1.next_deadline_ms, Some(now + 30_000));

    fx.clock.set(now + 35_000);
    let sweep2 = roster.sweep(true).await;
    assert_eq!(sweep2.released.len(), 1);
    assert_eq!(sweep2.released[0].session.slot, admitted2.session.slot);
    assert_eq!(sweep2.released[0].cause, SessionEnd::Expired);
    assert!(sweep2.released[0].journaled);
    assert!(admitted2.session.is_ended());
    assert_eq!(roster.live_count().await, 0);

    journal.release_ended.notify_one();
    journal.ended_committed.notified().await;

    let ended: Vec<SessionRecord> = journal
        .committed_records()
        .into_iter()
        .filter(|record| record.event == SessionEvent::Ended(SessionEnd::Expired))
        .collect();
    assert_eq!(ended.len(), 2);
    let cred1 = admitted1.session.identity.context().credential_id();
    let cred2 = admitted2.session.identity.context().credential_id();
    assert!(ended.iter().any(
        |record| record.session == cred1.as_str() && record.credential.as_ref() == Some(cred1)
    ));
    assert!(ended.iter().any(
        |record| record.session == cred2.as_str() && record.credential.as_ref() == Some(cred2)
    ));
}

struct StallingRefreshJournal {
    stall_next_refresh: AtomicBool,
    refresh_stalled: tokio::sync::Notify,
    release_refresh: tokio::sync::Notify,
    refresh_committed: tokio::sync::Notify,
    closed_committed: tokio::sync::Notify,
    committed: Mutex<Vec<SessionRecord>>,
}

impl StallingRefreshJournal {
    fn new() -> Self {
        Self {
            stall_next_refresh: AtomicBool::new(false),
            refresh_stalled: tokio::sync::Notify::new(),
            release_refresh: tokio::sync::Notify::new(),
            refresh_committed: tokio::sync::Notify::new(),
            closed_committed: tokio::sync::Notify::new(),
            committed: Mutex::new(Vec::new()),
        }
    }

    fn arm_stall_next_refresh(&self) {
        self.stall_next_refresh.store(true, Ordering::Release);
    }

    fn committed_records(&self) -> Vec<SessionRecord> {
        self.committed.lock().unwrap().clone()
    }
}

impl SessionJournal for StallingRefreshJournal {
    fn record(&self, record: SessionRecord) -> PortFuture<'_, ()> {
        let should_stall = record.event == SessionEvent::Refreshed
            && self.stall_next_refresh.swap(false, Ordering::AcqRel);
        let is_closed = record.event == SessionEvent::Ended(SessionEnd::Closed);
        Box::pin(async move {
            if should_stall {
                self.refresh_stalled.notify_one();
                self.release_refresh.notified().await;
                self.committed.lock().unwrap().push(record);
                self.refresh_committed.notify_one();
            } else {
                self.committed.lock().unwrap().push(record);
                if is_closed {
                    self.closed_committed.notify_one();
                }
            }
            Ok(())
        })
    }
}

#[tokio::test]
async fn spec_visit007_stalled_refresh_journal_bounds_lock_hold_and_allows_sweep() {
    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let journal = Arc::new(StallingRefreshJournal::new());
    let started_at_ms = now.saturating_sub(MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS + 1_000);
    let roster = VisitorRoster::new(VisitorRosterConfig {
        view_cache: fx.view_cache.clone(),
        offers: fx.offers.clone(),
        policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
        journal: Some(journal.clone()),
        clock: fx.clock.clone(),
        audience: AudienceId::new("org-b").unwrap(),
        organization: fx.org_b.clone(),
        started_at_ms,
    })
    .with_journal_wait(std::time::Duration::from_millis(20));

    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());

    let win_key1 = id_from_seed(43).device_key();
    let stmt1 = fx.sign_statement(win_key1, 1, now, now + 10_000, vec![]);
    let admitted1 = roster
        .admit(&stmt1, &win_key1, subject.clone(), offer.revision, true)
        .await
        .unwrap();

    let win_key2 = id_from_seed(44).device_key();
    let stmt2 = fx.sign_statement(win_key2, 2, now, now + 10_000, vec![]);
    let admitted2 = roster
        .admit(&stmt2, &win_key2, subject, offer.revision, true)
        .await
        .unwrap();
    assert_eq!(roster.live_count().await, 2);

    journal.arm_stall_next_refresh();
    fx.clock.set(now + 5_000);
    let stmt1_refresh = fx.sign_statement(win_key1, 3, now + 5_000, now + 40_000, vec![]);
    let err = roster
        .refresh(&admitted1.session.slot, &stmt1_refresh, &win_key1, true)
        .await
        .unwrap_err();
    assert_eq!(err, VisitorAdmitError::Unavailable);
    journal.refresh_stalled.notified().await;
    assert!(admitted1.session.is_ended());
    assert_eq!(
        *admitted1.session.end_watch().borrow(),
        Some(SessionEnd::Closed)
    );
    assert!(!admitted2.session.is_ended());
    assert_eq!(roster.live_count().await, 1);

    let cred1 = admitted1.session.identity.context().credential_id();
    let principal1 = admitted1.session.identity.context().principal_id();
    assert!(!journal.committed_records().iter().any(|record| {
        record.session == cred1.as_str() && matches!(record.event, SessionEvent::Ended(_))
    }));

    fx.clock.set(now + 15_000);
    let sweep = roster.sweep(true).await;
    assert_eq!(sweep.released.len(), 1);
    assert_eq!(sweep.released[0].session.slot, admitted2.session.slot);
    assert_eq!(sweep.released[0].cause, SessionEnd::Expired);
    assert!(sweep.released[0].journaled);
    assert!(admitted2.session.is_ended());
    assert_eq!(roster.live_count().await, 0);

    journal.release_refresh.notify_one();
    journal.refresh_committed.notified().await;
    journal.closed_committed.notified().await;

    let session1_records: Vec<SessionRecord> = journal
        .committed_records()
        .into_iter()
        .filter(|record| record.session == cred1.as_str())
        .collect();
    let session1_events: Vec<SessionEvent> =
        session1_records.iter().map(|record| record.event).collect();
    assert_eq!(
        session1_events,
        vec![
            SessionEvent::Entered,
            SessionEvent::Refreshed,
            SessionEvent::Ended(SessionEnd::Closed),
        ]
    );
    assert_eq!(session1_records[1].credential.as_ref(), Some(cred1));
    assert_eq!(session1_records[1].initiator.as_ref(), Some(principal1));
    assert_eq!(session1_records[2].credential.as_ref(), Some(cred1));
    assert_eq!(session1_records[2].initiator, None);
}

#[tokio::test]
async fn spec_visit006_visitor_opens_shared_chat() {
    use super::roster::VisitorGroupClosures;
    use nessa_auth::application::ports::AccessError;
    use nessa_auth::{
        application::group_admin::GroupClosure, application::group_admin::GroupClosureReader,
    };

    struct DenyInner;
    impl GroupClosureReader for DenyInner {
        fn closure(
            &self,
            _organization: &OrganizationId,
            _principal: &PrincipalId,
        ) -> Result<GroupClosure, AccessError> {
            Err(AccessError::Denied)
        }
    }

    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(35).device_key();
    let team_g = GroupId::new("eng").unwrap();
    let stmt = fx.sign_statement(win_key, 2, now, now + 60_000, vec![team_g]);

    let roster = Arc::new(fx.roster);
    let closures = VisitorGroupClosures::new(Arc::new(DenyInner));
    closures.attach(roster.clone());

    let admitted = roster
        .admit(&stmt, &win_key, subject, offer.revision, true)
        .await
        .unwrap();

    let visitor_principal = admitted.session.identity.context().principal_id();
    let closure = closures
        .closure(&fx.org_b, visitor_principal)
        .expect("live visitor has group closure for Cedar shares.cedar");
    assert_eq!(closure.revision, 2);
    assert_eq!(
        closure.groups,
        vec![GroupId::new(format!("org:{}/eng", fx.org_a.as_str())).unwrap()]
    );

    roster
        .release(&admitted.session.slot, SessionEnd::HungUp, None, None)
        .await;
    assert_eq!(
        closures.closure(&fx.org_b, visitor_principal),
        Err(AccessError::Denied)
    );
}

#[tokio::test]
async fn spec_visit006_refresh_timeout_clears_visitor_closure() {
    use super::roster::VisitorGroupClosures;
    use nessa_auth::application::ports::AccessError;
    use nessa_auth::{
        application::group_admin::GroupClosure, application::group_admin::GroupClosureReader,
    };

    struct DenyInner;
    impl GroupClosureReader for DenyInner {
        fn closure(
            &self,
            _organization: &OrganizationId,
            _principal: &PrincipalId,
        ) -> Result<GroupClosure, AccessError> {
            Err(AccessError::Denied)
        }
    }

    let now = 1_000_000;
    let fx = Fixture::new(now).await;
    let journal = Arc::new(StallingRefreshJournal::new());
    let started_at_ms = now.saturating_sub(MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS + 1_000);
    let roster = Arc::new(
        VisitorRoster::new(VisitorRosterConfig {
            view_cache: fx.view_cache.clone(),
            offers: fx.offers.clone(),
            policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
            journal: Some(journal.clone()),
            clock: fx.clock.clone(),
            audience: AudienceId::new("org-b").unwrap(),
            organization: fx.org_b.clone(),
            started_at_ms,
        })
        .with_journal_wait(std::time::Duration::from_millis(20)),
    );
    let closures = VisitorGroupClosures::new(Arc::new(DenyInner));
    closures.attach(roster.clone());

    let subject = ShareSubject::Person(fx.person_id.clone());
    let offer = fx.offers.offer(subject.clone());
    let win_key = id_from_seed(45).device_key();
    let team_g = GroupId::new("eng").unwrap();
    let stmt = fx.sign_statement(win_key, 2, now, now + 60_000, vec![team_g.clone()]);
    let admitted = roster
        .admit(&stmt, &win_key, subject, offer.revision, true)
        .await
        .unwrap();

    let visitor_principal = admitted.session.identity.context().principal_id();
    assert!(closures.closure(&fx.org_b, visitor_principal).is_ok());

    journal.arm_stall_next_refresh();
    fx.clock.set(now + 5_000);
    let stmt_refresh = fx.sign_statement(win_key, 3, now + 5_000, now + 65_000, vec![team_g]);
    let err = roster
        .refresh(&admitted.session.slot, &stmt_refresh, &win_key, true)
        .await
        .unwrap_err();
    assert_eq!(err, VisitorAdmitError::Unavailable);
    assert_eq!(
        closures.closure(&fx.org_b, visitor_principal),
        Err(AccessError::Denied)
    );

    journal.release_refresh.notify_one();
    journal.closed_committed.notified().await;
}
