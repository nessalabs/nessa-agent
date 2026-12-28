use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use nessa_auth_pairing::{
    application::pairing::AccountIntroductions, application::pairing::Introduced,
    application::pairing::IntroductionEvidence, application::pairing::IntroductionFailure,
    application::pairing::VerifiedIntroduction, application::pairing::MAX_OPEN_INTRODUCTIONS,
    domain::pairing::DeviceKey, domain::pairing::IntroductionRefusal,
    domain::pairing::PairingInitiator,
};

#[derive(Default)]
struct Evidence {
    fail: AtomicBool,
    introduced: std::sync::Mutex<Vec<InvitationId>>,
}

impl IntroductionEvidence for Evidence {
    fn introduced<'a>(&'a self, record: &'a PairingRecord) -> PortFuture<'a, (), ()> {
        Box::pin(async move {
            if self.fail.load(Ordering::SeqCst) {
                return Err(());
            }
            self.introduced.lock().unwrap().push(record.id());
            Ok(())
        })
    }
}

struct Introductions {
    directory: TempDir,
    store: Arc<SignInStore>,
    devices: Arc<DeviceStore>,
    session: AuthenticatedSession,
    gateway: Resource,
    evidence: Evidence,
}

fn introductions() -> Introductions {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(open_store(directory.path().join("native/credentials.v1.json")).unwrap());
    let devices = Arc::new(DeviceStore::new(Arc::clone(store.file())));
    let mut request = bootstrap();
    for action in nessa_types::permissions::person_and(&[]) {
        request.grants.push(grant("org-1", action));
    }
    let bootstrap = store.bootstrap(request).unwrap();
    let session = ready(
        AuthenticateSession {
            policy: &CedarPolicyEvaluator::new().unwrap(),
            verifier: store.as_ref(),
            access: store.as_ref(),
            clock: &Time,
        }
        .execute(&bootstrap.evidence, &AudienceId::new("gateway-1").unwrap()),
    )
    .unwrap();
    Introductions {
        directory,
        store,
        devices,
        session,
        gateway: Resource::new(
            OrganizationId::new("org-1").unwrap(),
            ResourceId::new("gateway-1").unwrap(),
        ),
        evidence: Evidence::default(),
    }
}

fn verified(phone: u8, attempt: u8) -> VerifiedIntroduction {
    VerifiedIntroduction::new(
        [phone; 32],
        "Saurav’s iPhone".into(),
        "ios".into(),
        AttemptId::new([attempt; 16]),
        [0x18; 32],
    )
}

fn introduce_at(
    f: &Introductions,
    clock: &dyn Clock,
    device: u8,
    introduction: &VerifiedIntroduction,
    invitation: u8,
) -> Result<Introduced, IntroductionFailure> {
    ready(
        AccountIntroductions {
            introductions: f.devices.as_ref(),
            enrollments: f.devices.as_ref(),
            evidence: &f.evidence,
            gateway: &f.gateway,
            clock,
        }
        .introduce(
            DeviceKey::new([device; 32]),
            introduction,
            InvitationId::new([invitation; 16]),
            ConsentIntentId::new([invitation; 16]),
        ),
    )
}

fn introduce(
    f: &Introductions,
    device: u8,
    introduction: &VerifiedIntroduction,
    invitation: u8,
) -> Result<Introduced, IntroductionFailure> {
    introduce_at(f, &Time, device, introduction, invitation)
}

fn admission(f: &Introductions, record: &PairingRecord) -> PairingAdmission {
    ready(
        AuthorizePairing {
            access: f.store.as_ref(),
            policy: &CedarPolicyEvaluator::new().unwrap(),
            clock: &Time,
        }
        .execute(&f.session, record.intent(), &f.gateway),
    )
    .unwrap()
}

fn decide(f: &Introductions, record: &PairingRecord, decision: OwnerDecision) -> PairingRecord {
    let admission = admission(f, record);
    ready(
        f.devices
            .decide_pairing(record.id(), decision, &admission, &Time),
    )
    .unwrap()
}

fn path(f: &Introductions) -> PathBuf {
    f.directory.path().join("native/credentials.v1.json")
}

