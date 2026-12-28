use super::peer_discovery::{LanTask, RegistryDiscovery};
use super::runtime_config::{routable_advertised_host, NativeConfig, RelayAddress};
use crate::composition::conversation_receivers::ConversationReceivers;
use crate::core::{NativeFailure, NativeShutdownFailure, RunError};
use crate::product::{DeviceCredentials, NativeSessions, ProductRouteState};
use crate::relay::gateway::{
    application::{Backoff, Relayed, ThroughRelay},
    infrastructure::{IdentityKey, OrgRelayDial, RelayedAccept, TcpRelayDial},
};
use crate::timer::TokioTimer;
use nessa_auth::application::org_relay::OrgRelayCredential;
use nessa_auth::domain::org_statement::StatementKind;
use nessa_auth::{
    application::ports::AccessError, application::ports::Clock,
    application::ports::CredentialEvidence, application::ports::CredentialVerifier,
    application::ports::PolicyEvaluator, application::ports::PortFuture,
    application::ports::VerifiedCredential, domain::AudienceId, domain::Resource,
};
use nessa_auth_adapters::local::{DeviceStore, SignInStore};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_pairing::{
    adapters::org_statement::SignerError, adapters::org_statement::StatementSigner,
};
use nessa_auth_pairing::{
    adapters::pairing::FilePairingState, adapters::pairing::OsEntropy,
    application::pairing::DeviceConnectionProof, application::pairing::PairingStoreError,
    application::pairing::PairingWorkerFault, domain::pairing::OwnerPhoneRequest,
};
use nessa_client_core::retained::TranscriptAdvanced;
use nessa_conversation_stores::infrastructure::LocalReceiverAuthority;
use nessa_device_pairing::application::{Announced, LinkingAnnouncement, LinkingAnnouncer};
use nessa_device_pairing::infrastructure::{
    restore_gateway_identity, GatewayIdSource, GatewayPairing, InvitationEntropy,
    NativeEnrollmentConnections, NativeEnrollmentListener, PairingOwnerCommands,
    PairingRuntimeDependencies, RelayPermit, TcpEnrollmentAccept, RELAY_CAPACITY, TUNNEL_CAPACITY,
};
use nessa_device_pairing::tunnel::application::SecretError;
#[cfg(unix)]
use nessa_device_pairing::tunnel::infrastructure::ingress::TunnelIngress;
use nessa_device_pairing::tunnel::infrastructure::ingress::{Tunneled, TunneledAccept};
use nessa_device_pairing::tunnel::infrastructure::secrets::ActiveDeviceCredentials;
use nessa_gateway_cloud::nessa_cloud::directory::domain::Reached;
use nessa_peer_gateways::infrastructure::{
    DurablePeerAudit, EnrollmentEntropy, PeerCommands, PeerPoller, PeerRecords, PollInputs,
    PollPolicy, TcpPeerConnector, AUDIT_DEADLINE, PREEMPT,
};
use nessa_protocol::clock::Clock as MonotonicClock;
use nessa_session_view::fence_capture::FenceCapture;
use std::{
    io::{ErrorKind, Result as IoResult},
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot, watch},
    task::JoinHandle,
};

const PRIVATE_DIRECTORY: &str = "native-pairing";
const PEER_DIRECTORY: &str = "peer-gateways";
const PEER_AUDIT_DIRECTORY: &str = "peer-gateways-audit";

pub(super) struct NativeInputs {
    pub namespace: PathBuf,
    pub devices: Arc<DeviceStore>,
    pub registry: Arc<SignInStore>,
    pub policy: Arc<dyn PolicyEvaluator>,
    pub receivers: Arc<LocalReceiverAuthority>,
    pub clock: Arc<dyn Clock>,
    pub deadline_clock: Arc<dyn MonotonicClock>,
    pub gateway: Resource,
    pub audience: AudienceId,
    pub org_relay: Option<Arc<dyn OrgRelayCredential>>,
}

