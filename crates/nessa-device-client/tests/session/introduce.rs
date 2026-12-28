use super::*;
use crate::test_support::PrivateFixture;
use nessa_auth_pairing::adapters::pairing::NativeTransport;
use nessa_auth_pairing::{
    application::pairing::ClientPendingStore, application::pairing::PrivateKeyMaterial,
};
use nessa_auth_pairing::{
    domain::pairing::AttemptId, domain::pairing::ConsentClass, domain::pairing::ConsentIntent,
    domain::pairing::ConsentIntentId, domain::pairing::IntroductionRefusal,
    domain::pairing::InvitationId, domain::pairing::PairingEvent,
    domain::pairing::PairingInitiator, domain::pairing::PairingPolicy,
    domain::pairing::PairingRecord,
};
use nessa_auth_ports::{
    domain::AudienceId, domain::MembershipId, domain::OrganizationId, domain::PrincipalId,
    domain::Resource,
};
use nessa_client_core::pairing::IntroducingKey;
use nessa_local_storage::create_directory_beneath;
use nessa_protocol::pairing::wire::{
    decode_request, encode_introduction_refused, encode_status, NativePairingRequest,
};
use nessa_protocol::pairing::{DevicePairingStatus, EnrollmentChannel};
use nessa_protocol::relay::{read_frame, write_frame, RelayFrame};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};
use zeroize::Zeroizing;

struct Phone;
impl IntroducingKey for Phone {
    fn sign(&self, _: &[u8]) -> [u8; 64] {
        [0x33; 64]
    }
}

fn introduction() -> PhoneIntroduction {
    PhoneIntroduction {
        account: "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1".to_owned(),
        device: "device_d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1".to_owned(),
        sign_in: "sign_in_1".to_owned(),
        device_name: "iPhone".to_owned(),
        issued_at_ms: 1_765_400_000_001,
        key: Box::new(Phone),
    }
}

fn gateway() -> NativeIdentity {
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
    Refused(IntroductionRefusal),
}

fn relay_and_gateway(answer: Answer) -> (RelayAddress, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let relay = RelayAddress::try_from(listener.local_addr().unwrap().to_string()).unwrap();
    let serving = thread::spawn(move || {
        let joined = || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            assert!(matches!(
                read_frame(&mut socket).unwrap(),
                RelayFrame::Connect { key } if key == gateway().public_key()
            ));
            write_frame(&mut socket, &RelayFrame::Joined).unwrap();
            let transport = NativeTransport::accept(socket, &gateway()).unwrap();
            let device = transport.device_proof().key();
            (EnrollmentChannel::new(transport), device)
        };
        let (mut channel, device) = joined();
        let NativePairingRequest::IntroduceDevice(request) =
            decode_request(&channel.receive_envelope().unwrap()).unwrap()
        else {
            panic!("expected an introduction");
        };
        let claimed = claimed(request.attempt, device);
        let reply = match answer {
            Answer::Claimed => encode_status(claimed.0, &claimed.1).unwrap(),
            Answer::Refused(cause) => {
                channel
                    .send_envelope(&encode_introduction_refused(cause).unwrap())
                    .unwrap();
                return;
            }
        };
        channel.send_envelope(&reply).unwrap();
        let (mut channel, again) = joined();
        assert_eq!(again, device);
        let NativePairingRequest::Status(public) =
            decode_request(&channel.receive_envelope().unwrap()).unwrap()
        else {
            panic!("expected a status");
        };
        assert_eq!(public, claimed.0);
        channel
            .send_envelope(&encode_status(claimed.0, &claimed.1).unwrap())
            .unwrap();
    });
    (relay, serving)
}

struct Opened {
    _root: PrivateFixture,
    state: Arc<FilePairingState>,
    session: NativeSession,
}
fn relay_only() -> Opened {
    let root = PrivateFixture::new();
    create_directory_beneath(root.path(), Path::new("private")).unwrap();
    let state = Arc::new(FilePairingState::open(root.path(), Path::new("private")).unwrap());
    let session = NativeSession::compose(Dependencies {
        state: state.clone(),
        path: root.path().join("private/cache.sqlite"),
        address: None,
        connector: Arc::new(SocketConnector),
        entropy: Arc::new(OsEntropyFactory),
        files: Arc::new(OsCacheFiles),
        artifacts: Arc::new(DiskArtifactFiles),
        wall: Arc::new(Wall),
        clock: Arc::new(Monotonic::new()),
        pause: Arc::new(ThreadPause),
        runtime: Builder::new_current_thread().enable_all().build().unwrap(),
        product: ProductDependencies::default(),
    })
    .unwrap();
    Opened {
        _root: root,
        state,
        session,
    }
}

#[test]
fn spec_ndev_160_a_relay_only_introduction_is_claimed_saved_and_followed_through_the_relay() {
    let Opened {
        _root,
        state,
        session,
    } = relay_only();
    let (relay, serving) = relay_and_gateway(Answer::Claimed);
    let status = session
        .introduce(gateway().public_key(), Some(relay.clone()), introduction())
        .unwrap();
    assert!(matches!(status, NativePairingStatus::Claimed(_)));
    let pending = state.load_pending().unwrap().unwrap();
    assert_eq!(pending.gateway_pin(), &gateway().public_spki());
    let device = NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new(
        *pending.key().expose_bytes(),
    )))
    .unwrap()
    .public_key();
    assert_eq!(
        session.enrollment_short_fingerprint().unwrap(),
        Some(short_fingerprint_of(&device))
    );
    let followed = session.status().unwrap();
    assert!(matches!(
        followed.observation(),
        Some(NativePairingStatus::Claimed(_))
    ));
    serving.join().unwrap();
    let mut operation = session.enter(None).unwrap();
    assert_eq!(
        *operation.driver().product.relay.lock().unwrap(),
        Some(relay)
    );
}

#[test]
fn spec_ndev_161_a_refused_introduction_is_typed_and_leaves_nothing_pending() {
    for cause in [
        IntroductionRefusal::NotThisAccount,
        IntroductionRefusal::RecentlyDeclined,
    ] {
        let Opened {
            _root,
            state,
            session,
        } = relay_only();
        let (relay, serving) = relay_and_gateway(Answer::Refused(cause));
        let refused = session.introduce(gateway().public_key(), Some(relay), introduction());
        assert_eq!(
            refused.unwrap_err(),
            SessionFailure::Enrollment(NativeClientError::IntroductionRefused(cause))
        );
        serving.join().unwrap();
        assert!(state.load_pending().unwrap().is_none());
        assert_eq!(session.enrollment_short_fingerprint().unwrap(), None);
    }
}

#[test]
fn spec_ndev_162_an_offline_relay_is_away_and_no_route_is_nothing_to_dial() {
    let Opened { _root, session, .. } = relay_only();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let relay = RelayAddress::try_from(listener.local_addr().unwrap().to_string()).unwrap();
    let serving = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        read_frame(&mut socket).unwrap();
        write_frame(&mut socket, &RelayFrame::Offline).unwrap();
    });
    assert_eq!(
        session
            .introduce(gateway().public_key(), Some(relay), introduction())
            .unwrap_err(),
        SessionFailure::Enrollment(NativeClientError::Away)
    );
    serving.join().unwrap();
    assert_eq!(
        session
            .introduce(gateway().public_key(), None, introduction())
            .unwrap_err(),
        SessionFailure::Enrollment(NativeClientError::Io(ErrorKind::AddrNotAvailable))
    );
}
