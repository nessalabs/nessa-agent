use nessa_auth_pairing::{
    application::pairing::admit_introduction,
    domain::pairing::{
        AccountIntroduction, AttemptId, AttemptOutcome, ConsentClass, ConsentIntent,
        ConsentIntentId, DeviceKey, IntroductionRefusal, InvitationId, OwnerPhoneRequestId,
        PairingError, PairingEvent, PairingInitiator, PairingPhase, PairingPolicy, PairingRecord,
        TerminalCause,
    },
};
use nessa_auth_ports::domain::{
    AudienceId, CredentialId, MembershipId, OrganizationId, PrincipalId, Resource, ResourceId,
};

const CREATED: u64 = 1_000;

fn intent(class: ConsentClass) -> ConsentIntent {
    ConsentIntent::new(
        ConsentIntentId::new([2; 16]),
        1,
        AudienceId::new("gateway").unwrap(),
        PrincipalId::new("owner").unwrap(),
        MembershipId::new("membership").unwrap(),
        Resource::new(
            OrganizationId::new("org").unwrap(),
            ResourceId::new("gateway").unwrap(),
        ),
        class,
    )
    .unwrap()
}
fn available() -> PairingRecord {
    PairingRecord::new_account_introduced(
        InvitationId::new([1; 16]),
        intent(ConsentClass::OwnerPhoneReadWrite),
        CREATED,
        PairingPolicy::introduced(),
    )
    .unwrap()
}
fn phone() -> DeviceKey {
    DeviceKey::new([0x44; 32])
}
fn owner() -> PairingInitiator {
    PairingInitiator::Principal(PrincipalId::new("owner").unwrap())
}
fn attempt() -> AttemptId {
    AttemptId::new([0x55; 16])
}
fn introduction() -> AccountIntroduction {
    AccountIntroduction::new(
        "Saurav’s iPhone".into(),
        "ios".into(),
        [0x17; 32],
        [0x18; 32],
    )
}
fn introduce(record: &PairingRecord) -> Result<PairingRecord, PairingError> {
    record
        .transition(
            PairingEvent::introduce(attempt(), phone(), introduction()),
            PairingInitiator::Device(phone()),
            CREATED + 1,
        )
        .map(|transition| transition.after().clone())
}
fn claimed() -> PairingRecord {
    introduce(&available()).unwrap()
}

#[test]
fn spec_ndev_015_an_introduction_claims_its_record_for_the_proved_key() {
    let record = claimed();
    assert_eq!(record.phase(), PairingPhase::Claimed);
    assert_eq!(record.claim_binding(), Some((attempt(), phone())));
    assert_eq!(record.charged_attempts(), 1);
    assert_eq!(
        record.attempt_status(attempt(), phone()),
        Ok(AttemptOutcome::Claimed)
    );
    assert_eq!(record.introduction(), Some(&introduction()));
    assert!(record.account_introduced());
    assert_eq!(record.owner_approved_key(), None);
    assert_eq!(record.expires_at_ms(), CREATED + 900_000);
    assert_eq!(PairingPolicy::introduced().attempts(), 1);
    let transition = available()
        .transition(
            PairingEvent::introduce(attempt(), phone(), introduction()),
            PairingInitiator::Device(phone()),
            CREATED + 1,
        )
        .unwrap();
    assert_eq!(transition.before().phase(), PairingPhase::Available);
    assert_eq!(transition.actor(), &PairingInitiator::Device(phone()));
}

#[test]
fn spec_ndev_016_only_an_owner_phone_intent_is_introduced() {
    for class in [
        ConsentClass::DeviceRead,
        ConsentClass::PeerRead,
        ConsentClass::PeerEnvironment,
    ] {
        assert_eq!(
            PairingRecord::new_account_introduced(
                InvitationId::new([1; 16]),
                intent(class),
                CREATED,
                PairingPolicy::introduced(),
            ),
            Err(PairingError::Invalid)
        );
    }
}

#[test]
fn spec_ndev_017_an_introduced_record_refuses_code_and_signed_paths() {
    let record = available();
    assert_eq!(
        record.transition(
            PairingEvent::reserve(attempt(), phone(), [1; 32]),
            PairingInitiator::Device(phone()),
            CREATED + 1,
        ),
        Err(PairingError::Ineligible)
    );
    assert_eq!(
        record.transition(
            PairingEvent::owner_phone_approved(
                OwnerPhoneRequestId::new([7; 16]).unwrap(),
                phone(),
                [1; 32],
            ),
            owner(),
            CREATED + 1,
        ),
        Err(PairingError::Ineligible)
    );
    let code = PairingRecord::new(
        InvitationId::new([1; 16]),
        intent(ConsentClass::OwnerPhoneReadWrite),
        CREATED,
        PairingPolicy::initial(),
    )
    .unwrap();
    assert_eq!(introduce(&code), Err(PairingError::Ineligible));
    assert_eq!(introduce(&claimed()), Err(PairingError::Ineligible));
    assert_eq!(
        record.transition(
            PairingEvent::introduce(attempt(), phone(), introduction()),
            PairingInitiator::Device(DeviceKey::new([9; 32])),
            CREATED + 1,
        ),
        Err(PairingError::WrongActor)
    );
    assert_eq!(
        record.transition(
            PairingEvent::introduce(attempt(), phone(), introduction()),
            PairingInitiator::Device(phone()),
            CREATED + 900_000,
        ),
        Err(PairingError::Expired)
    );
}

