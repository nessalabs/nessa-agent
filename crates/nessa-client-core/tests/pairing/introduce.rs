use super::{IntroducingKey, NativeClientError, NativeEnrollmentClient, PhoneIntroduction};
use nessa_auth_pairing::{
    adapters::pairing::spki_of, adapters::pairing::NativeIdentity,
    adapters::pairing::NativeTransport, adapters::pairing::OsEntropy,
};
use nessa_auth_pairing::{
    application::pairing::ClientPendingStore, application::pairing::DeviceCredential,
    application::pairing::PendingEnrollment, application::pairing::PrivateKeyMaterial,
    application::pairing::PrivateStateError,
};
use nessa_auth_pairing::{
    domain::pairing::AttemptId, domain::pairing::ConsentClass, domain::pairing::ConsentIntent,
    domain::pairing::ConsentIntentId, domain::pairing::DeviceKey,
    domain::pairing::IntroductionRefusal, domain::pairing::InvitationId,
    domain::pairing::PairingEvent, domain::pairing::PairingInitiator,
    domain::pairing::PairingPolicy, domain::pairing::PairingRecord, domain::pairing::PublicIntent,
};
use nessa_auth_ports::{
    domain::AudienceId, domain::CredentialId, domain::MembershipId, domain::OrganizationId,
    domain::PrincipalId, domain::Resource, domain::ResourceId,
};
use nessa_cloud_sealing::{
    introduction_statement, sign_as_device, signed_by, signing_half, IntroductionStatement,
    SigningSecret,
};
use nessa_protocol::clock::Clock;
use nessa_protocol::nessa_cloud::device_name::PHONE_PLATFORM;
use nessa_protocol::pairing::wire::{
    decode_request, encode_introduction_refused, encode_refused, encode_status,
    NativePairingRequest, NativePairingStatus,
};
use nessa_protocol::pairing::{DevicePairingStatus, EnrollmentChannel};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use zeroize::Zeroizing;

struct Time;
impl Clock for Time {
    fn elapsed_ms(&self) -> u64 {
        0
    }
}

struct Saved {
    device: [u8; 32],
    pin: [u8; 44],
    public: PublicIntent,
}

#[derive(Default)]
struct Store {
    saved: Mutex<Option<Saved>>,
}
impl ClientPendingStore for Store {
    fn load_pending(&self) -> Result<Option<PendingEnrollment>, PrivateStateError> {
        Ok(None)
    }
    fn load_credential(&self) -> Result<Option<DeviceCredential>, PrivateStateError> {
        Ok(None)
    }
    fn save_pending(
        &self,
        key: &PrivateKeyMaterial,
        pin: &[u8; 44],
        public: PublicIntent,
        expected: Option<PublicIntent>,
    ) -> Result<(), PrivateStateError> {
        assert!(expected.is_none());
        let device =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new(*key.expose_bytes())))
                .unwrap()
                .public_key();
        *self.saved.lock().unwrap() = Some(Saved {
            device,
            pin: *pin,
            public,
        });
        Ok(())
    }
    fn save_credential(
        &self,
        _: &CredentialId,
        _: &ResourceId,
        _: PublicIntent,
    ) -> Result<(), PrivateStateError> {
        Err(PrivateStateError::Unavailable)
    }
    fn end_enrollment(&self, _: PublicIntent) -> Result<(), PrivateStateError> {
        Err(PrivateStateError::Unavailable)
    }
}

const ACCOUNT: &str = "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const DEVICE: &str = "device_d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1";
const SIGN_IN: &str = "sign_in_1";

struct Phone(SigningSecret);
impl IntroducingKey for Phone {
    fn sign(&self, message: &[u8]) -> [u8; 64] {
        sign_as_device(&self.0, message)
    }
}

fn phone_secret() -> SigningSecret {
    SigningSecret::from_bytes(Zeroizing::new([0x33; 32]))
}

fn introduction() -> PhoneIntroduction {
    PhoneIntroduction {
        account: ACCOUNT.to_owned(),
        device: DEVICE.to_owned(),
        sign_in: SIGN_IN.to_owned(),
        device_name: "Saurav’s iPhone".to_owned(),
        issued_at_ms: 1_765_400_000_001,
        key: Box::new(Phone(phone_secret())),
    }
}

fn gateway_identity() -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([0x22; 32]))).unwrap()
}

fn claimed(attempt: AttemptId, device: DeviceKey) -> (PublicIntent, DevicePairingStatus) {
    let public = PublicIntent::new(
        InvitationId::new([1; 16]),
        attempt,
        ConsentIntentId::new([3; 16]),
        1,
        600_000,
        ConsentClass::DeviceRead,
    )
    .unwrap();
    let intent = ConsentIntent::new(
        public.consent(),
        public.generation(),
        AudienceId::new("gateway").unwrap(),
        PrincipalId::new("owner").unwrap(),
        MembershipId::new("member").unwrap(),
        Resource::new(
            OrganizationId::new("org").unwrap(),
            ResourceId::new("gateway").unwrap(),
        ),
        ConsentClass::DeviceRead,
    )
    .unwrap();
    let step = |record: PairingRecord, event: PairingEvent, at: u64| {
        record
            .transition(event, PairingInitiator::Device(device), at)
            .unwrap()
            .after()
            .clone()
    };
    let initial =
        PairingRecord::new(public.invitation(), intent, 0, PairingPolicy::initial()).unwrap();
    let reserved = step(initial, PairingEvent::reserve(attempt, device, [5; 32]), 1);
    let record = step(reserved, PairingEvent::claim(attempt, device), 2);
    (public, DevicePairingStatus::Claimed(Box::new(record)))
}