pub(super) struct PreparedNative {
    gateway: Arc<GatewayPairing>,
    audience: String,
    address: SocketAddr,
    devices: Arc<DeviceStore>,
    peers: Arc<PeerCommands>,
    audit: Arc<DurablePeerAudit>,
    clock: Arc<dyn Clock>,
    relay: Option<RelayAddress>,
    advertised_address: Option<IpAddr>,
    bound_socket: Option<TcpListener>,
    record_carrier: Option<bool>,
    #[cfg(test)]
    record_page_pair: bool,
    #[cfg(unix)]
    tunnel: Option<super::tunnel::PreparedTunnel>,
    org_relay: Option<Arc<dyn OrgRelayCredential>>,
    guest_key: Arc<nessa_auth_pairing::adapters::pairing::NativeIdentity>,
}

impl PreparedNative {
    pub(super) fn guest_key(&self) -> Arc<nessa_auth_pairing::adapters::pairing::NativeIdentity> {
        self.guest_key.clone()
    }

    pub(super) fn statement_signer(&self) -> Arc<dyn StatementSigner> {
        Arc::new(GatewaySigner(self.gateway.clone()))
    }

    pub(super) fn relay(&self) -> Option<RelayAddress> {
        self.relay.clone()
    }

    pub(super) fn reached(&self) -> Option<Reached> {
        let relay = String::from(self.relay()?);
        Some(Reached {
            relay: format!("tcp://{relay}"),
            native_key: self.gateway.identity().public_key(),
        })
    }

    pub(super) fn introductions(&self) -> Arc<GatewayPairing> {
        self.gateway.clone()
    }

    pub(super) fn tunnel_secrets(
        &self,
    ) -> Arc<dyn nessa_device_pairing::tunnel::application::DeviceTunnelSecrets> {
        self.gateway.tunnel_secrets()
    }

    #[cfg(unix)]
    pub(super) fn with_tunnel(mut self, tunnel: super::tunnel::PreparedTunnel) -> Self {
        self.tunnel = Some(tunnel);
        self
    }

    pub(super) fn gateway_prover(&self) -> Arc<dyn nessa_gateway_people::GatewayProver> {
        Arc::new(GatewayProof(self.gateway.clone()))
    }

    pub(super) fn gateway_key(&self) -> nessa_auth_pairing::domain::pairing::DeviceKey {
        self.gateway.identity().device_key()
    }

    pub(super) fn bind_fence_capture(&self, capture: Arc<dyn FenceCapture>) {
        self.gateway.bind_fence_capture(capture);
    }

    #[cfg(test)]
    pub(super) fn with_record_page_pair(mut self) -> Self {
        self.record_page_pair = true;
        self
    }

    #[cfg(test)]
    pub(super) fn keep_bound_socket(mut self, socket: TcpListener) -> Self {
        self.bound_socket = Some(socket);
        self
    }
}

const STATEMENT_SIGNER_DIRECTORY: &str = "statement-signer";

pub(super) async fn restore_statement_signer(
    namespace: &Path,
    devices: Arc<DeviceStore>,
    registry: Arc<SignInStore>,
    clock: Arc<dyn nessa_auth::application::ports::Clock>,
) -> Result<Arc<dyn StatementSigner>, RunError> {
    #[cfg(unix)]
    let root = namespace
        .canonicalize()
        .map_err(|error| RunError::Native(NativeFailure::Directory(error)))?;
    #[cfg(not(unix))]
    let root = namespace.to_path_buf();
    let dir = if root.join(PRIVATE_DIRECTORY).join("gateway-key").exists()
        || (root.join(PRIVATE_DIRECTORY).exists()
            && !root
                .join(STATEMENT_SIGNER_DIRECTORY)
                .join("gateway-key")
                .exists())
    {
        PRIVATE_DIRECTORY
    } else {
        STATEMENT_SIGNER_DIRECTORY
    };
    nessa_local_storage::create_directory_beneath(&root, Path::new(dir))
        .map_err(|error| RunError::Native(NativeFailure::Directory(error)))?;
    let keys = Arc::new(
        FilePairingState::open(&root, Path::new(dir))
            .map_err(|error| RunError::Native(NativeFailure::PrivateState(error)))?,
    );
    let identity = restore_gateway_identity(
        devices,
        Arc::new(RegistryGatewayId(registry)),
        keys,
        clock,
        OsEntropy,
    )
    .await
    .map_err(|error| RunError::Native(NativeFailure::Identity(error)))?;
    Ok(Arc::new(identity))
}