#[test]
fn spec_ndev_021_an_introduction_commits_one_claimed_record_for_the_owner() {
    let f = introductions();
    let before = f.devices.read_pairing(InvitationId::new([1; 16]));
    assert!(matches!(before, Err(PairingStoreError::NotFound)));
    let Introduced::Created(record) = introduce(&f, 0x44, &verified(0x17, 0x55), 1).unwrap() else {
        panic!("a new introduction creates its record");
    };
    assert_eq!(record.phase(), PairingPhase::Claimed);
    assert_eq!(
        record.claim_binding(),
        Some((AttemptId::new([0x55; 16]), DeviceKey::new([0x44; 32])))
    );
    assert_eq!(record.intent().owner().as_str(), "owner");
    assert_eq!(record.intent().membership().as_str(), "owner-membership");
    assert_eq!(record.intent().class(), ConsentClass::OwnerPhoneReadWrite);
    assert_eq!(record.expires_at_ms(), Time.unix_milliseconds() + 900_000);
    assert_eq!(record.introduction().unwrap().phone_key(), &[0x17; 32]);
    assert_eq!(record.owner_approved_key(), None);
    let stored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path(&f)).unwrap()).unwrap();
    let entry = &stored["pairings"][0];
    assert_eq!(entry["introduced"], true);
    assert_eq!(entry["history"].as_array().unwrap().len(), 1);
    assert_eq!(entry["history"][0]["event"]["kind"], "introduce");
    assert_eq!(entry["history"][0]["actor"]["kind"], "device");
    let path = path(&f);
    drop(f.devices);
    drop(f.store);
    let reopened = open_store(path).unwrap();
    assert_eq!(
        DeviceStore::new(Arc::clone(reopened.file()))
            .read_pairing(record.id())
            .unwrap(),
        record
    );
    assert!(matches!(
        DeviceStore::new(Arc::clone(reopened.file())).pending_pairings().unwrap().as_ref(),
        [pending] if pending == &record
    ));
    assert_eq!(
        DeviceStore::new(Arc::clone(reopened.file()))
            .read_pairing(record.id())
            .unwrap()
            .terminal()
            .map(|(_, actor)| actor.clone()),
        None::<PairingInitiator>
    );
}

#[test]
fn spec_ndev_022_the_same_phone_and_key_is_answered_with_its_record() {
    let f = introductions();
    let created = introduce(&f, 0x44, &verified(0x17, 0x55), 1).unwrap();
    let revision = f.store.revision().unwrap();
    let again = introduce(&f, 0x44, &verified(0x17, 0x66), 2).unwrap();
    assert_eq!(again, Introduced::Existing(created.record().clone()));
    assert_eq!(f.store.revision().unwrap(), revision);
    let approved = decide(
        &f,
        created.record(),
        OwnerDecision::Approve(DeviceKey::new([0x44; 32])),
    );
    assert_eq!(
        introduce(&f, 0x44, &verified(0x17, 0x77), 3).unwrap(),
        Introduced::Existing(approved)
    );
}

#[test]
fn spec_ndev_023_another_key_for_a_waiting_phone_is_busy() {
    let f = introductions();
    introduce(&f, 0x44, &verified(0x17, 0x55), 1).unwrap();
    assert_eq!(
        introduce(&f, 0x45, &verified(0x17, 0x56), 2),
        Err(IntroductionFailure::Refused(IntroductionRefusal::Busy))
    );
    assert!(matches!(
        f.devices.read_pairing(InvitationId::new([2; 16])),
        Err(PairingStoreError::NotFound)
    ));
}

#[test]
fn spec_ndev_024_more_than_the_open_cap_is_busy() {
    let f = introductions();
    for phone in 0..MAX_OPEN_INTRODUCTIONS as u8 {
        introduce(&f, 0x40 + phone, &verified(0x10 + phone, phone), 1 + phone).unwrap();
    }
    assert_eq!(
        introduce(&f, 0x4f, &verified(0x1f, 0x0f), 0x0f),
        Err(IntroductionFailure::Refused(IntroductionRefusal::Busy))
    );
    let pending = f.devices.pending_pairings().unwrap();
    let first = pending
        .iter()
        .find(|record| record.id() == InvitationId::new([1; 16]))
        .unwrap();
    decide(&f, first, OwnerDecision::Deny);
    assert!(matches!(
        introduce(&f, 0x4f, &verified(0x1f, 0x0f), 0x0f),
        Ok(Introduced::Created(_))
    ));
}

