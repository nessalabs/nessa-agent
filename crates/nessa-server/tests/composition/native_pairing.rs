use super::*;
use crate::app::dependencies::RuntimeDependencies;
use crate::composition::local_auth::SystemClock;
use crate::product::ProductDependencies;
use crate::test_common::bootstrap::OwnerBootstrap;
use nessa_auth::{
    application::session::{AuthenticateSession, AuthenticatedSession},
    domain::{AudienceId, OrganizationId, ResourceId},
};
use nessa_auth_adapters::{
    cedar::CedarPolicyEvaluator,
    local::{DeviceStore, RegistryFile, SignInStore},
};
use nessa_auth_pairing::{
    application::pairing::{PairingStore, PairingStoreError, PrivateStateError},
    domain::pairing::ConsentClass,
};
use nessa_device_pairing::infrastructure::{GatewayIdentityError, PairingRuntimeError};
use std::{io::Read, time::Duration};
use tempfile::TempDir;

const WAIT: Duration = Duration::from_secs(30);

struct Namespace {
    directory: TempDir,
}
impl Namespace {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        nessa_local_storage::create_directory(&directory.path().join("namespace/auth")).unwrap();
        Self { directory }
    }
    fn root(&self) -> PathBuf {
        self.directory.path().join("namespace")
    }
    fn receivers(&self) -> Arc<LocalReceiverAuthority> {
        let path = super::super::local_auth::receiver_journal(&self.root());
        nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
        Arc::new(LocalReceiverAuthority::open(&path, "policy", Arc::new(SystemClock)).unwrap())
    }
    fn registry(&self) -> Arc<RegistryFile> {
        Arc::new(
            RegistryFile::open(
                self.root().join("auth"),
                "credentials.json",
                std::sync::Arc::new(
                    nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap(),
                ),
            )
            .unwrap(),
        )
    }
    async fn bootstrap(&self) -> AuthenticatedSession {
        let registry = Arc::new(SignInStore::new(self.registry()));
        let issued = registry
            .bootstrap(
                OwnerBootstrap::new(
                    SystemClock.unix_seconds() - 1,
                    ["machines.manage", "sessions.history", "artifacts.read"],
                )
                .build(),
            )
            .unwrap();
        AuthenticateSession {
            policy: &nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap(),
            verifier: registry.as_ref(),
            access: registry.as_ref(),
            clock: &SystemClock,
        }
        .execute(&issued.evidence, &AudienceId::new("gateway").unwrap())
        .await
        .unwrap()
    }
    fn inputs(&self, file: Arc<RegistryFile>) -> NativeInputs {
        NativeInputs {
            namespace: self.root(),
            devices: Arc::new(DeviceStore::new(Arc::clone(&file))),
            registry: Arc::new(SignInStore::new(file)),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            receivers: self.receivers(),
            phone_alerts: Arc::new(
                nessa_device_pairing::alerts::infrastructure::FilePhoneAlerts::open(
                    &self.root(),
                    Arc::new(SystemClock),
                ),
            ),
            clock: Arc::new(SystemClock),
            deadline_clock: RuntimeDependencies::default().clock,
            gateway: Resource::new(
                OrganizationId::new("org").unwrap(),
                ResourceId::new("gateway").unwrap(),
            ),
            audience: AudienceId::new("gateway").unwrap(),
            org_relay: None,
        }
    }
    fn key_file(&self) -> PathBuf {
        self.root().join(PRIVATE_DIRECTORY).join("gateway-key")
    }
}

fn linked(state: ProductRouteState) -> ProductRouteState {
    let reach = (
        nessa_device_pairing::application::LinkingSwitch::new(true),
        None,
        None,
    );
    let areas = crate::composition::machines_area::linked_devices(&state, None, reach);
    state.with_areas(areas)
}

fn paired(state: ProductRouteState, commands: Arc<PairingOwnerCommands>) -> ProductRouteState {
    linked(state.with_pairing(commands))
}