struct RegistryGatewayId(Arc<SignInStore>);

impl GatewayIdSource for RegistryGatewayId {
    fn gateway_id(&self) -> Result<AudienceId, PairingStoreError> {
        let raw = self
            .0
            .gateway_id()
            .map_err(|_| PairingStoreError::Unavailable)?;
        AudienceId::new(raw).map_err(|_| PairingStoreError::Unavailable)
    }
}

struct RegistryIds {
    devices: Arc<DeviceStore>,
    audience: AudienceId,
}

impl ActiveDeviceCredentials for RegistryIds {
    fn ids(&self) -> Result<Vec<String>, SecretError> {
        self.devices
            .active_device_credential_ids(&self.audience)
            .map(|ids| ids.into_iter().map(|id| id.as_str().to_owned()).collect())
            .map_err(|_| SecretError::Storage)
    }
}

pub(super) async fn prepare(
    config: &NativeConfig,
    inputs: NativeInputs,
) -> Result<(PreparedNative, PairingOwnerCommands, Arc<PeerCommands>), RunError> {
    #[cfg(unix)]
    let root = inputs
        .namespace
        .canonicalize()
        .map_err(|error| RunError::Native(NativeFailure::Directory(error)))?;
    #[cfg(not(unix))]
    let root = inputs.namespace.clone();
    let statement_dir = root.join(STATEMENT_SIGNER_DIRECTORY);
    let private_dir = root.join(PRIVATE_DIRECTORY);
    if !private_dir.exists() && statement_dir.exists() {
        std::fs::rename(&statement_dir, &private_dir)
            .map_err(|error| RunError::Native(NativeFailure::Directory(error)))?;
        nessa_local_storage::sync_directory(&root)
            .map_err(|error| RunError::Native(NativeFailure::Directory(error)))?;
    } else if private_dir.exists()
        && !private_dir.join("gateway-key").exists()
        && statement_dir.join("gateway-key").exists()
    {
        for file in [
            "gateway-key",
            "gateway-key-intent.json",
            "gateway-key-outcome.json",
        ] {
            let src = statement_dir.join(file);
            if src.exists() {
                std::fs::rename(&src, private_dir.join(file))
                    .map_err(|error| RunError::Native(NativeFailure::Directory(error)))?;
            }
        }
        nessa_local_storage::sync_directory(&private_dir)
            .map_err(|error| RunError::Native(NativeFailure::Directory(error)))?;
    }
    for directory in [
        PRIVATE_DIRECTORY,
        PEER_DIRECTORY,
        PEER_AUDIT_DIRECTORY,
        crate::guest_bridge::infrastructure::GUEST_KEY_DIRECTORY,
    ] {
        nessa_local_storage::create_directory_beneath(&root, Path::new(directory))
            .map_err(|error| RunError::Native(NativeFailure::Directory(error)))?;
    }
    let keys = Arc::new(
        FilePairingState::open(&root, Path::new(PRIVATE_DIRECTORY))
            .map_err(|error| RunError::Native(NativeFailure::PrivateState(error)))?,
    );
    let identity = restore_gateway_identity(
        inputs.devices.clone(),
        Arc::new(RegistryGatewayId(inputs.registry.clone())),
        keys.clone(),
        inputs.clock.clone(),
        OsEntropy,
    )
    .await
    .map_err(|error| RunError::Native(NativeFailure::Identity(error)))?;
    let guest_key = crate::guest_bridge::infrastructure::restore_guest_key(
        &root,
        &inputs.audience,
        inputs.clock.as_ref(),
    )
    .map_err(|error| RunError::Native(error.into()))?;
    let devices = inputs.devices;
    let registry = inputs.registry;
    let audience_id = inputs.audience.clone();
    let audience = inputs.audience.as_str().to_owned();
    let audit = Arc::new(DurablePeerAudit::new(
        root.join(PEER_AUDIT_DIRECTORY),
        inputs.clock.clone(),
        inputs.deadline_clock.clone(),
    ));
    let peers = Arc::new(
        PeerCommands::new(
            Arc::new(
                PeerRecords::open(
                    &root,
                    Path::new(PEER_DIRECTORY),
                    keys.clone(),
                    inputs.audience,
                    inputs.clock.clone(),
                )
                .map_err(|error| RunError::Native(NativeFailure::PrivateState(error)))?,
            ),
            inputs.deadline_clock,
            audit.clone(),
            Arc::new(TcpPeerConnector),
            Arc::new(|| Box::new(OsEntropy) as Box<dyn EnrollmentEntropy>),
        )
        .with_live_records(config.desktop_live_record),
    );
    let wall = inputs.clock.clone();
    let gateway = Arc::new(
        GatewayPairing::open(PairingRuntimeDependencies {
            enrollments: devices.clone(),
            originals: devices.clone(),
            introductions: devices.clone(),
            access: registry.clone(),
            policy: inputs.policy,
            receivers: Arc::new(ConversationReceivers::new(inputs.receivers)),
            clock: inputs.clock,
            gateway: inputs.gateway,
            key_store: keys,
            identity,
            tunnel_secrets:
                nessa_device_pairing::tunnel::infrastructure::secrets::FileDeviceSecrets::open(
                    &root,
                    Arc::new(RegistryIds {
                        devices: devices.clone(),
                        audience: audience_id,
                    }),
                    wall.clone(),
                ),
        })
        .map_err(|error| RunError::Native(NativeFailure::Open(error)))?,
    );
    gateway
        .reconcile_cleanup()
        .await
        .map_err(|error| RunError::Native(NativeFailure::Open(error)))?;
    let commands = PairingOwnerCommands::new(
        gateway.clone(),
        Arc::new(|| Box::new(OsEntropy) as Box<dyn InvitationEntropy>),
    );
    Ok((
        PreparedNative {
            gateway,
            audience,
            address: config.listen_address,
            devices,
            peers: peers.clone(),
            audit,
            clock: wall,
            relay: config.relay.clone(),
            advertised_address: config.advertised_address,
            bound_socket: None,
            record_carrier: config.record_carrier,
            #[cfg(test)]
            record_page_pair: false,
            #[cfg(unix)]
            tunnel: None,
            org_relay: inputs.org_relay,
            guest_key,
        },
        commands,
        peers,
    ))
}