#[test]
fn spec_ndev_025_a_declined_phone_is_refused_for_ten_minutes() {
    let f = introductions();
    let created = introduce(&f, 0x44, &verified(0x17, 0x55), 1).unwrap();
    let denied = decide(&f, created.record(), OwnerDecision::Deny);
    assert_eq!(
        denied.terminal().map(|(cause, _)| cause),
        Some(TerminalCause::Denied)
    );
    assert_eq!(
        introduce(&f, 0x44, &verified(0x17, 0x56), 2),
        Err(IntroductionFailure::Refused(
            IntroductionRefusal::RecentlyDeclined
        ))
    );
    let almost = At(Time.unix_milliseconds() + 599_999);
    assert_eq!(
        introduce_at(&f, &almost, 0x45, &verified(0x17, 0x57), 3),
        Err(IntroductionFailure::Refused(
            IntroductionRefusal::RecentlyDeclined
        ))
    );
    assert!(matches!(
        introduce(&f, 0x46, &verified(0x18, 0x58), 4),
        Ok(Introduced::Created(_))
    ));
}

#[test]
fn spec_ndev_026_a_gateway_serving_two_people_refuses_introductions() {
    let f = introductions();
    let mut person = ordinary_issue("second-person");
    person.principal = PrincipalInputDto {
        id: "second".into(),
        kind: PrincipalKindDto::Human,
        display_name: Some("Grace".into()),
    };
    person.membership.id = "second-membership".into();
    person.membership.principal_id = "second".into();
    f.store.issue_sync(person).unwrap();
    assert_eq!(
        introduce(&f, 0x44, &verified(0x17, 0x55), 1),
        Err(IntroductionFailure::Refused(
            IntroductionRefusal::Unavailable
        ))
    );
    assert!(f.devices.pending_pairings().unwrap().is_empty());
}

#[test]
fn spec_ndev_027_an_introduced_record_expires_unanswered() {
    let f = introductions();
    let created = introduce(&f, 0x44, &verified(0x17, 0x55), 1).unwrap();
    let late = At(created.record().expires_at_ms());
    let expired = f
        .devices
        .expire_pairing_if_due(created.record().id(), &late)
        .unwrap();
    assert_eq!(
        expired.terminal(),
        Some((TerminalCause::Expired, &PairingInitiator::System))
    );
    assert!(matches!(
        introduce_at(&f, &late, 0x44, &verified(0x17, 0x56), 2),
        Ok(Introduced::Created(_))
    ));
}

#[test]
fn spec_ndev_028_an_approved_introduction_names_the_introduced_key() {
    let f = introductions();
    let created = introduce(&f, 0x44, &verified(0x17, 0x55), 1).unwrap();
    let admission = admission(&f, created.record());
    assert!(matches!(
        ready(f.devices.decide_pairing(
            created.record().id(),
            OwnerDecision::Approve(DeviceKey::new([0x45; 32])),
            &admission,
            &Time,
        )),
        Err(PairingStoreError::Domain(PairingError::Conflict))
    ));
    let approved = decide(
        &f,
        created.record(),
        OwnerDecision::Approve(DeviceKey::new([0x44; 32])),
    );
    assert_eq!(approved.phase(), PairingPhase::Approved);
    assert_eq!(
        approved.owner_approved_key(),
        Some(DeviceKey::new([0x44; 32]))
    );
}

