use super::*;
use crate::test_support::PrivateFixture;
use nessa_auth_pairing::{
    adapters::pairing::FilePairingState, adapters::pairing::NativeIdentity,
    application::pairing::ClientPendingStore, application::pairing::PrivateKeyMaterial,
    domain::pairing::AttemptId, domain::pairing::ConsentClass, domain::pairing::ConsentIntentId,
    domain::pairing::InvitationId, domain::pairing::PublicIntent,
};
use nessa_auth_ports::{domain::CredentialId, domain::ResourceId};
use nessa_client_core::retained::{
    ArtifactFault, ArtifactFaultKind, ArtifactFetch, ArtifactFileStep, ArtifactFiles,
    ArtifactFreshness, ArtifactOpenError, ArtifactRequest, FetchFiles, FileStep,
};
use nessa_local_storage::create_directory_beneath;
use nessa_product_values::shapes::SessionErrorCode;
use std::fs;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

struct Refusing {
    calls: AtomicUsize,
}
impl EnrollmentConnector for Refusing {
    fn connect(
        &self,
        _: Option<SocketAddr>,
        _: Option<(&RelayAddress, &[u8; 44])>,
    ) -> Result<TcpStream, NativeClientError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(NativeClientError::Io(ErrorKind::ConnectionRefused))
    }
}
fn intent() -> PublicIntent {
    PublicIntent::new(
        InvitationId::new([1; 16]),
        AttemptId::new([2; 16]),
        ConsentIntentId::new([3; 16]),
        u64::MAX,
        u64::MAX,
        ConsentClass::DeviceRead,
    )
    .unwrap()
}
fn identity(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(zeroize::Zeroizing::new([seed; 32]))).unwrap()
}
fn issued(state: &FilePairingState, credential: &str, receiver: &str) {
    state
        .save_pending(
            identity(7).key_material(),
            &identity(8).public_spki(),
            intent(),
            None,
        )
        .unwrap();
    state
        .save_credential(
            &CredentialId::new(credential).unwrap(),
            &ResourceId::new(receiver).unwrap(),
            intent(),
        )
        .unwrap();
}

struct Opened {
    root: PrivateFixture,
    state: Arc<FilePairingState>,
    connector: Arc<Refusing>,
    session: NativeSession,
}
struct Steps(AtomicU64);
impl Clock for Steps {
    fn elapsed_ms(&self) -> u64 {
        self.0.fetch_add(7, Ordering::SeqCst)
    }
}
fn opened() -> Opened {
    compose_opened(Arc::new(Monotonic::new()))
}
fn compose_opened(clock: Arc<dyn Clock>) -> Opened {
    let root = PrivateFixture::new();
    create_directory_beneath(root.path(), Path::new("private")).unwrap();
    let state = Arc::new(FilePairingState::open(root.path(), Path::new("private")).unwrap());
    issued(&state, "issued-a", "receiver-a");
    let connector = Arc::new(Refusing {
        calls: AtomicUsize::new(0),
    });
    let session = NativeSession::compose(Dependencies {
        state: state.clone(),
        path: root.path().join("private/cache.sqlite"),
        address: Some("127.0.0.1:9".parse().unwrap()),
        connector: connector.clone(),
        entropy: Arc::new(OsEntropyFactory),
        files: Arc::new(OsCacheFiles),
        artifacts: Arc::new(DiskArtifactFiles),
        wall: Arc::new(Wall),
        clock,
        pause: Arc::new(ThreadPause),
        runtime: Builder::new_current_thread().enable_all().build().unwrap(),
        product: ProductDependencies::default(),
    })
    .unwrap();
    Opened {
        root,
        state,
        connector,
        session,
    }
}

