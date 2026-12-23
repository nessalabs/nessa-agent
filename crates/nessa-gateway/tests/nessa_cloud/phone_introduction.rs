use std::sync::{atomic::Ordering, Arc};

use nessa_auth::domain::pairing::{AttemptId, DeviceKey, IntroductionRefusal, InvitationId};
use nessa_cloud_client::CallProblem;
use nessa_device_pairing::application::{
    Introducing, IntroductionAudit, IntroductionAuditOutcome, IntroductionAuditRecord,
    IntroductionVerifier,
};
use nessa_protocol::nessa_cloud::{
    devices::IntroductionMessage, fingerprint::short_fingerprint_of, tokens::sign_token,
    tokens::PHONE_CONTEXT,
};
use nessa_protocol::pairing::wire::AccountIntroduction;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::json;

use super::{
    device_introduction::Devices,
    seat::{Seat, NOW_MS},
};
use crate::nessa_cloud::{
    application::CloudAuditEvent,
    domain::IssuerPublicKey,
    infrastructure::{CloudIntroductionAudit, CloudIntroductionVerifier},
};

const USER: &str = "maya";
const GATEWAY: [u8; 32] = [0x4b; 32];
const DEVICE: [u8; 32] = [0x44; 32];

pub(super) fn issuer() -> (Ed25519KeyPair, IssuerPublicKey) {
    let pair = Ed25519KeyPair::from_seed_unchecked(&[0x42; 32]).unwrap();
    let mut key = [0u8; 32];
    key.copy_from_slice(pair.public_key().as_ref());
    (pair, IssuerPublicKey::from_bytes(key))
}

fn phone() -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[0x17; 32]).unwrap()
}

fn phone_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    key.copy_from_slice(phone().public_key().as_ref());
    key
}

fn token(signer: &Ed25519KeyPair, user: &str, key: &[u8; 32], exp: u64) -> String {
    let claims = json!({
        "user_id": user,
        "phone_key": hex::encode(key),
        "tier": "free",
        "iat": NOW_MS / 1000 - 60,
        "exp": exp,
    });
    sign_token(
        &serde_json::to_vec(&claims).unwrap(),
        PHONE_CONTEXT,
        |message| {
            let mut signature = [0u8; 64];
            signature.copy_from_slice(signer.sign(message).as_ref());
            signature
        },
    )
}

struct Introduction {
    phone_token: String,
    gateway: [u8; 32],
    device: [u8; 32],
    issued_at_ms: u64,
    device_name: String,
    platform: String,
    phone_key: [u8; 32],
}

impl Introduction {
    fn valid() -> Self {
        Self {
            phone_token: token(&issuer().0, USER, &phone_key(), NOW_MS / 1000 + 3_600),
            gateway: GATEWAY,
            device: DEVICE,
            issued_at_ms: NOW_MS,
            device_name: "Ada’s iPhone".into(),
            platform: "ios".into(),
            phone_key: phone_key(),
        }
    }

    fn message(&self) -> IntroductionMessage<'_> {
        IntroductionMessage {
            native_key: self.gateway,
            device_key: self.device,
            attempt: [0x55; 16],
            issued_at_ms: self.issued_at_ms,
            phone_token: &self.phone_token,
            device_name: &self.device_name,
            platform: &self.platform,
        }
    }

    fn wire(&self) -> AccountIntroduction {
        let mut signature = [0u8; 64];
        signature.copy_from_slice(phone().sign(&self.message().bytes().unwrap()).as_ref());
        AccountIntroduction {
            attempt: AttemptId::new([0x55; 16]),
            phone_token: self.phone_token.clone(),
            phone_key: self.phone_key,
            device_name: self.device_name.clone(),
            platform: self.platform.clone(),
            issued_at_ms: self.issued_at_ms,
            signature,
        }
    }
}

fn verifier(cloud: &Seat) -> CloudIntroductionVerifier {
    let unread = Arc::new(Devices::unread(CallProblem::Unavailable));
    CloudIntroductionVerifier::new(issuer().1, cloud.signed_in.clone(), unread)
}

async fn verify(
    cloud: &Seat,
    wire: &AccountIntroduction,
    gateway: [u8; 32],
    device: [u8; 32],
) -> Result<nessa_auth::application::pairing::VerifiedIntroduction, IntroductionRefusal> {
    verifier(cloud)
        .verify(
            Introducing::Account(wire),
            gateway,
            DeviceKey::new(device),
            NOW_MS,
        )
        .await
}

#[tokio::test]
async fn spec_ndev_039_a_token_for_the_signed_in_account_is_verified() {
    let cloud = Seat::of(USER).await;
    let introduction = Introduction::valid();
    let verified = verify(&cloud, &introduction.wire(), GATEWAY, DEVICE)
        .await
        .unwrap();
    assert_eq!(verified.phone_key(), &phone_key());
    assert_eq!(verified.device_name(), "Ada’s iPhone");
    assert_eq!(verified.platform(), "ios");
    assert_eq!(verified.attempt(), AttemptId::new([0x55; 16]));
    assert_eq!(verified.digest(), &introduction.message().token_digest());
}