#[test]
fn spec_ndev_029_restore_refuses_an_introduced_marker_without_its_introduction() {
    let f = introductions();
    introduce(&f, 0x44, &verified(0x17, 0x55), 1).unwrap();
    let path = path(&f);
    drop(f.devices);
    drop(f.store);
    let original = std::fs::read(&path).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&original).unwrap();
    for change in 0..3 {
        let mut changed = value.clone();
        let entry = &mut changed["pairings"][0];
        match change {
            0 => {
                entry.as_object_mut().unwrap().remove("introduced");
            }
            1 => entry["history"] = serde_json::json!([]),
            2 => entry["history"][0]["actor"] = serde_json::json!({"kind": "system"}),
            _ => unreachable!(),
        }
        std::fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
        assert!(
            matches!(
                open_store(&path),
                Err(LocalStoreError::InvalidRegistry { .. })
            ),
            "change {change}"
        );
    }
    std::fs::write(&path, &original).unwrap();
    assert!(open_store(&path).is_ok());
}

#[test]
fn spec_ndev_031_a_lapsed_record_ends_expired_before_the_next_introduction() {
    let f = introductions();
    let created = introduce(&f, 0x44, &verified(0x17, 0x55), 1).unwrap();
    let late = At(created.record().expires_at_ms());
    assert!(matches!(
        introduce_at(&f, &late, 0x45, &verified(0x17, 0x56), 2),
        Ok(Introduced::Created(_))
    ));
    assert_eq!(
        f.devices
            .read_pairing(created.record().id())
            .unwrap()
            .terminal()
            .map(|(cause, actor)| (cause, actor.clone())),
        Some((TerminalCause::Expired, PairingInitiator::System))
    );
}

#[test]
fn spec_ndev_056_an_introduction_whose_evidence_fails_commits_nothing() {
    let f = introductions();
    let revision = f.store.revision().unwrap();
    f.evidence.fail.store(true, Ordering::SeqCst);
    assert_eq!(
        introduce(&f, 0x44, &verified(0x17, 0x55), 1),
        Err(IntroductionFailure::Unaudited)
    );
    assert_eq!(f.store.revision().unwrap(), revision);
    assert!(f.devices.pending_pairings().unwrap().is_empty());
    f.evidence.fail.store(false, Ordering::SeqCst);
    let created = introduce(&f, 0x44, &verified(0x17, 0x55), 2).unwrap();
    assert!(matches!(created, Introduced::Created(_)));
    assert_eq!(
        f.evidence.introduced.lock().unwrap().as_slice(),
        &[created.record().id()]
    );
}

struct RacingEvidence<'a> {
    f: &'a Introductions,
    raced: AtomicBool,
    introduced: std::sync::Mutex<Vec<InvitationId>>,
}

impl IntroductionEvidence for RacingEvidence<'_> {
    fn introduced<'a>(&'a self, record: &'a PairingRecord) -> PortFuture<'a, (), ()> {
        Box::pin(async move {
            self.introduced.lock().unwrap().push(record.id());
            if !self.raced.swap(true, Ordering::SeqCst) {
                let won = introduce(self.f, 0x44, &verified(0x17, 0x55), 2).unwrap();
                assert!(matches!(won, Introduced::Created(_)));
            }
            Ok(())
        })
    }
}

#[test]
fn spec_ndev_059_two_identical_asks_at_once_share_one_record() {
    let f = introductions();
    let racing = RacingEvidence {
        f: &f,
        raced: AtomicBool::new(false),
        introduced: std::sync::Mutex::default(),
    };
    let answer = ready(
        AccountIntroductions {
            introductions: f.devices.as_ref(),
            enrollments: f.devices.as_ref(),
            evidence: &racing,
            gateway: &f.gateway,
            clock: &Time,
        }
        .introduce(
            DeviceKey::new([0x44; 32]),
            &verified(0x17, 0x55),
            InvitationId::new([1; 16]),
            ConsentIntentId::new([1; 16]),
        ),
    )
    .unwrap();
    let winner = InvitationId::new([2; 16]);
    let Introduced::Existing(existing) = answer else {
        panic!("the losing ask is answered with the committed record, got {answer:?}");
    };
    assert_eq!(existing.id(), winner);
    let pending = f.devices.pending_pairings().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id(), winner);
    assert_eq!(f.evidence.introduced.lock().unwrap().as_slice(), &[winner]);
    assert_eq!(
        racing.introduced.lock().unwrap().as_slice(),
        &[InvitationId::new([1; 16])],
        "the loser's audit names an invitation that is never committed"
    );
}