#[test]
fn a_replaced_receiver_stamp_reads_nothing_and_dials_nothing() {
    let Opened {
        root,
        state,
        connector,
        session,
    } = opened();
    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let cache = root.path().join("private/cache.sqlite");
    let first = session.bind_saved_receiver().unwrap();
    assert_eq!(session.bind_saved_receiver().unwrap(), first);
    state.end_enrollment(intent()).unwrap();
    issued(&state, "issued-b", "receiver-b");
    assert!(matches!(
        session.published_transcript(&first, &conversation, Uuid::nil()),
        Err(SessionFailure::Fenced(PhoneFence::Replaced))
    ));
    assert!(matches!(
        session.published_catalogue_page(&first, None, 1),
        Err(SessionFailure::Fenced(PhoneFence::Replaced))
    ));
    assert!(!cache.exists(), "a replaced stamp opens no cache");
    assert_eq!(connector.calls.load(Ordering::SeqCst), 0);

    let second = session.bind_saved_receiver().unwrap();
    assert_ne!(second.generation(), first.generation());
    assert!(matches!(
        session.published_transcript(&second, &conversation, Uuid::nil()),
        Ok(RetainedTranscript::NotLoaded)
    ));
    assert!(matches!(
        session.published_catalogue_page(&second, None, 1),
        Ok(None)
    ));
    let output = root.path().join("private/held.bin");
    fs::write(&output, b"ab").unwrap();
    let digest = "sha256:fb8e20fc2e4c3f248c60c39bd652f3c1347298bb977b8b4d5903b85055620603";
    let request = ArtifactRequest::new(
        &conversation,
        digest,
        "application/octet-stream",
        2,
        &output,
    );
    let fetched = session
        .fetch_artifact(&second, &request, ReadStop::new())
        .unwrap();
    assert!(fetched.initial().is_none() && fetched.recheck().is_none());
    assert_eq!(
        fetched.fetched().unwrap().as_ref().unwrap().outcome(),
        Ok(ArtifactFreshness::LocalMatch { bytes: 2 })
    );
    assert!(matches!(
        session.fetch_artifact(&first, &request, ReadStop::new()),
        Err(SessionFailure::Fenced(PhoneFence::Replaced))
    ));
    assert_eq!(connector.calls.load(Ordering::SeqCst), 0);
    session.close().unwrap();
    assert_eq!(session.publication(), Err(SessionFailure::Closed));
}

#[test]
fn a_missing_file_reports_the_connector_failure() {
    let Opened {
        root,
        connector,
        session,
        ..
    } = opened();
    let stamp = session.bind_saved_receiver().unwrap();
    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let output = root.path().join("private/missing.bin");
    let request = ArtifactRequest::new(
        &conversation,
        "sha256:fb8e20fc2e4c3f248c60c39bd652f3c1347298bb977b8b4d5903b85055620603",
        "application/octet-stream",
        2,
        &output,
    );
    let admitted = session
        .fetch_artifact(&stamp, &request, ReadStop::new())
        .unwrap();
    assert!(matches!(
        admitted.initial(),
        Some(SessionStatus::ReadOnly(Err(NativeClientError::Io(
            ErrorKind::ConnectionRefused
        ))))
    ));
    assert!(admitted.fetched().is_none() && admitted.recheck().is_none());
    assert_eq!(connector.calls.load(Ordering::SeqCst), 1);
    session.close().unwrap();
}

struct RefusingFiles;
impl ArtifactFiles for RefusingFiles {
    fn open(
        &self,
        _: &ArtifactRequest<'_>,
    ) -> Result<Box<dyn FetchFiles + Send>, ArtifactOpenError> {
        Err(ArtifactOpenError::File(FileStep::Open))
    }
}

#[test]
fn an_injected_held_file_port_is_the_fetch_filesystem() {
    let root = PrivateFixture::new();
    create_directory_beneath(root.path(), Path::new("private")).unwrap();
    let session = compose_files(
        &root,
        Arc::new(OsEntropyFactory),
        Arc::new(OsCacheFiles),
        Arc::new(RefusingFiles),
    )
    .unwrap();
    let stamp = session.bind_saved_receiver().unwrap();
    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let output = root.path().join("private/not-created.bin");
    let request = ArtifactRequest::new(
        &conversation,
        "sha256:fb8e20fc2e4c3f248c60c39bd652f3c1347298bb977b8b4d5903b85055620603",
        "application/octet-stream",
        2,
        &output,
    );
    let admitted = session
        .fetch_artifact(&stamp, &request, ReadStop::new())
        .unwrap();
    assert!(admitted.initial().is_none() && admitted.recheck().is_none());
    assert_eq!(
        admitted.fetched().unwrap().as_ref().unwrap().outcome(),
        Err(ArtifactFault::progress(
            ArtifactFaultKind::File(ArtifactFileStep::Open),
            0,
            0,
        ))
    );
    assert!(!output.exists());
    session.close().unwrap();
}