struct GatewayProof(Arc<GatewayPairing>);

impl nessa_gateway_people::GatewayProver for GatewayProof {
    fn prove(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        person: &nessa_auth::domain::PrincipalId,
        proved_at_ms: u64,
    ) -> Option<[u8; 64]> {
        self.0
            .identity()
            .sign_gateway_proof(organization, person, proved_at_ms)
            .ok()
    }
}

struct GatewaySigner(Arc<GatewayPairing>);

impl StatementSigner for GatewaySigner {
    fn public_key(&self) -> DeviceKey {
        StatementSigner::public_key(self.0.identity())
    }

    fn sign(&self, kind: StatementKind, body: &[u8]) -> Result<[u8; 64], SignerError> {
        StatementSigner::sign(self.0.identity(), kind, body)
    }
}

type NativeAccept = TunneledAccept<RelayedAccept<TcpEnrollmentAccept>>;

pub(super) struct BoundNative {
    gateway: Arc<GatewayPairing>,
    audience: String,
    listener: NativeEnrollmentListener<NativeAccept>,
    transcript_advanced: Option<TranscriptAdvanced>,
    address: SocketAddr,
    configured: SocketAddr,
    announcer: Option<Arc<dyn LinkingAnnouncer>>,
    relays: Vec<ThroughRelay<TcpStream, RelayPermit>>,
    peers: Arc<PeerCommands>,
    audit: Arc<DurablePeerAudit>,
    clock: Arc<dyn Clock>,
    devices: Arc<DeviceStore>,
    dial_address: Option<SocketAddr>,
    #[cfg(unix)]
    tunnel: Option<(TunnelIngress, super::tunnel::PreparedTunnel)>,
    tasks: nessa_deployment::infrastructure::TermTasks,
    cleanup_tasks: nessa_deployment::infrastructure::TermTasks,
}