fn product(file: Arc<RegistryFile>) -> ProductRouteState {
    let devices = Arc::new(DeviceStore::new(Arc::clone(&file)));
    let registry = Arc::new(SignInStore::new(file));
    ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            owner_phone_purpose: devices,
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: None,
            verifier: registry.clone(),
            access: registry,
            clock: Arc::new(SystemClock),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: RuntimeDependencies::default().clock,
            agents: Arc::new(
                nessa_gateway::product::shown_agents::stand_in::ListedAgents::default(),
            ),
        },
    )
    .with_build_version(nessa_gateway_host::env::VERSION)
}

fn loopback() -> (NativeConfig, std::net::TcpListener) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let listen_address = listener.local_addr().unwrap();
    (
        NativeConfig {
            listen_address,
            record_carrier: Some(false),
            desktop_live_record: false,
            relay: None,
            advertised_address: None,
            tunnel: None,
        },
        listener,
    )
}

fn unpublished() -> NativeConfig {
    NativeConfig {
        listen_address: "127.0.0.1:0".parse().unwrap(),
        record_carrier: Some(false),
        desktop_live_record: false,
        relay: None,
        advertised_address: None,
        tunnel: None,
    }
}

fn adopt(prepared: PreparedNative, listener: std::net::TcpListener) -> PreparedNative {
    listener.set_nonblocking(true).unwrap();
    prepared.on_socket(tokio::net::TcpListener::from_std(listener).unwrap())
}

