use super::support::{sockets, Fixture, NOW_MS, WAIT};
use nessa_auth::{
    adapters::pairing::{GatewayTrust, NativeIdentity, NativeTransport, OsEntropy},
    application::{
        pairing::{OwnerDecision, PairingStore, PrivateKeyMaterial, VerifiedIntroduction},
        ports::{Clock, PortFuture},
    },
    domain::pairing::{AttemptId, DeviceKey, IntroductionRefusal, PairingPhase, TerminalCause},
};
use nessa_device_pairing::{
    application::{
        IntroductionAudit, IntroductionAuditOutcome, IntroductionAuditRecord,
        IntroductionAuditUnavailable, IntroductionVerifier,
    },
    infrastructure::{IntroductionWiring, NativeConnectionError, NativeEnrollmentConnections},
};
use nessa_protocol::pairing::{
    wire::{
        decode_reply, encode_request, NativePairingReply, NativePairingRequest,
        NativePairingStatus, PhoneOnListIntroduction,
    },
    EnrollmentChannel, NativeFrameError,
};
use nessa_server::app::dependencies::RuntimeDependencies;
use std::{
    net::TcpStream,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use zeroize::Zeroizing;

#[derive(Default)]
pub struct Verifier {
    pub refusal: Mutex<Option<IntroductionRefusal>>,
    pub calls: Mutex<Vec<(DeviceKey, [u8; 32], u64)>>,
}
impl IntroductionVerifier for Verifier {
    fn verify<'a>(
        &'a self,
        introduction: &'a PhoneOnListIntroduction,
        gateway_key: [u8; 32],
        device_key: DeviceKey,
        now_ms: u64,
    ) -> PortFuture<'a, VerifiedIntroduction, IntroductionRefusal> {
        Box::pin(async move {
            self.calls
                .lock()
                .unwrap()
                .push((device_key, gateway_key, now_ms));
            match *self.refusal.lock().unwrap() {
                Some(refusal) => Err(refusal),
                None => Ok(VerifiedIntroduction::new(
                    [introduction.signature[0]; 32],
                    introduction.device_name.clone(),
                    introduction.platform.clone(),
                    introduction.attempt,
                    [7; 32],
                )),
            }
        })
    }
}

#[derive(Default)]
pub struct Audit {
    pub records: Mutex<Vec<IntroductionAuditRecord>>,
    pub fail: AtomicBool,
}
impl IntroductionAudit for Audit {
    fn record<'a>(
        &'a self,
        record: &'a IntroductionAuditRecord,
    ) -> PortFuture<'a, (), IntroductionAuditUnavailable> {
        Box::pin(async move {
            if self.fail.load(Ordering::SeqCst) {
                return Err(IntroductionAuditUnavailable);
            }
            self.records.lock().unwrap().push(record.clone());
            Ok(())
        })
    }
}

pub fn wire(phone: u8, attempt: u8) -> PhoneOnListIntroduction {
    PhoneOnListIntroduction {
        attempt: AttemptId::new([attempt; AttemptId::LENGTH]),
        account: "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1".into(),
        device: "device_d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1".into(),
        sign_in: "sign_in_1".into(),
        device_name: "Ada’s iPhone".into(),
        platform: "ios".into(),
        issued_at_ms: NOW_MS,
        signature: [phone; 64],
    }
}

pub fn phone(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap()
}

pub fn wired(fixture: &Fixture) -> (Arc<Verifier>, Arc<Audit>) {
    let verifier = Arc::new(Verifier::default());
    let audit = Arc::new(Audit::default());
    fixture.gateway.bind_introductions(IntroductionWiring {
        verifier: verifier.clone(),
        audit: audit.clone(),
    });
    (verifier, audit)
}

pub fn introduce_on(
    stream: TcpStream,
    pin: [u8; 44],
    seed: u8,
    introduction: PhoneOnListIntroduction,
) -> Result<NativePairingReply, NativeFrameError> {
    let identity = phone(seed);
    let transport = NativeTransport::connect(stream, &identity, GatewayTrust::Pinned(pin))
        .map_err(|_| NativeFrameError::Io(std::io::ErrorKind::ConnectionRefused))?;
    let mut channel = EnrollmentChannel::new(transport);
    channel
        .send_envelope(
            &encode_request(&NativePairingRequest::IntroduceDevice(introduction)).unwrap(),
        )
        .unwrap();
    channel
        .receive_envelope()
        .map(|bytes| decode_reply(&bytes).unwrap())
}