impl BoundNative {
    pub(super) fn local_address(&self) -> SocketAddr {
        self.address
    }
    pub(super) fn with_announcer(mut self, announcer: Arc<dyn LinkingAnnouncer>) -> Self {
        self.announcer = Some(announcer);
        self
    }
    fn announcement(&self) -> Option<LinkingAnnouncement> {
        (self.configured.port() != 0 && !self.configured.ip().is_loopback()).then(|| {
            LinkingAnnouncement {
                address: SocketAddr::new(self.configured.ip(), self.address.port()),
                gateway: self.audience.clone(),
            }
        })
    }
    pub(super) fn start_poller(&self) -> PeerPoller {
        PeerPoller::start(
            self.peers.clone(),
            PollInputs {
                policy: PollPolicy::default(),
                transcript_advanced: self.transcript_advanced.clone(),
                wall: self.clock.clone(),
                entropy: Arc::new(|| Box::new(OsEntropy) as Box<dyn EnrollmentEntropy>),
            },
        )
    }
}

pub(super) async fn bind(
    prepared: PreparedNative,
    clock: Arc<dyn MonotonicClock>,
    product: ProductRouteState,
) -> Result<BoundNative, RunError> {
    let PreparedNative {
        gateway,
        audience,
        address,
        devices,
        peers,
        audit,
        clock: wall,
        relay,
        advertised_address,
        bound_socket,
        record_carrier,
        #[cfg(test)]
        record_page_pair,
        #[cfg(unix)]
        tunnel,
        org_relay,
        guest_key: _,
    } = prepared;
    let bind_failed = |source| RunError::Native(NativeFailure::Bind { address, source });
    let listener = match bound_socket {
        Some(socket) => {
            let bound = socket.local_addr().map_err(bind_failed)?;
            if bound != address {
                return Err(bind_failed(std::io::Error::new(
                    ErrorKind::InvalidInput,
                    "prebound listener is not the configured address",
                )));
            }
            socket
        }
        None => TcpListener::bind(address).await.map_err(bind_failed)?,
    };
    let socket = TcpEnrollmentAccept::new(listener);
    let bound = socket.local_address().map_err(bind_failed)?;
    let route = (address.port() != 0 && bound.ip().is_unspecified())
        .then_some(advertised_address)
        .flatten();
    if address.port() != 0 {
        if let Some(endpoint) = advertised_endpoint(bound, route) {
            gateway
                .publish_native_endpoint(endpoint)
                .map_err(|error| RunError::Native(NativeFailure::Open(error)))?;
        }
    }
    let transcript_advanced = product
        .conversation
        .service
        .as_ref()
        .map(|service| service.retained_transcript_publisher());
    let sessions = NativeSessions::new(product, Arc::new(RegistryDevices(devices.clone())))
        .with_record_mount(record_carrier, devices.clone());
    #[cfg(test)]
    let sessions = if record_page_pair {
        sessions.with_record_page_pair_for_test()
    } else {
        sessions
    };
    let sessions = Arc::new(sessions);
    let connections = NativeEnrollmentConnections::new(gateway.clone(), clock.clone())
        .with_protected_sessions(sessions.clone())
        .with_discovery(Arc::new(RegistryDiscovery {
            store: devices.clone(),
            clock: wall.clone(),
        }));
    let connections = if sessions.record_mounted() {
        connections.with_record_carrier(sessions)
    } else {
        connections
    };
    let connections = Arc::new(connections);
    let (joined, relayed) = mpsc::channel::<Relayed<TcpStream, RelayPermit>>(RELAY_CAPACITY);
    let (published_tx, published) = watch::channel(None);
    let tasks = nessa_deployment::infrastructure::TermTasks::new();
    #[cfg(unix)]
    if let Some(prepared) = tunnel.as_ref() {
        let mut status = prepared.view().status;
        let publish = published_tx.clone();
        tasks.spawn_future(async move {
            loop {
                let next = match status.borrow().clone() {
                    nessa_device_pairing::tunnel::application::TunnelStatus::Ready(address) => {
                        match nessa_protocol::relay::PublishedOrigin::new(address.as_str()) {
                            Some(origin) => Some(origin),
                            None => {
                                tracing::warn!(
                                    origin = address.as_str(),
                                    "the tunnel address is too long to publish on the relay"
                                );
                                None
                            }
                        }
                    }
                    _ => None,
                };
                publish.send_replace(next);
                if status.changed().await.is_err() {
                    break;
                }
            }
        });
    }
    let org_relay = org_relay.map(|org_relay| {
        let serve = org_relay.watch();
        ThroughRelay {
            dial: Arc::new(OrgRelayDial(serve.clone())),
            key: Arc::new(IdentityKey(gateway.clone())),
            admission: connections.clone(),
            timer: Arc::new(TokioTimer::new()),
            joined: joined.clone(),
            address: watch::channel(None).1,
            secrets: gateway.tunnel_secrets(),
            org: Some(serve),
        }
    });
    let relays = relay
        .map(|relay| ThroughRelay {
            dial: Arc::new(TcpRelayDial(relay.as_str().to_owned())),
            key: Arc::new(IdentityKey(gateway.clone())),
            admission: connections.clone(),
            timer: Arc::new(TokioTimer::new()),
            joined,
            address: published,
            secrets: gateway.tunnel_secrets(),
            org: None,
        })
        .into_iter()
        .chain(org_relay)
        .collect();
    let _published = published_tx;
    #[cfg_attr(not(unix), allow(unused_variables))]
    let (joined, tunneled) = mpsc::channel::<Tunneled>(TUNNEL_CAPACITY);
    let cleanup_tasks = nessa_deployment::infrastructure::TermTasks::new();
    #[cfg(unix)]
    let tunnel = match tunnel.filter(|tunnel| tunnel.setting().is_some()) {
        Some(tunnel) => match TcpListener::bind(tunnel.ingress()).await {
            Ok(listener) => Some((
                TunnelIngress::new(
                    listener,
                    connections.clone(),
                    gateway.tunnel_secrets(),
                    joined,
                ),
                tunnel,
            )),
            Err(error) => {
                tracing::warn!(
                    address = %tunnel.ingress(),
                    %error,
                    "the tunnel's ingress cannot be bound; the tunnel is not started"
                );
                tunnel.ingress_failed_on(&cleanup_tasks);
                None
            }
        },
        None => None,
    };
    let accept = TunneledAccept::new(RelayedAccept::new(socket, relayed), tunneled);
    let dial_address = (address.port() != 0)
        .then(|| advertised_endpoint(bound, route))
        .flatten()
        .filter(|endpoint| !endpoint.ip().is_loopback());
    Ok(BoundNative {
        gateway,
        audience,
        listener: NativeEnrollmentListener::new(accept, connections),
        transcript_advanced,
        address: bound,
        configured: address,
        announcer: None,
        relays,
        peers,
        audit,
        clock: wall,
        devices,
        dial_address,
        #[cfg(unix)]
        tunnel,
        tasks,
        cleanup_tasks,
    })
}