#[tokio::test]
async fn spec_ndev_040_forged_or_other_account_tokens_are_not_this_account() {
    let forger = Ed25519KeyPair::from_seed_unchecked(&[0x99; 32]).unwrap();
    let mut forged = Introduction::valid();
    forged.phone_token = token(&forger, USER, &phone_key(), NOW_MS / 1000 + 3_600);
    let mut other = Introduction::valid();
    other.phone_token = token(
        &issuer().0,
        "user_other",
        &phone_key(),
        NOW_MS / 1000 + 3_600,
    );
    let mut expired = Introduction::valid();
    expired.phone_token = token(&issuer().0, USER, &phone_key(), NOW_MS / 1000);
    let signed_in = Seat::of(USER).await;
    for introduction in [forged, other, expired] {
        assert_eq!(
            verify(&signed_in, &introduction.wire(), GATEWAY, DEVICE).await,
            Err(IntroductionRefusal::NotThisAccount)
        );
    }
    let signed_out = Seat::new();
    assert_eq!(
        verify(&signed_out, &Introduction::valid().wire(), GATEWAY, DEVICE).await,
        Err(IntroductionRefusal::NotThisAccount)
    );
    let locked = Seat::of(USER).await;
    locked.access.locks();
    assert_eq!(
        verify(&locked, &Introduction::valid().wire(), GATEWAY, DEVICE).await,
        Err(IntroductionRefusal::Unavailable)
    );
}

#[tokio::test]
async fn spec_keyrun_014_no_phone_is_introduced_once_signing_out_has_begun() {
    let cloud = Seat::of(USER).await;
    let wire = Introduction::valid().wire();
    cloud.signed_in.ends().await;
    assert_eq!(
        verify(&cloud, &wire, GATEWAY, DEVICE).await,
        Err(IntroductionRefusal::Unavailable)
    );
    cloud.signed_in.changes();
    assert!(verify(&cloud, &wire, GATEWAY, DEVICE).await.is_ok());
}

#[tokio::test]
async fn spec_ndev_041_a_replay_to_another_key_or_a_malformed_introduction_is_invalid() {
    let cloud = Seat::of(USER).await;
    let wire = Introduction::valid().wire();
    assert_eq!(
        verify(&cloud, &wire, [0x4c; 32], DEVICE).await,
        Err(IntroductionRefusal::Invalid)
    );
    assert_eq!(
        verify(&cloud, &wire, GATEWAY, [0x45; 32]).await,
        Err(IntroductionRefusal::Invalid)
    );
    let mut stale = Introduction::valid();
    stale.issued_at_ms = NOW_MS - 300_001;
    let mut unnamed = Introduction::valid();
    unnamed.device_name = String::new();
    let mut android = Introduction::valid();
    android.platform = "android".into();
    let mut other_key = Introduction::valid();
    other_key.phone_key = [0x18; 32];
    for introduction in [stale, unnamed, android, other_key] {
        assert_eq!(
            verify(&cloud, &introduction.wire(), GATEWAY, DEVICE).await,
            Err(IntroductionRefusal::Invalid)
        );
    }
    let mut edge = Introduction::valid();
    edge.issued_at_ms = NOW_MS + 300_000;
    assert!(verify(&cloud, &edge.wire(), GATEWAY, DEVICE).await.is_ok());
}

#[tokio::test]
async fn spec_ndev_042_introductions_are_audited_with_the_device_as_initiator() {
    let cloud = Seat::of(USER).await;
    let audit = CloudIntroductionAudit::new(cloud.audit.clone());
    let device = DeviceKey::new(DEVICE);
    audit
        .record(&IntroductionAuditRecord {
            device,
            outcome: IntroductionAuditOutcome::Introduced {
                invitation: InvitationId::new([1; 16]),
                phone_key: phone_key(),
            },
        })
        .await
        .unwrap();
    audit
        .record(&IntroductionAuditRecord {
            device,
            outcome: IntroductionAuditOutcome::Refused(IntroductionRefusal::Busy),
        })
        .await
        .unwrap();
    let records = cloud.audit.records.lock().unwrap().clone();
    assert_eq!(
        records[0].event,
        CloudAuditEvent::PhoneIntroduced {
            invitation: hex::encode([1u8; 16]),
            short_fingerprint: short_fingerprint_of(&DEVICE),
        }
    );
    assert_ne!(
        short_fingerprint_of(&DEVICE),
        short_fingerprint_of(&phone_key())
    );
    assert_eq!(
        records[1].event,
        CloudAuditEvent::PhoneIntroductionRefused { cause: "busy" }
    );
    for record in &records {
        assert_eq!(
            record.caller.principal_id,
            format!("device:{}", hex::encode(DEVICE))
        );
        assert_eq!(record.caller.credential_id, "native-pairing");
    }
    cloud.audit.fail.store(true, Ordering::SeqCst);
    assert!(audit
        .record(&IntroductionAuditRecord {
            device,
            outcome: IntroductionAuditOutcome::Refused(IntroductionRefusal::Busy),
        })
        .await
        .is_err());
}