enum Answer {
    Claimed,
    OtherAttempt,
    Refused(IntroductionRefusal),
    Redacted,
}

fn gateway(answer: Answer) -> (TcpStream, JoinHandle<Option<DeviceKey>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (socket, _) = listener.accept().unwrap();
    let peer = thread::spawn(move || {
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let transport = NativeTransport::accept(socket, &gateway_identity()).unwrap();
        let device = transport.device_proof().key();
        let mut channel = EnrollmentChannel::new(transport);
        let NativePairingRequest::IntroduceDevice(request) =
            decode_request(&channel.receive_envelope().unwrap()).unwrap()
        else {
            panic!("expected an introduction");
        };
        let statement = introduction_statement(IntroductionStatement {
            account: &request.account,
            device: &request.device,
            sign_in: &request.sign_in,
            native_key: &gateway_identity().public_key(),
            pairing_key: device.bytes(),
            attempt: request.attempt.bytes(),
            issued_at_ms: request.issued_at_ms,
            name: &request.device_name,
            platform: &request.platform,
        });
        let signing = signing_half(&phone_secret());
        assert!(signed_by(&signing, &statement, &request.signature));
        assert_eq!(request.account, ACCOUNT);
        assert_eq!(request.device, DEVICE);
        assert_eq!(request.sign_in, SIGN_IN);
        assert_eq!(request.device_name, "Saurav’s iPhone");
        assert_eq!(request.platform, PHONE_PLATFORM);
        assert_eq!(request.issued_at_ms, 1_765_400_000_001);
        let reply = match answer {
            Answer::Claimed => {
                let (public, status) = claimed(request.attempt, device);
                encode_status(public, &status).unwrap()
            }
            Answer::OtherAttempt => {
                let (public, status) = claimed(AttemptId::new([9; 16]), device);
                encode_status(public, &status).unwrap()
            }
            Answer::Refused(cause) => encode_introduction_refused(cause).unwrap(),
            Answer::Redacted => encode_refused().unwrap(),
        };
        channel.send_envelope(&reply).unwrap();
        Some(device)
    });
    (client, peer)
}

async fn introduce(
    store: Arc<Store>,
    answer: Answer,
) -> (
    Result<NativePairingStatus, NativeClientError>,
    Option<DeviceKey>,
) {
    let client = NativeEnrollmentClient::new(store, Arc::new(Time));
    let (stream, peer) = gateway(answer);
    let outcome = client
        .introduce(
            stream,
            gateway_identity().public_key(),
            introduction(),
            OsEntropy,
        )
        .await;
    (outcome, peer.join().unwrap())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_140_a_claimed_introduction_commits_the_new_key_pinned_to_the_gateway() {
    let store = Arc::new(Store::default());
    let (outcome, device) = introduce(store.clone(), Answer::Claimed).await;
    let NativePairingStatus::Claimed(consent) = outcome.unwrap() else {
        panic!("expected claimed");
    };
    let saved = store.saved.lock().unwrap().take().unwrap();
    assert_eq!(saved.device, *device.unwrap().bytes());
    assert_ne!(saved.device, [0x44; 32]);
    assert_eq!(
        saved.pin,
        spki_of(&DeviceKey::new(gateway_identity().public_key()))
    );
    assert_eq!(saved.pin, gateway_identity().public_spki());
    assert_eq!(saved.public, consent.public());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_141_each_introduction_refusal_is_typed_and_saves_nothing() {
    for cause in [
        IntroductionRefusal::NotThisAccount,
        IntroductionRefusal::Unavailable,
        IntroductionRefusal::Busy,
        IntroductionRefusal::RecentlyDeclined,
        IntroductionRefusal::Invalid,
    ] {
        let store = Arc::new(Store::default());
        let (outcome, _) = introduce(store.clone(), Answer::Refused(cause)).await;
        assert!(
            matches!(outcome, Err(NativeClientError::IntroductionRefused(seen)) if seen == cause)
        );
        assert!(store.saved.lock().unwrap().is_none());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_142_a_claim_for_another_attempt_or_a_redacted_refusal_saves_nothing() {
    let store = Arc::new(Store::default());
    let (outcome, _) = introduce(store.clone(), Answer::OtherAttempt).await;
    assert!(matches!(outcome, Err(NativeClientError::Phase)));
    assert!(store.saved.lock().unwrap().is_none());
    let (outcome, _) = introduce(store.clone(), Answer::Redacted).await;
    assert!(matches!(outcome, Err(NativeClientError::Refused)));
    assert!(store.saved.lock().unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_143_an_introduction_refuses_a_gateway_with_another_key() {
    let store = Arc::new(Store::default());
    let client = NativeEnrollmentClient::new(store.clone(), Arc::new(Time));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (socket, _) = listener.accept().unwrap();
    let peer = thread::spawn(move || {
        let impostor =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([0x23; 32]))).unwrap();
        NativeTransport::accept(socket, &impostor).is_err()
    });
    let outcome = client
        .introduce(
            stream,
            gateway_identity().public_key(),
            introduction(),
            OsEntropy,
        )
        .await;
    assert!(matches!(outcome, Err(NativeClientError::Handshake(_))));
    assert!(peer.join().unwrap());
    assert!(store.saved.lock().unwrap().is_none());
}