#[test]
fn a_successful_purge_releases_the_publication_without_an_observation() {
    let Opened {
        root: _root,
        session,
        ..
    } = opened();
    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let first = session.bind_saved_receiver().unwrap();
    {
        let mut operation = session.enter(None).unwrap();
        operation.driver().note_publication(None, false);
    }
    assert_eq!(session.publication().unwrap(), first);
    {
        let mut operation = session.enter(None).unwrap();
        operation.driver().note_publication(None, true);
    }
    assert!(matches!(
        session.publication(),
        Err(SessionFailure::Fenced(PhoneFence::Unbound))
    ));
    let second = session.bind_saved_receiver().unwrap();
    assert_ne!(second.generation(), first.generation());
    assert!(matches!(
        session.published_transcript(&first, &conversation, Uuid::nil()),
        Err(SessionFailure::Fenced(PhoneFence::Replaced))
    ));
    session.close().unwrap();
}

#[test]
fn a_replacement_session_refuses_the_closed_sessions_stamp() {
    let Opened {
        root,
        state,
        connector,
        session,
    } = opened();
    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let earlier = session.bind_saved_receiver().unwrap();
    session.close().unwrap();
    let replacement = NativeSession::compose(Dependencies {
        state,
        path: root.path().join("private/cache.sqlite"),
        address: Some("127.0.0.1:9".parse().unwrap()),
        connector: connector.clone(),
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
    let current = replacement.bind_saved_receiver().unwrap();
    assert_eq!(current.generation(), earlier.generation());
    assert_eq!(current.receiver(), earlier.receiver());
    assert_ne!(current.lease(), earlier.lease());
    assert!(matches!(
        replacement.published_transcript(&earlier, &conversation, Uuid::nil()),
        Err(SessionFailure::Fenced(PhoneFence::Replaced))
    ));
    assert_eq!(connector.calls.load(Ordering::SeqCst), 0);
    assert!(matches!(
        replacement.published_transcript(&current, &conversation, Uuid::nil()),
        Ok(RetainedTranscript::NotLoaded)
    ));
    replacement.close().unwrap();
}

struct StampEntropy([u8; 16]);
impl RngCore for StampEntropy {
    fn next_u32(&mut self) -> u32 {
        0
    }
    fn next_u64(&mut self) -> u64 {
        0
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.try_fill_bytes(dest).unwrap();
    }
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), EntropyError> {
        for (index, byte) in dest.iter_mut().enumerate() {
            let step = u8::try_from(index / self.0.len()).unwrap_or(u8::MAX);
            *byte = self.0[index % self.0.len()].wrapping_add(step);
        }
        Ok(())
    }
}
impl CryptoRng for StampEntropy {}
struct StampFactory([u8; 16]);
impl EnrollmentEntropyFactory for StampFactory {
    fn create(&self) -> Box<dyn EnrollmentEntropy> {
        Box::new(StampEntropy(self.0))
    }
}
struct DryEntropy;
impl RngCore for DryEntropy {
    fn next_u32(&mut self) -> u32 {
        0
    }
    fn next_u64(&mut self) -> u64 {
        0
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.try_fill_bytes(dest).unwrap();
    }
    fn try_fill_bytes(&mut self, _: &mut [u8]) -> Result<(), EntropyError> {
        Err(EntropyError::from(
            std::num::NonZeroU32::new(EntropyError::CUSTOM_START).unwrap(),
        ))
    }
}
impl CryptoRng for DryEntropy {}
struct DryFactory;
impl EnrollmentEntropyFactory for DryFactory {
    fn create(&self) -> Box<dyn EnrollmentEntropy> {
        Box::new(DryEntropy)
    }
}
fn compose_with(
    root: &PrivateFixture,
    entropy: Arc<dyn EnrollmentEntropyFactory>,
) -> Result<NativeSession, SessionFailure> {
    compose_files(
        root,
        entropy,
        Arc::new(OsCacheFiles),
        Arc::new(DiskArtifactFiles),
    )
}
fn compose_files(
    root: &PrivateFixture,
    entropy: Arc<dyn EnrollmentEntropyFactory>,
    files: Arc<dyn CacheFiles>,
    artifacts: Arc<dyn ArtifactFiles>,
) -> Result<NativeSession, SessionFailure> {
    let state = Arc::new(FilePairingState::open(root.path(), Path::new("private")).unwrap());
    issued(&state, "issued-a", "receiver-a");
    NativeSession::compose(Dependencies {
        state,
        path: root.path().join("private/cache.sqlite"),
        address: Some("127.0.0.1:9".parse().unwrap()),
        connector: Arc::new(Refusing {
            calls: AtomicUsize::new(0),
        }),
        entropy,
        files,
        artifacts,
        wall: Arc::new(Wall),
        clock: Arc::new(Monotonic::new()),
        pause: Arc::new(ThreadPause),
        runtime: Builder::new_current_thread().enable_all().build().unwrap(),
        product: ProductDependencies::default(),
    })
}

#[test]
fn the_publication_lease_is_the_identity_composition_injected() {
    let first = PrivateFixture::new();
    let second = PrivateFixture::new();
    create_directory_beneath(first.path(), Path::new("private")).unwrap();
    create_directory_beneath(second.path(), Path::new("private")).unwrap();
    let instance = [9u8; 16];
    let session = compose_with(&first, Arc::new(StampFactory(instance))).unwrap();
    let stamp = session.bind_saved_receiver().unwrap();
    assert_eq!(stamp.lease().as_bytes(), &instance);
    let other = compose_with(&second, Arc::new(StampFactory([4u8; 16]))).unwrap();
    let rebound = other.bind_saved_receiver().unwrap();
    assert_eq!(rebound.lease().as_bytes(), &[4u8; 16]);
    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    assert!(matches!(
        other.published_transcript(&stamp, &conversation, Uuid::nil()),
        Err(SessionFailure::Fenced(PhoneFence::Replaced))
    ));
    session.close().unwrap();
    other.close().unwrap();
}

struct BlindFiles;
impl CacheFiles for BlindFiles {
    fn presence(&self, _: &Path) -> Result<CacheFilePresence, std::io::Error> {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "cache metadata",
        ))
    }
}