fn approved() -> PairingRecord {
    claimed()
        .transition(PairingEvent::approve(phone(), 1), owner(), CREATED + 2)
        .unwrap()
        .after()
        .clone()
}
fn active() -> PairingRecord {
    approved()
        .transition(
            PairingEvent::stage(CredentialId::new("device").unwrap(), attempt(), 1),
            owner(),
            CREATED + 3,
        )
        .unwrap()
        .after()
        .transition(
            PairingEvent::receiver(
                CredentialId::new("device").unwrap(),
                attempt(),
                ResourceId::new("receiver").unwrap(),
                1,
                1,
            ),
            PairingInitiator::System,
            CREATED + 4,
        )
        .unwrap()
        .after()
        .transition(PairingEvent::activate(1), owner(), CREATED + 5)
        .unwrap()
        .after()
        .clone()
}

#[test]
fn spec_ndev_018_approval_names_the_introduced_key_then_activates() {
    let record = claimed();
    assert_eq!(
        record.transition(
            PairingEvent::approve(DeviceKey::new([9; 32]), 1),
            owner(),
            CREATED + 2
        ),
        Err(PairingError::Conflict)
    );
    assert_eq!(approved().phase(), PairingPhase::Approved);
    assert_eq!(approved().owner_approved_key(), Some(phone()));
    let active = active();
    assert_eq!(active.phase(), PairingPhase::Active);
    assert_eq!(active.owner_approved_key(), Some(phone()));
    assert_eq!(
        active.credential_principal(),
        Some(PrincipalId::new("owner").unwrap())
    );
}

#[test]
fn spec_ndev_019_a_declined_introduction_ends_denied_at_its_time() {
    let denied = claimed()
        .transition(
            PairingEvent::end(TerminalCause::Denied),
            owner(),
            CREATED + 7,
        )
        .unwrap()
        .after()
        .clone();
    assert_eq!(denied.phase(), PairingPhase::Terminal);
    assert_eq!(denied.terminal(), Some((TerminalCause::Denied, &owner())));
    assert_eq!(denied.ended_at_ms(), Some(CREATED + 7));
    assert_eq!(denied.owner_approved_key(), None);
    assert_eq!(
        claimed().transition(
            PairingEvent::end(TerminalCause::Denied),
            PairingInitiator::Device(phone()),
            CREATED + 7
        ),
        Err(PairingError::WrongActor)
    );
}

#[test]
fn spec_ndev_020_an_unanswered_introduction_expires_and_cannot_be_approved() {
    let record = claimed();
    assert_eq!(record.expire_if_due(CREATED + 899_999), Ok(None));
    let expired = record
        .expire_if_due(CREATED + 900_000)
        .unwrap()
        .unwrap()
        .after()
        .clone();
    assert_eq!(expired.phase(), PairingPhase::Terminal);
    assert_eq!(
        expired.terminal(),
        Some((TerminalCause::Expired, &PairingInitiator::System))
    );
    assert_eq!(
        record.transition(
            PairingEvent::approve(phone(), 1),
            owner(),
            CREATED + 900_000
        ),
        Err(PairingError::Expired)
    );
    assert_eq!(
        expired.transition(
            PairingEvent::approve(phone(), 1),
            owner(),
            CREATED + 900_001
        ),
        Err(PairingError::Expired)
    );
}

#[test]
fn spec_ndev_030_only_an_open_record_for_the_phone_is_busy() {
    let other = DeviceKey::new([0x45; 32]);
    let phone_key = introduction().phone_key().to_owned();
    let now = CREATED + 6;
    assert_eq!(
        admit_introduction(&[active()], &phone_key, other, now),
        Ok(None)
    );
    assert_eq!(
        admit_introduction(&[active()], &phone_key, phone(), now),
        Ok(Some(active()))
    );
    for open in [claimed(), approved()] {
        assert_eq!(
            admit_introduction(std::slice::from_ref(&open), &phone_key, other, now),
            Err(IntroductionRefusal::Busy)
        );
        assert_eq!(
            admit_introduction(std::slice::from_ref(&open), &phone_key, phone(), now),
            Ok(Some(open.clone()))
        );
        assert_eq!(
            admit_introduction(std::slice::from_ref(&open), &[0x19; 32], other, now),
            Ok(None)
        );
    }
}

#[test]
fn spec_ndev_073_only_a_waiting_introduction_ends_with_the_sign_in() {
    let ended = claimed().end_with_sign_in(CREATED + 2).unwrap().unwrap();
    assert_eq!(
        ended.after().terminal(),
        Some((TerminalCause::SignedOut, &PairingInitiator::System))
    );
    assert_eq!(ended.after().ended_at_ms(), Some(CREATED + 2));
    assert_eq!(ended.after().end_with_sign_in(CREATED + 3), Ok(None));
    for untouched in [available(), approved(), active()] {
        assert_eq!(untouched.end_with_sign_in(CREATED + 9), Ok(None));
        assert_eq!(
            untouched.transition(
                PairingEvent::end(TerminalCause::SignedOut),
                PairingInitiator::System,
                CREATED + 9
            ),
            Err(PairingError::Invalid)
        );
    }
    assert_eq!(
        claimed().transition(
            PairingEvent::end(TerminalCause::SignedOut),
            owner(),
            CREATED + 2
        ),
        Err(PairingError::Invalid)
    );
    let late = claimed().expires_at_ms();
    let lapsed = claimed().end_with_sign_in(late).unwrap().unwrap();
    assert_eq!(
        lapsed.after().terminal(),
        Some((TerminalCause::Expired, &PairingInitiator::System))
    );
    assert_eq!(
        admit_introduction(&[ended.after().clone()], &[0x17; 32], phone(), CREATED + 3),
        Ok(None)
    );
}