async fn introduce(
    fixture: &Fixture,
    seed: u8,
    introduction: PhoneOnListIntroduction,
) -> (
    Result<NativePairingReply, NativeFrameError>,
    Result<(), NativeConnectionError>,
) {
    let (server, stream) = sockets();
    let connections = Arc::new(NativeEnrollmentConnections::new(
        fixture.gateway.clone(),
        RuntimeDependencies::default().clock,
    ));
    let serving = connections.clone();
    let served = tokio::spawn(async move { serving.serve(server, OsEntropy).await });
    let pin = fixture.gateway.identity().public_spki();
    let device = tokio::task::spawn_blocking(move || introduce_on(stream, pin, seed, introduction));
    let reply = tokio::time::timeout(WAIT, device).await.unwrap().unwrap();
    let served = tokio::time::timeout(WAIT, served).await.unwrap().unwrap();
    connections.shutdown().await;
    (reply, served)
}

fn claimed(reply: NativePairingReply) -> nessa_auth::domain::pairing::PublicIntent {
    match reply {
        NativePairingReply::Status(NativePairingStatus::Claimed(consent)) => consent.public(),
        other => panic!("expected a Claimed status, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_032_an_introduction_on_native_tls_claims_for_the_proved_key() {
    let fixture = Fixture::phone_owner().await;
    let (verifier, audit) = wired(&fixture);
    let mut changes = fixture.gateway.introductions_changed();
    let before = *changes.borrow_and_update();
    let (reply, served) = introduce(&fixture, 0x51, wire(0x17, 0x55)).await;
    served.unwrap();
    let public = claimed(reply.unwrap());
    assert_eq!(public.attempt(), AttemptId::new([0x55; AttemptId::LENGTH]));
    let proved = phone(0x51).device_key();
    assert_eq!(
        verifier.calls.lock().unwrap().as_slice(),
        &[(
            proved,
            fixture.gateway.identity().public_key(),
            fixture.time.unix_milliseconds()
        )]
    );
    let record = fixture.registry.read_pairing(public.invitation()).unwrap();
    assert_eq!(record.phase(), PairingPhase::Claimed);
    assert!(record.account_introduced());
    assert_eq!(record.claim_binding().map(|(_, key)| key), Some(proved));
    assert_eq!(
        audit.records.lock().unwrap().as_slice(),
        &[IntroductionAuditRecord {
            device: proved,
            outcome: IntroductionAuditOutcome::Introduced {
                invitation: public.invitation(),
                phone_key: [0x17; 32],
            },
        }]
    );
    assert!(changes.has_changed().unwrap());
    assert_eq!(*changes.borrow_and_update(), before + 1);
    let pending = fixture.gateway.pending(&fixture.session).await.unwrap();
    assert!(pending
        .iter()
        .any(|pending| pending.id() == public.invitation()));
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_033_the_same_phone_and_key_again_is_answered_with_its_record() {
    let fixture = Fixture::phone_owner().await;
    let (_, audit) = wired(&fixture);
    let first = claimed(introduce(&fixture, 0x51, wire(0x17, 0x55)).await.0.unwrap());
    let mut changes = fixture.gateway.introductions_changed();
    changes.borrow_and_update();
    let again = claimed(introduce(&fixture, 0x51, wire(0x17, 0x66)).await.0.unwrap());
    assert_eq!(again, first);
    assert_eq!(audit.records.lock().unwrap().len(), 1);
    assert!(!changes.has_changed().unwrap());
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_034_a_refused_introduction_is_answered_and_audited_without_a_record() {
    let fixture = Fixture::phone_owner().await;
    let (verifier, audit) = wired(&fixture);
    *verifier.refusal.lock().unwrap() = Some(IntroductionRefusal::NotThisAccount);
    let (reply, served) = introduce(&fixture, 0x51, wire(0x17, 0x55)).await;
    served.unwrap();
    assert!(matches!(
        reply.unwrap(),
        NativePairingReply::IntroductionRefused(IntroductionRefusal::NotThisAccount)
    ));
    assert!(fixture.registry.pending_pairings().unwrap().is_empty());
    assert_eq!(
        audit.records.lock().unwrap().as_slice(),
        &[IntroductionAuditRecord {
            device: phone(0x51).device_key(),
            outcome: IntroductionAuditOutcome::Refused(IntroductionRefusal::NotThisAccount),
        }]
    );
    *verifier.refusal.lock().unwrap() = None;
    claimed(introduce(&fixture, 0x51, wire(0x17, 0x55)).await.0.unwrap());
    assert!(matches!(
        introduce(&fixture, 0x52, wire(0x17, 0x56)).await.0.unwrap(),
        NativePairingReply::IntroductionRefused(IntroductionRefusal::Busy)
    ));
    assert_eq!(
        audit.records.lock().unwrap().last().unwrap().outcome,
        IntroductionAuditOutcome::Refused(IntroductionRefusal::Busy)
    );
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_035_unbound_or_unaudited_introductions_are_unavailable() {
    let fixture = Fixture::phone_owner().await;
    assert!(matches!(
        introduce(&fixture, 0x51, wire(0x17, 0x55)).await.0.unwrap(),
        NativePairingReply::IntroductionRefused(IntroductionRefusal::Unavailable)
    ));
    assert!(fixture.registry.pending_pairings().unwrap().is_empty());
    let (_, audit) = wired(&fixture);
    audit.fail.store(true, Ordering::SeqCst);
    assert!(matches!(
        introduce(&fixture, 0x51, wire(0x17, 0x55)).await.0.unwrap(),
        NativePairingReply::IntroductionRefused(IntroductionRefusal::Unavailable)
    ));
    assert!(fixture.registry.pending_pairings().unwrap().is_empty());
    audit.fail.store(false, Ordering::SeqCst);
    let public = claimed(introduce(&fixture, 0x51, wire(0x17, 0x55)).await.0.unwrap());
    assert!(matches!(
        audit.records.lock().unwrap().as_slice(),
        [IntroductionAuditRecord {
            outcome: IntroductionAuditOutcome::Introduced { invitation, .. },
            ..
        }] if *invitation == public.invitation()
    ));
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_036_approving_the_introduced_key_makes_the_phone_active() {
    let fixture = Fixture::phone_owner().await;
    wired(&fixture);
    let public = claimed(introduce(&fixture, 0x51, wire(0x17, 0x55)).await.0.unwrap());
    let mut changes = fixture.gateway.introductions_changed();
    changes.borrow_and_update();
    let approval = fixture
        .gateway
        .approve(
            &fixture.session,
            public.invitation(),
            phone(0x51).device_key(),
            OsEntropy,
        )
        .await
        .unwrap();
    assert_eq!(approval.stopped, None);
    assert_eq!(approval.record.phase(), PairingPhase::Active);
    assert_eq!(
        approval.record.owner_approved_key(),
        Some(phone(0x51).device_key())
    );
    assert!(changes.has_changed().unwrap());
    assert!(matches!(
        introduce(&fixture, 0x51, wire(0x17, 0x77)).await.0.unwrap(),
        NativePairingReply::Status(NativePairingStatus::Active { .. })
    ));
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_038_a_denied_introduction_is_announced_and_cools_down() {
    let fixture = Fixture::phone_owner().await;
    wired(&fixture);
    let public = claimed(introduce(&fixture, 0x51, wire(0x17, 0x55)).await.0.unwrap());
    let mut changes = fixture.gateway.introductions_changed();
    changes.borrow_and_update();
    let denied = fixture
        .gateway
        .decide(&fixture.session, public.invitation(), OwnerDecision::Deny)
        .await
        .unwrap();
    assert_eq!(
        denied.terminal().map(|(cause, _)| cause),
        Some(TerminalCause::Denied)
    );
    assert!(changes.has_changed().unwrap());
    assert!(matches!(
        introduce(&fixture, 0x52, wire(0x17, 0x56)).await.0.unwrap(),
        NativePairingReply::IntroductionRefused(IntroductionRefusal::RecentlyDeclined)
    ));
    fixture.gateway.shutdown().await;
}