#[test]
fn a_refused_artifact_is_an_authority_failure_and_a_transport_failure_is_not() {
    let refused = ArtifactFetch::decided(
        Err(ArtifactFault::progress(
            ArtifactFaultKind::Gateway(ReadFailure::Refused),
            0,
            0,
        )),
        1,
    );
    assert!(super::artifact_authority_refused(refused.outcome()));
    let unreachable = ArtifactFetch::decided(
        Err(ArtifactFault::progress(
            ArtifactFaultKind::Gateway(ReadFailure::Unreachable),
            1,
            0,
        )),
        1,
    );
    assert!(!super::artifact_authority_refused(unreachable.outcome()));
    let fresh = ArtifactFetch::decided(Ok(ArtifactFreshness::LocalMatch { bytes: 2 }), 1);
    assert!(!super::artifact_authority_refused(fresh.outcome()));
    for code in [
        SessionErrorCode::SessionDeleted,
        SessionErrorCode::SessionNotFound,
        SessionErrorCode::AttachmentNotFound,
        SessionErrorCode::AttachmentUnavailable,
        SessionErrorCode::NotSupported,
        SessionErrorCode::InvalidRequest,
        SessionErrorCode::AttachmentLimitReached,
    ] {
        let terminal = ArtifactFetch::decided(
            Err(ArtifactFault::progress(
                ArtifactFaultKind::Gateway(ReadFailure::Product(code)),
                0,
                0,
            )),
            1,
        );
        assert!(
            !super::artifact_authority_refused(terminal.outcome()),
            "{code:?}"
        );
    }
}

#[test]
fn a_cache_file_that_cannot_be_stated_does_not_bind() {
    let root = PrivateFixture::new();
    create_directory_beneath(root.path(), Path::new("private")).unwrap();
    let session = compose_files(
        &root,
        Arc::new(StampFactory([1u8; 16])),
        Arc::new(BlindFiles),
        Arc::new(DiskArtifactFiles),
    )
    .unwrap();
    assert!(matches!(
        session.bind_saved_receiver(),
        Err(SessionFailure::Cache(ReadFailure::Cache))
    ));
    assert!(matches!(
        session.publication(),
        Err(SessionFailure::Fenced(PhoneFence::Unbound))
    ));
    session.close().unwrap();
}