pub(super) struct RegistryDevices(pub(super) Arc<DeviceStore>);
impl DeviceCredentials for RegistryDevices {
    fn verify<'a>(
        &'a self,
        proof: &'a DeviceConnectionProof,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        Box::pin(async move {
            self.0
                .device_verifier(proof)
                .verify(evidence, audience)
                .await
        })
    }
    fn holds_credential(
        &self,
        proof: &DeviceConnectionProof,
        audience: &AudienceId,
    ) -> Result<bool, AccessError> {
        self.0.device_verifier(proof).holds_credential(audience)
    }
}

pub(super) struct RunningNative {
    gateway: Arc<GatewayPairing>,
    stop: Option<oneshot::Sender<()>>,
    task: JoinHandle<IoResult<()>>,
    relays: Vec<(watch::Sender<bool>, JoinHandle<()>)>,
    poller: PeerPoller,
    peers: Arc<PeerCommands>,
    audit: Arc<DurablePeerAudit>,
    lan: Option<LanTask>,
    announced: Option<Box<dyn Announced>>,
    tunnel: Option<RunningTunnel>,
    tasks: nessa_deployment::infrastructure::TermTasks,
    cleanup_tasks: nessa_deployment::infrastructure::TermTasks,
}

struct RunningTunnel {
    stop: watch::Sender<bool>,
    ingress: JoinHandle<()>,
    supervisor: Option<JoinHandle<()>>,
}