async fn prepared_loopback(
    inputs: NativeInputs,
) -> (
    PreparedNative,
    PairingOwnerCommands,
    std::sync::Arc<PeerCommands>,
) {
    let (config, listener) = loopback();
    let (prepared, commands, peers) = prepare(&config, inputs).await.unwrap();
    (adopt(prepared, listener), commands, peers)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_startup_history_without_key_refuses_before_bind() {
    for whole_directory in [false, true] {
        let namespace = Namespace::new();
        let session = namespace.bootstrap().await;
        let registry = namespace.registry();
        let (prepared, commands, peers) =
            prepare(&unpublished(), namespace.inputs(registry.clone()))
                .await
                .unwrap();
        assert!(namespace.key_file().exists());
        let created = commands
            .create(&session, ConsentClass::DeviceRead, false)
            .await
            .unwrap();
        drop((prepared, commands, peers));
        drop(registry);
        if whole_directory {
            std::fs::remove_dir_all(namespace.root().join(PRIVATE_DIRECTORY)).unwrap();
        } else {
            std::fs::remove_file(namespace.key_file()).unwrap();
        }
        let registry = namespace.registry();
        let refused = prepare(&unpublished(), namespace.inputs(registry.clone())).await;
        let refused = refused.err();
        assert!(
            if whole_directory {
                matches!(
                    refused,
                    Some(RunError::Native(NativeFailure::Identity(
                        GatewayIdentityError::Registry(PairingStoreError::GatewayKeyHistoryExists)
                    )))
                )
            } else {
                matches!(
                    refused,
                    Some(RunError::Native(NativeFailure::Identity(
                        GatewayIdentityError::PrivateState(PrivateStateError::Corrupt)
                    )))
                )
            },
            "{refused:?}"
        );
        assert!(!namespace.key_file().exists(), "no key is regenerated");
        assert_eq!(
            DeviceStore::new(Arc::clone(&registry))
                .read_pairing(created.record().id())
                .unwrap(),
            *created.record(),
            "history is not erased"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_bind_failure_preserves_key_and_history() {
    let namespace = Namespace::new();
    let session = namespace.bootstrap().await;
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = taken.local_addr().unwrap();
    let registry = namespace.registry();
    let (prepared, commands, peers) = prepare(
        &NativeConfig {
            listen_address: address,
            record_carrier: Some(false),
            desktop_live_record: false,
            relay: None,
            advertised_address: None,
            tunnel: None,
        },
        namespace.inputs(registry.clone()),
    )
    .await
    .unwrap();
    let created = commands
        .create(&session, ConsentClass::DeviceRead, false)
        .await
        .unwrap();
    let key = std::fs::read(namespace.key_file()).unwrap();
    let Err(RunError::Native(NativeFailure::Bind {
        address: refused,
        source,
    })) = bind(
        prepared,
        RuntimeDependencies::default().clock,
        product(registry.clone()),
    )
    .await
    else {
        panic!("a taken native address must refuse startup");
    };
    assert_eq!(refused, address);
    assert_eq!(source.kind(), ErrorKind::AddrInUse);
    assert_eq!(std::fs::read(namespace.key_file()).unwrap(), key);
    assert_eq!(
        DeviceStore::new(Arc::clone(&registry))
            .read_pairing(created.record().id())
            .unwrap(),
        *created.record()
    );
    drop((commands, peers));
    drop(registry);
    drop(taken);
    let registry = namespace.registry();
    let (prepared, _commands, _peers) = prepared_loopback(namespace.inputs(registry.clone())).await;
    bind(
        prepared,
        RuntimeDependencies::default().clock,
        product(registry),
    )
    .await
    .unwrap();
    assert_eq!(std::fs::read(namespace.key_file()).unwrap(), key);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_shutdown_joins_a_held_peer() {
    let namespace = Namespace::new();
    let session = namespace.bootstrap().await;
    let registry = namespace.registry();
    let (prepared, commands, _peers) = prepared_loopback(namespace.inputs(registry.clone())).await;
    let bound = bind(
        prepared,
        RuntimeDependencies::default().clock,
        product(registry),
    )
    .await
    .unwrap();
    let address = bound.local_address();
    let (failure, failed) = watch::channel(None);
    let mut running = start(bound, failure);
    let mut peer = std::net::TcpStream::connect(address).unwrap();
    peer.set_read_timeout(Some(WAIT)).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    running.signal_stop();
    let joined = tokio::time::timeout(WAIT, running.join()).await;
    assert!(
        matches!(joined, Ok(Ok(()))),
        "the drain is joined: {joined:?}"
    );
    let mut byte = [0; 1];
    assert!(matches!(peer.read(&mut byte), Ok(0) | Err(_)));
    assert!(matches!(
        commands
            .create(&session, ConsentClass::DeviceRead, false)
            .await,
        Err(PairingRuntimeError::ShuttingDown)
    ));
    assert!(
        failed.borrow().is_none(),
        "a stop is not a listener failure"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn faulted_listener_join_reports_the_fault_without_reconciling() {
    let namespace = Namespace::new();
    namespace.bootstrap().await;
    let registry = namespace.registry();
    let (prepared, _commands, _peers) = prepared_loopback(namespace.inputs(registry.clone())).await;
    let bound = bind(
        prepared,
        RuntimeDependencies::default().clock,
        product(registry),
    )
    .await
    .unwrap();
    let running = RunningNative {
        gateway: bound.gateway.clone(),
        stop: None,
        task: tokio::spawn(async { panic!("native listener fault") }),
        relays: Vec::new(),
        poller: bound.start_poller(),
        peers: bound.peers.clone(),
        audit: bound.audit.clone(),
        announced: None,
        lan: None,
        tunnel: None,
        tasks: nessa_deployment::infrastructure::TermTasks::new(),
        cleanup_tasks: nessa_deployment::infrastructure::TermTasks::new(),
    };
    assert_eq!(
        tokio::time::timeout(WAIT, running.join()).await.unwrap(),
        Err(NativeShutdownFailure::ListenerFault(
            PairingWorkerFault::Panic
        ))
    );
}

fn answered(stream: std::net::TcpStream, pin: [u8; 44]) -> bool {
    use nessa_auth_pairing::{
        adapters::pairing::{GatewayTrust, NativeIdentity, NativeTransport, OsEntropy},
        domain::pairing::AttemptId,
    };
    use nessa_protocol::pairing::{
        wire::{decode_reply, encode_request, NativePairingReply, NativePairingRequest},
        EnrollmentChannel,
    };
    let identity = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let Ok(transport) = NativeTransport::connect(stream, &identity, GatewayTrust::Pinned(pin))
    else {
        return false;
    };
    let mut channel = EnrollmentChannel::new(transport);
    let attempt = AttemptId::new([113; AttemptId::LENGTH]);
    channel
        .send_envelope(&encode_request(&NativePairingRequest::Hello(attempt)).unwrap())
        .unwrap();
    let reply = channel.receive_envelope().map(|bytes| decode_reply(&bytes));
    matches!(reply, Ok(Ok(NativePairingReply::Refused)))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_gateway_with_a_relay_answers_a_reader_that_reaches_only_the_relay() {
    use crate::relay::{
        application::{Relay, RelayLimits},
        infrastructure::{serve_tcp, Ed25519Proofs},
    };
    use crate::timer::{Timer, TokioTimer};
    use nessa_protocol::relay::{read_frame, write_frame, RelayFrame};

    let relay_socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let relay_address = relay_socket.local_addr().unwrap();
    let timer: Arc<dyn Timer> = Arc::new(TokioTimer::new());
    let relay = Relay::new(
        timer.clone(),
        Arc::new(nessa_timer::OsEntropy),
        Arc::new(Ed25519Proofs),
        RelayLimits::default(),
    );
    let (stop_relay, relay_stopped) = oneshot::channel::<()>();
    let relay_task = tokio::spawn(serve_tcp(relay_socket, relay, timer, async {
        relay_stopped.await.ok();
    }));

    let namespace = Namespace::new();
    namespace.bootstrap().await;
    let registry = namespace.registry();
    let config = NativeConfig {
        listen_address: "127.0.0.1:0".parse().unwrap(),
        record_carrier: Some(false),
        desktop_live_record: false,
        relay: Some(RelayAddress::try_from(relay_address.to_string()).unwrap()),
        advertised_address: None,
        tunnel: None,
    };
    let (prepared, _commands, _peers) = prepare(&config, namespace.inputs(registry.clone()))
        .await
        .unwrap();
    let bound = bind(
        prepared,
        RuntimeDependencies::default().clock,
        product(registry),
    )
    .await
    .unwrap();
    let key = bound.gateway.identity().public_key();
    let pin = bound.gateway.identity().public_spki();
    let (failure, failed) = watch::channel(None);
    let mut running = start(bound, failure);

    let answered = tokio::task::spawn_blocking(move || {
        let deadline = std::time::Instant::now() + WAIT;
        let stream = loop {
            let mut stream = std::net::TcpStream::connect(relay_address).unwrap();
            stream.set_read_timeout(Some(WAIT)).unwrap();
            write_frame(&mut stream, &RelayFrame::Connect { key }).unwrap();
            match read_frame(&mut stream).unwrap() {
                RelayFrame::Joined => break stream,
                RelayFrame::Offline if std::time::Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                other => panic!("the relay answered {other:?}"),
            }
        };
        answered(stream, pin)
    });
    assert!(
        tokio::time::timeout(WAIT, answered).await.unwrap().unwrap(),
        "the gateway answered through the relay"
    );

    running.signal_stop();
    let joined = tokio::time::timeout(WAIT, running.join()).await;
    assert!(
        matches!(joined, Ok(Ok(()))),
        "the drain is joined: {joined:?}"
    );
    assert!(failed.borrow().is_none());
    stop_relay.send(()).unwrap();
    relay_task.await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_relay_that_cannot_be_reached_leaves_direct_readers_served() {
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let nowhere = closed.local_addr().unwrap();
    drop(closed);
    let namespace = Namespace::new();
    namespace.bootstrap().await;
    let registry = namespace.registry();
    let config = NativeConfig {
        listen_address: "127.0.0.1:0".parse().unwrap(),
        record_carrier: Some(false),
        desktop_live_record: false,
        relay: Some(RelayAddress::try_from(nowhere.to_string()).unwrap()),
        advertised_address: None,
        tunnel: None,
    };
    let (prepared, _commands, _peers) = prepare(&config, namespace.inputs(registry.clone()))
        .await
        .unwrap();
    let bound = bind(
        prepared,
        RuntimeDependencies::default().clock,
        product(registry),
    )
    .await
    .unwrap();
    let address = bound.local_address();
    let pin = bound.gateway.identity().public_spki();
    let (failure, failed) = watch::channel(None);
    let mut running = start(bound, failure);
    let direct = tokio::task::spawn_blocking(move || {
        let stream = std::net::TcpStream::connect(address).unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        answered(stream, pin)
    });
    assert!(
        tokio::time::timeout(WAIT, direct).await.unwrap().unwrap(),
        "a direct reader is answered while the relay is out of reach"
    );
    assert!(
        failed.borrow().is_none(),
        "the relay never ends the listener"
    );
    running.signal_stop();
    let joined = tokio::time::timeout(WAIT, running.join()).await;
    assert!(
        matches!(joined, Ok(Ok(()))),
        "the drain is joined: {joined:?}"
    );
}

#[path = "owner_phone.rs"]
mod owner_phone;
#[path = "phone_endpoint.rs"]
mod phone_endpoint;

#[derive(Default)]
struct Announcements {
    made: std::sync::Mutex<Vec<LinkingAnnouncement>>,
    withdrawn: std::sync::atomic::AtomicUsize,
}
struct FakeAnnouncer(Arc<Announcements>);
struct FakeAnnounced(Arc<Announcements>);
impl LinkingAnnouncer for FakeAnnouncer {
    fn announce(
        &self,
        announcement: &LinkingAnnouncement,
    ) -> Result<Box<dyn Announced>, nessa_device_pairing::application::AnnouncementUnavailable>
    {
        self.0.made.lock().unwrap().push(announcement.clone());
        Ok(Box::new(FakeAnnounced(self.0.clone())))
    }
}
impl Announced for FakeAnnounced {
    fn withdraw(self: Box<Self>) {
        self.0
            .withdrawn
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_network_listener_is_announced_and_withdrawn_on_stop() {
    let namespace = Namespace::new();
    namespace.bootstrap().await;
    let registry = namespace.registry();
    let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let config = NativeConfig {
        listen_address: listener.local_addr().unwrap(),
        record_carrier: Some(false),
        desktop_live_record: false,
        relay: None,
        advertised_address: None,
        tunnel: None,
    };
    let (prepared, _commands, _peers) = prepare(&config, namespace.inputs(registry.clone()))
        .await
        .unwrap();
    let announcements = Arc::new(Announcements::default());
    let bound = bind(
        adopt(prepared, listener),
        RuntimeDependencies::default().clock,
        product(registry.clone()),
    )
    .await
    .unwrap()
    .with_announcer(Arc::new(FakeAnnouncer(announcements.clone())));
    let address = bound.local_address();
    let (failure, _failed) = watch::channel(None);
    let mut running = start(bound, failure);
    assert_eq!(
        *announcements.made.lock().unwrap(),
        [LinkingAnnouncement {
            address,
            gateway: SignInStore::new(Arc::clone(&registry))
                .gateway_id()
                .unwrap(),
        }]
    );
    running.signal_stop();
    assert_eq!(
        announcements
            .withdrawn
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    tokio::time::timeout(WAIT, running.join())
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_loopback_listener_is_not_announced() {
    let namespace = Namespace::new();
    namespace.bootstrap().await;
    let registry = namespace.registry();
    let (prepared, _commands, _peers) = prepared_loopback(namespace.inputs(registry.clone())).await;
    let announcements = Arc::new(Announcements::default());
    let bound = bind(
        prepared,
        RuntimeDependencies::default().clock,
        product(registry),
    )
    .await
    .unwrap()
    .with_announcer(Arc::new(FakeAnnouncer(announcements.clone())));
    let (failure, _failed) = watch::channel(None);
    let running = start(bound, failure);
    assert!(announcements.made.lock().unwrap().is_empty());
    tokio::time::timeout(WAIT, running.join())
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ephemeral_network_listener_is_not_announced() {
    let namespace = Namespace::new();
    namespace.bootstrap().await;
    let registry = namespace.registry();
    let config = NativeConfig {
        listen_address: "0.0.0.0:0".parse().unwrap(),
        record_carrier: Some(false),
        desktop_live_record: false,
        relay: None,
        advertised_address: None,
        tunnel: None,
    };
    let (prepared, _commands, _peers) = prepare(&config, namespace.inputs(registry.clone()))
        .await
        .unwrap();
    let announcements = Arc::new(Announcements::default());
    let bound = bind(
        prepared,
        RuntimeDependencies::default().clock,
        product(registry),
    )
    .await
    .unwrap()
    .with_announcer(Arc::new(FakeAnnouncer(announcements.clone())));
    assert_ne!(bound.local_address().port(), 0);
    let (failure, _failed) = watch::channel(None);
    let running = start(bound, failure);
    assert!(announcements.made.lock().unwrap().is_empty());
    tokio::time::timeout(WAIT, running.join())
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn registry_gateway_id_satisfies_contract() {
    let namespace = Namespace::new();
    let unbootstrapped = RegistryGatewayId(Arc::new(SignInStore::new(namespace.registry())));
    assert_eq!(
        unbootstrapped.gateway_id(),
        Err(PairingStoreError::Unavailable)
    );
    drop(unbootstrapped);

    namespace.bootstrap().await;
    let source = RegistryGatewayId(Arc::new(SignInStore::new(namespace.registry())));
    let expected = AudienceId::new("gateway").unwrap();
    nessa_device_pairing::infrastructure::assert_gateway_id_source_contract(&source, &expected);
}

#[cfg(unix)]
mod reserve {
    use super::*;
    use crate::composition::{
        linking_reserve::{Held, LinkingReserve},
        native_linking::{when_turned_on, ConfigLinking},
        runtime_config::{config_path, RuntimeConfig, MAX_CONFIG_BYTES},
    };
    use crate::core::self_restart::SelfRestart;
    use crate::devices::{application::Devices, infrastructure::SystemMachine};
    use nessa_conversation_local::mcp_servers::{
        infrastructure::{ConfigCheck, ConfigJson},
        OsConfigFiles,
    };
    use nessa_device_pairing::application::{
        LinkingApply, LinkingAudit, LinkingAuditPhase, LinkingAuditRecord, LinkingAuditUnavailable,
        LinkingCaller, LinkingError, LinkingFollowed, LinkingFollowsSignIn, LinkingInitiator,
        LinkingSwitch, NativeLinking,
    };
    use serde_json::{json, Value};
    use std::{
        io::Write,
        sync::{
            atomic::{AtomicBool, Ordering},
            Mutex,
        },
    };

    #[derive(Default)]
    struct Kept {
        records: Mutex<Vec<LinkingAuditRecord>>,
        refuses_outcomes: AtomicBool,
    }

    impl Kept {
        fn applied(&self) -> Vec<LinkingApply> {
            let records = self.records.lock().unwrap();
            let applied = records.iter().filter_map(|record| match record.phase {
                LinkingAuditPhase::Applied { applies, .. } => Some(applies),
                _ => None,
            });
            applied.collect()
        }
    }

    impl LinkingAudit for Kept {
        fn record(&self, record: &LinkingAuditRecord) -> Result<(), LinkingAuditUnavailable> {
            if self.refuses_outcomes.load(Ordering::SeqCst)
                && record.phase != LinkingAuditPhase::Requested
            {
                return Err(LinkingAuditUnavailable);
            }
            self.records.lock().unwrap().push(record.clone());
            Ok(())
        }
    }

    struct Off {
        namespace: Namespace,
        linking: ConfigLinking,
        reserve: Arc<LinkingReserve>,
        served: LinkingSwitch,
        restart: Arc<SelfRestart>,
        audit: Arc<Kept>,
        failed: watch::Receiver<Option<ErrorKind>>,
        held: Mutex<Option<Held>>,
    }

    impl Off {
        async fn with(document: Option<Value>) -> Self {
            let namespace = Namespace::new();
            namespace.bootstrap().await;
            let path = config_path(&namespace.root());
            if let Some(document) = document {
                save(&path, &document);
            }
            let config = Arc::new(ConfigJson::new(
                Arc::new(OsConfigFiles::new(path)),
                ConfigCheck {
                    limit: MAX_CONFIG_BYTES,
                    parses: Box::new(|bytes| RuntimeConfig::parse(bytes).is_ok()),
                },
                Arc::new(nessa_sdk::clock::RuntimeClock::new()),
            ));
            let served = LinkingSwitch::new(false);
            let new_listen = free_address();
            let native = when_turned_on(&config, new_listen).unwrap();
            let registry = namespace.registry();
            let (prepared, _, _) = prepare(&native, namespace.inputs(registry.clone()))
                .await
                .unwrap();
            let reserve = Arc::new(LinkingReserve::new(native, served.clone()));
            let (failure, failed) = watch::channel(None);
            let held = Held {
                prepared,
                clock: RuntimeDependencies::default().clock,
                product: product(registry),
                devices: Arc::new(Devices::new(Arc::new(SystemMachine::new(namespace.root())))),
                failure,
            };
            let restart = Arc::new(SelfRestart::default());
            let audit = Arc::new(Kept::default());
            let linking =
                ConfigLinking::new(config, audit.clone(), served.clone(), restart.clone())
                    .with_reserve(Some(reserve.clone()))
                    .on_address(new_listen);
            Self {
                namespace,
                linking,
                reserve,
                served,
                restart,
                audit,
                failed,
                held: Mutex::new(Some(held)),
            }
        }

        async fn composed(&self) {
            let held = self.held.lock().unwrap().take().unwrap();
            self.reserve.hold(held).await;
        }

        fn saved(&self) -> Option<Value> {
            let bytes = std::fs::read(config_path(&self.namespace.root())).ok()?;
            let document: Value = serde_json::from_slice(&bytes).unwrap();
            document.get("native").cloned()
        }

        async fn turn_on(&self) -> Result<LinkingApply, LinkingError> {
            let change = self.linking.set(owner(), true).await?;
            Ok(change.applies)
        }

        async fn signed_in(&self) -> Result<LinkingFollowed, LinkingError> {
            self.linking.signed_in(Arc::new(|| true)).await
        }

        async fn end(&self) {
            if let Some(mut running) = self.reserve.close().await {
                running.signal_stop();
                tokio::time::timeout(WAIT, running.join())
                    .await
                    .unwrap()
                    .unwrap();
            }
        }
    }

    fn owner() -> LinkingCaller {
        LinkingCaller {
            organization_id: "org".into(),
            principal_id: "owner".into(),
            credential_id: "panel".into(),
        }
    }

    fn off_at(address: SocketAddr) -> Value {
        json!({ "native": {
            "enabled": false,
            "listenAddress": address.to_string(),
            "relay": "127.0.0.1:9",
        }})
    }

    fn save(path: &Path, document: &Value) {
        let mut file =
            nessa_local_storage::PrivateTempFile::new_in(path.parent().unwrap()).unwrap();
        file.as_file_mut()
            .write_all(document.to_string().as_bytes())
            .unwrap();
        file.persist(path).unwrap();
    }

    fn free_address() -> SocketAddr {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_076_linking_turned_on_starts_in_the_running_gateway() {
        let address = free_address();
        let off = Off::with(Some(off_at(address))).await;
        off.composed().await;
        assert_eq!(off.turn_on().await, Ok(LinkingApply::Started));
        assert_eq!(off.audit.applied(), [LinkingApply::Started]);
        assert!(off.served.is_on());
        std::net::TcpStream::connect(address).unwrap();
        assert!(!off.restart.restarts());
        assert_eq!(off.turn_on().await, Ok(LinkingApply::Unchanged));
        off.end().await;
        assert!(!off.restart.restarts(), "nothing asked for a restart later");
        assert_eq!(*off.failed.borrow(), None);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_076_linking_starts_on_any_free_port_too() {
        let off = Off::with(Some(off_at("127.0.0.1:0".parse().unwrap()))).await;
        off.composed().await;
        assert_eq!(off.turn_on().await, Ok(LinkingApply::Started));
        assert!(off.served.is_on());
        off.end().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_076_a_start_waits_until_the_gateway_is_composed() {
        let off = Off::with(Some(off_at(free_address()))).await;
        let early = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            assert!(!off.served.is_on());
            off.composed().await;
        };
        let (applies, ()) = tokio::join!(off.turn_on(), early);
        assert_eq!(applies, Ok(LinkingApply::Started));
        off.end().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_076_an_address_changed_in_the_file_meanwhile_restarts() {
        let off = Off::with(Some(off_at(free_address()))).await;
        off.composed().await;
        let path = config_path(&off.namespace.root());
        save(&path, &off_at(free_address()));
        assert_eq!(off.turn_on().await, Ok(LinkingApply::Restarting));
        assert!(!off.served.is_on());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_076_a_gateway_that_is_closing_restarts_instead_of_starting() {
        let address = free_address();
        let off = Off::with(Some(off_at(address))).await;
        off.composed().await;
        assert!(off.reserve.close().await.is_none());
        assert_eq!(off.turn_on().await, Ok(LinkingApply::Restarting));
        assert!(!off.served.is_on());
        assert!(std::net::TcpStream::connect(address).is_err());
        assert_eq!(off.audit.applied(), [LinkingApply::Restarting]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_077_a_start_whose_outcome_is_not_recorded_still_serves() {
        let off = Off::with(None).await;
        off.composed().await;
        off.audit.refuses_outcomes.store(true, Ordering::SeqCst);
        let followed = off.signed_in().await;
        assert_eq!(followed, Err(LinkingError::AuditUnavailable));
        assert!(off.served.is_on());
        assert_eq!(
            off.saved(),
            None,
            "the next start of the gateway asks again"
        );
        assert_eq!(off.signed_in().await, Ok(LinkingFollowed::Left));
        off.end().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_077_the_sign_in_takes_back_a_start_that_failed() {
        let off = Off::with(None).await;
        let closing = async {
            while off.saved().is_none() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            off.reserve.close().await;
        };
        let (followed, ()) = tokio::join!(off.signed_in(), closing);
        assert_eq!(followed, Err(LinkingError::Unavailable));
        assert_eq!(off.saved(), None);
        assert!(off.audit.applied().is_empty());
        assert!(!off.restart.restarts());
        assert_eq!(off.signed_in().await, Ok(LinkingFollowed::Left));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_077_the_sign_in_leaves_a_choice_the_person_made() {
        let document = off_at(free_address());
        let off = Off::with(Some(document.clone())).await;
        off.composed().await;
        assert_eq!(off.signed_in().await, Ok(LinkingFollowed::Left));
        assert_eq!(off.saved(), document.get("native").cloned());
        assert!(!off.served.is_on());
        assert!(off.audit.records.lock().unwrap().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_077_the_sign_in_turns_on_linking_nobody_chose() {
        let off = Off::with(None).await;
        off.composed().await;
        assert_eq!(off.signed_in().await, Ok(LinkingFollowed::TurnedOn));
        let records = off.audit.records.lock().unwrap().clone();
        assert!(records
            .iter()
            .all(|record| record.initiator == LinkingInitiator::SignIn));
        assert!(!off.restart.restarts());
        let address = off.saved().unwrap()["listenAddress"].clone();
        std::net::TcpStream::connect(address.as_str().unwrap()).unwrap();
        assert!(off.served.is_on());
        off.end().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_077_linking_turned_off_before_the_sign_in_stays_off() {
        let off = Off::with(None).await;
        off.composed().await;
        let change = off.linking.set(owner(), false).await.unwrap();
        assert_eq!(change.applies, LinkingApply::Unchanged);
        assert_eq!(off.signed_in().await, Ok(LinkingFollowed::Left));
        assert!(!off.served.is_on());
        assert_eq!(off.turn_on().await, Ok(LinkingApply::Started));
        off.end().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_077_a_sign_out_meanwhile_leaves_linking_off() {
        let off = Off::with(None).await;
        off.composed().await;
        let audit = off.audit.clone();
        let still = move || audit.records.lock().unwrap().is_empty();
        let followed = off.linking.signed_in(Arc::new(still)).await;
        assert_eq!(followed, Err(LinkingError::Unavailable));
        assert_eq!(off.saved(), None);
        assert!(!off.served.is_on());
        assert!(off.audit.applied().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_ndev_077_a_sign_out_after_the_setting_is_written_takes_it_back() {
        let off = Off::with(None).await;
        let signed_in = Arc::new(AtomicBool::new(true));
        let still = signed_in.clone();
        let signing_out = async {
            while off.saved().is_none() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            signed_in.store(false, Ordering::SeqCst);
            off.composed().await;
        };
        let (followed, ()) = tokio::join!(
            off.linking
                .signed_in(Arc::new(move || still.load(Ordering::SeqCst))),
            signing_out
        );
        assert_eq!(followed, Err(LinkingError::Unavailable));
        assert_eq!(off.saved(), None);
        assert!(!off.served.is_on());
        assert_eq!(off.signed_in().await, Ok(LinkingFollowed::TurnedOn));
        off.end().await;
    }
}