#[test]
fn a_lease_identity_the_source_refuses_opens_no_session() {
    let root = PrivateFixture::new();
    create_directory_beneath(root.path(), Path::new("private")).unwrap();
    assert!(matches!(
        compose_with(&root, Arc::new(DryFactory)),
        Err(SessionFailure::Enrollment(NativeClientError::Entropy))
    ));
}

#[test]
fn a_local_match_reports_the_session_clock() {
    let Opened {
        root,
        connector,
        session,
        ..
    } = compose_opened(Arc::new(Steps(AtomicU64::new(0))));
    let stamp = session.bind_saved_receiver().unwrap();
    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let output = root.path().join("private/held.bin");
    fs::write(&output, b"ab").unwrap();
    let request = ArtifactRequest::new(
        &conversation,
        "sha256:fb8e20fc2e4c3f248c60c39bd652f3c1347298bb977b8b4d5903b85055620603",
        "application/octet-stream",
        2,
        &output,
    );
    let fetched = session
        .fetch_artifact(&stamp, &request, ReadStop::new())
        .unwrap();
    assert!(fetched.initial().is_none() && fetched.recheck().is_none());
    let decided = fetched.fetched().unwrap().as_ref().unwrap();
    assert_eq!(
        decided.outcome(),
        Ok(ArtifactFreshness::LocalMatch { bytes: 2 })
    );
    assert_eq!(decided.elapsed_ms(), 7);
    assert_eq!(connector.calls.load(Ordering::SeqCst), 0);
    session.close().unwrap();
}