pub(super) fn start(
    bound: BoundNative,
    failure: watch::Sender<Option<ErrorKind>>,
) -> RunningNative {
    let poller = bound.start_poller();
    let lan = Some(LanTask::start(
        bound.peers.clone(),
        bound.devices.clone(),
        bound.clock.clone(),
        bound.dial_address,
    ));
    let announced = bound.announcer.as_ref().and_then(|announcer| {
        let announcement = bound.announcement()?;
        match announcer.announce(&announcement) {
            Ok(announced) => {
                tracing::info!(
                    address = %announcement.address,
                    "native pairing announced on the local network"
                );
                Some(announced)
            }
            Err(error) => {
                tracing::warn!(%error, "native pairing not announced on the local network");
                None
            }
        }
    });
    let BoundNative {
        gateway,
        listener,
        peers,
        audit,
        relays,
        #[cfg(unix)]
        tunnel,
        tasks,
        cleanup_tasks,
        ..
    } = bound;
    #[cfg(unix)]
    let tunnel = tunnel.map(|(ingress, prepared)| {
        let (stop, stopped) = watch::channel(false);
        RunningTunnel {
            ingress: tokio::spawn(ingress.serve(stopped.clone())),
            supervisor: super::tunnel::start(prepared, stopped),
            stop,
        }
    });
    #[cfg(not(unix))]
    let tunnel = None;
    let relays = relays
        .into_iter()
        .map(|relay| {
            let (stop, stopped) = watch::channel(false);
            (stop, tokio::spawn(relay.serve(Backoff::default(), stopped)))
        })
        .collect();
    let (stop, stopped) = oneshot::channel::<()>();
    let task = tokio::spawn(listener.run(
        OsEntropy::default,
        async move {
            let _ = stopped.await;
        },
        move |kind| {
            failure.send_replace(Some(kind));
        },
    ));
    RunningNative {
        gateway,
        stop: Some(stop),
        task,
        relays,
        poller,
        peers,
        audit,
        announced,
        lan,
        tunnel,
        tasks,
        cleanup_tasks,
    }
}

impl RunningNative {
    pub(super) fn signal_stop(&mut self) {
        if let Some(announced) = self.announced.take() {
            announced.withdraw();
        }
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        for (stop, _) in &self.relays {
            stop.send_replace(true);
        }
        if let Some(tunnel) = &self.tunnel {
            tunnel.stop.send_replace(true);
        }
        self.poller.signal_stop();
        if let Some(lan) = &self.lan {
            lan.signal_stop();
        }
        self.tasks.end();
    }

    pub(super) async fn join(mut self) -> Result<(), NativeShutdownFailure> {
        self.signal_stop();
        self.poller.join().await;
        if let Some(lan) = self.lan.take() {
            lan.join().await;
        }
        self.peers.close(PREEMPT).await;
        if !self.audit.drained(AUDIT_DEADLINE).await {
            tracing::error!("peer gateway audit not drained before shutdown");
        }
        for (_, relay) in self.relays.drain(..) {
            if let Err(error) = relay.await {
                tracing::error!(?error, "relay registration task fault");
            }
        }
        if let Some(tunnel) = self.tunnel.take() {
            for task in std::iter::once(tunnel.ingress).chain(tunnel.supervisor) {
                if let Err(error) = task.await {
                    tracing::error!(?error, "tunnel task fault");
                }
            }
        }
        let _ = self
            .cleanup_tasks
            .drain(std::time::Duration::from_secs(10))
            .await;
        let drained = match self.task.await {
            Ok(_) => Ok(()),
            Err(error) => Err(NativeShutdownFailure::ListenerFault(if error.is_panic() {
                PairingWorkerFault::Panic
            } else {
                PairingWorkerFault::Cancelled
            })),
        };
        self.gateway.shutdown().await;
        drained?;
        self.gateway
            .reconcile_cleanup()
            .await
            .map_err(NativeShutdownFailure::Cleanup)
    }
}

fn advertised_endpoint(bound: SocketAddr, advertised: Option<IpAddr>) -> Option<SocketAddr> {
    let endpoint = if bound.ip().is_unspecified() {
        let ip = advertised
            .filter(|ip| routable_advertised_host(*ip) && ip.is_ipv4() == bound.is_ipv4())?;
        SocketAddr::new(ip, bound.port())
    } else {
        bound
    };
    OwnerPhoneRequest::validate_endpoint(endpoint).ok()?;
    Some(endpoint)
}

#[cfg(test)]
#[path = "../../tests/composition/native_pairing.rs"]
mod tests;