#[test]
fn refresh_follow_and_artifact_pass_the_sessions_relay_and_report_away_when_offline_and_dial_none_once_forgotten(
) {
    use nessa_auth_pairing::{
        domain::pairing::ConsentIntent, domain::pairing::PairingEvent,
        domain::pairing::PairingInitiator, domain::pairing::PairingPolicy,
        domain::pairing::PairingRecord,
    };
    use nessa_auth_ports::{
        domain::AudienceId, domain::MembershipId, domain::OrganizationId, domain::PrincipalId,
        domain::Resource,
    };
    use nessa_protocol::{
        pairing::{
            wire::{self, NativePairingRequest},
            DevicePairingStatus, EnrollmentChannel,
        },
        relay::{read_frame, write_frame, RelayAddress, RelayFrame},
        tunnel::TunnelSecret,
    };
    use std::net::TcpListener;
    use std::thread;

    let root = PrivateFixture::new();
    create_directory_beneath(root.path(), Path::new("private")).unwrap();
    let state = Arc::new(FilePairingState::open(root.path(), Path::new("private")).unwrap());

    let public = PublicIntent::new(
        InvitationId::new([1; 16]),
        AttemptId::new([2; 16]),
        ConsentIntentId::new([3; 16]),
        1,
        600_000,
        ConsentClass::DeviceRead,
    )
    .unwrap();
    let consent_intent = ConsentIntent::new(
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
    let device = identity(7).device_key();
    let owner = PairingInitiator::Principal(PrincipalId::new("owner").unwrap());
    let credential = CredentialId::new("issued-a").unwrap();
    let stage_request = AttemptId::new([6; AttemptId::LENGTH]);
    let step = |record: PairingRecord, event: PairingEvent, actor: PairingInitiator, at: u64| {
        record.transition(event, actor, at).unwrap().after().clone()
    };
    let initial = PairingRecord::new(
        public.invitation(),
        consent_intent,
        0,
        PairingPolicy::initial(),
    )
    .unwrap();
    let reserved = step(
        initial,
        PairingEvent::reserve(public.attempt(), device, [5; 32]),
        PairingInitiator::Device(device),
        1,
    );
    let claimed = step(
        reserved,
        PairingEvent::claim(public.attempt(), device),
        PairingInitiator::Device(device),
        2,
    );
    let approved = step(
        claimed,
        PairingEvent::approve(device, public.generation()),
        owner.clone(),
        3,
    );
    let staged = step(
        approved,
        PairingEvent::stage(credential.clone(), stage_request, public.generation()),
        owner.clone(),
        4,
    );
    let received = step(
        staged,
        PairingEvent::receiver(
            credential.clone(),
            stage_request,
            ResourceId::new("receiver-a").unwrap(),
            1,
            public.generation(),
        ),
        PairingInitiator::System,
        5,
    );
    let record = step(
        received,
        PairingEvent::activate(public.generation()),
        owner,
        6,
    );
    state
        .save_pending(
            identity(7).key_material(),
            &identity(8).public_spki(),
            public,
            None,
        )
        .unwrap();
    state
        .save_credential(&credential, &ResourceId::new("receiver-a").unwrap(), public)
        .unwrap();

    let closed_lan_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_lan_addr = closed_lan_listener.local_addr().unwrap();
    drop(closed_lan_listener);

    let status_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let status_addr = status_listener.local_addr().unwrap();
    struct StatusPeer(SocketAddr);
    impl EnrollmentConnector for StatusPeer {
        fn connect(
            &self,
            _: Option<SocketAddr>,
            _: Option<(&RelayAddress, &[u8; 44])>,
        ) -> Result<TcpStream, NativeClientError> {
            TcpStream::connect_timeout(&self.0, Duration::from_secs(3))
                .map_err(|error| NativeClientError::Io(error.kind()))
        }
    }

    let status_peer = thread::spawn(move || {
        let status = DevicePairingStatus::Active {
            record: Box::new(record),
            access_epoch: 1,
            tunnel_secret: TunnelSecret::new([9; 32]),
        };
        let encoded = wire::encode_status(public, &status).unwrap();
        for _ in 0..5 {
            let (socket, _) = status_listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            socket
                .set_write_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let transport = nessa_auth_pairing::adapters::pairing::NativeTransport::accept(
                socket,
                &identity(8),
            )
            .unwrap();
            let mut channel = EnrollmentChannel::new(transport);
            let NativePairingRequest::Status(seen) =
                wire::decode_request(&channel.receive_envelope().unwrap()).unwrap()
            else {
                panic!("expected status request");
            };
            assert_eq!(seen, public);
            channel.send_envelope(&encoded).unwrap();
        }
    });

    let relay_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let relay_addr = relay_listener.local_addr().unwrap();
    let expected_key = identity(8).public_key();
    let offline_relay = thread::spawn(move || {
        for _ in 0..3 {
            let (mut socket, _) = relay_listener.accept().unwrap();
            assert_eq!(
                read_frame(&mut socket).unwrap(),
                RelayFrame::Connect { key: expected_key }
            );
            write_frame(&mut socket, &RelayFrame::Offline).unwrap();
        }
        relay_listener
    });

    let session = NativeSession::compose(Dependencies {
        state,
        path: root.path().join("private/cache.sqlite"),
        address: Some(closed_lan_addr),
        connector: Arc::new(StatusPeer(status_addr)),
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
    session
        .remember_relay(Some(
            RelayAddress::try_from(relay_addr.to_string()).unwrap(),
        ))
        .unwrap();

    let status = session.status().unwrap();
    assert!(status.settled_status().is_some());
    let stamp = session.publication().unwrap();

    let refreshed = session.refresh(ReadStop::new()).unwrap();
    assert_eq!(refreshed.read().unwrap().result(), &Err(ReadFailure::Away));

    let conversation = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let followed = session
        .follow(&conversation, None, ReadStop::new())
        .unwrap();
    assert_eq!(followed.followed(), Some(&Err(ReadFailure::Away)));

    let output = root.path().join("private/away.bin");
    let request = ArtifactRequest::new(
        &conversation,
        "sha256:fb8e20fc2e4c3f248c60c39bd652f3c1347298bb977b8b4d5903b85055620603",
        "application/octet-stream",
        2,
        &output,
    );
    let artifact = session
        .fetch_artifact(&stamp, &request, ReadStop::new())
        .unwrap();
    assert_eq!(
        artifact.fetched().unwrap().as_ref().unwrap_err(),
        &ReadFailure::Away
    );

    let relay_listener = offline_relay.join().unwrap();
    session.remember_relay(None).unwrap();
    let unrelayed = session.refresh(ReadStop::new()).unwrap();
    assert_eq!(
        unrelayed.read().unwrap().result(),
        &Err(ReadFailure::Unreachable)
    );
    relay_listener.set_nonblocking(true).unwrap();
    assert_eq!(
        relay_listener.accept().map(|_| ()).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock,
        "a session that forgot its relay dials none"
    );

    session.close().unwrap();
    status_peer.join().unwrap();
}
