//! Real registry/Cedar/private roots and actual injected native sockets.
use nessa_auth::{
    adapters::pairing::{FilePairingState, OsEntropy},
    application::{
        dto::{
            CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
            OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
        },
        pairing::{
            AttemptReservation, ConfirmedClaim, DeviceConnectionProof, GatewayKeyStore,
            NoReceiverCleanupProof, OwnerDecision, PairingAdmission, PairingStore,
            PairingStoreError, PrivateKeyMaterial, ReceiverOutcome, RuntimeEnd, StageOwnership,
        },
        ports::{Clock, PortFuture},
        session::{AuthenticateSession, AuthenticatedSession},
    },
    domain::{
        pairing::{AttemptFailure, AttemptId, InvitationId, PairingRecord},
        AudienceId, CredentialId, OrganizationId, Resource, ResourceId,
    },
};
use nessa_auth_adapters::{
    cedar::CedarPolicyEvaluator,
    local::{BootstrapRequest, DeviceStore, RegistryFile, SignInStore},
};
use nessa_contract_desk::shapes::WebhookStatus;
use nessa_conversation_stores::infrastructure::LocalReceiverAuthority;
use nessa_device_pairing::{
    application::PairingReceivers,
    infrastructure::{
        restore_gateway_identity, GatewayIdSource, GatewayPairing, NativeEnrollmentConnections,
        NativeEnrollmentListener, PairingRuntimeDependencies, ProtectedSessions,
        TcpEnrollmentAccept,
    },
};
use nessa_gateway_desk::terminal::{SystemTerminalClock, TerminalHub};
use nessa_gateway_desk::{AboutThisGateway, ChatWork, GatewayArea, RunningChats};
use nessa_gateway_frame::Routes;
use nessa_server::app::dependencies::RuntimeDependencies;
use nessa_server::composition::conversation_receivers::ConversationReceivers;
use std::{
    io::Result as IoResult,
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc::{sync_channel, Receiver, SyncSender},
        Arc, Mutex,
    },
    thread::{self, ThreadId},
    time::Duration,
};
use tempfile::TempDir;
use tokio::{net::TcpListener as TokioTcpListener, sync::oneshot, task::JoinHandle};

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

/// Wall time the owner session is authenticated at.
pub const NOW_MS: u64 = 110_001;
pub struct Time;
impl Clock for Time {
    fn unix_milliseconds(&self) -> u64 {
        NOW_MS
    }
}
/// The gateway runtime's wall clock, which a test may move forward.
pub struct GatewayTime(AtomicU64);
impl GatewayTime {
    pub fn set(&self, unix_milliseconds: u64) {
        self.0.store(unix_milliseconds, Ordering::SeqCst);
    }
}
impl Clock for GatewayTime {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}
/// The owner's credential outlives every invitation a test creates.
const OWNER_EXPIRES_S: u64 = 100_000;
pub const WAIT: Duration = Duration::from_secs(30);

pub fn private_root(parent: &Path, name: &str) -> PathBuf {
    #[cfg(unix)]
    let parent = parent.canonicalize().unwrap();
    #[cfg(not(unix))]
    let parent = parent.to_path_buf();
    let path = parent.join(name);
    nessa_local_storage::create_directory(&path).unwrap();
    path
}
pub fn pending(parent: &Path, name: &str) -> (PathBuf, Arc<FilePairingState>) {
    let root = private_root(parent, name);
    nessa_local_storage::create_directory_beneath(&root, Path::new("state")).unwrap();
    let state = Arc::new(FilePairingState::open(&root, Path::new("state")).unwrap());
    (root, state)
}

/// What the fixture's owner holds unless a constructor says otherwise.
const OWNER_GRANTS: &[&str] = &["machines.manage", "sessions.history", "artifacts.read"];
pub struct Fixture {
    pub directory: TempDir,
    pub registry: Arc<SignInStore>,
    pub devices: Arc<DeviceStore>,
    /// The real receiver authority the gateway pairs and fences receivers in.
    pub receivers: Arc<LocalReceiverAuthority>,
    pub session: AuthenticatedSession,
    /// The owner's bearer credential, for authenticating a product socket.
    pub owner_token: String,
    pub gateway: Arc<GatewayPairing>,
    pub time: Arc<GatewayTime>,
    /// The gateway's own key store, which its runtime holds open.
    pub keys: Arc<FilePairingState>,
}
impl Fixture {
    pub async fn new() -> Self {
        Self::with_read(true).await
    }
    pub async fn with_read(read: bool) -> Self {
        let grants: &[&str] = if read {
            OWNER_GRANTS
        } else {
            &nessa_types::permissions::MANAGE
        };
        Self::build(grants, OWNER_EXPIRES_S, |registry| registry, real_receivers).await
    }
    /// An owner who also writes and reads the server, so they can hand all of
    /// it to their own phone.
    pub async fn phone_owner() -> Self {
        Self::build(
            &nessa_types::permissions::owner(),
            OWNER_EXPIRES_S,
            |registry| registry,
            real_receivers,
        )
        .await
    }
    /// The owner's credential expires at 500 s, before an invitation created now.
    pub async fn short_lived_owner() -> Self {
        Self::build(OWNER_GRANTS, 500, |registry| registry, real_receivers).await
    }
    /// A fixture whose runtime reaches the registry through `enrollments`.
    pub async fn with_store(
        enrollments: impl FnOnce(Arc<DeviceStore>) -> Arc<dyn PairingStore>,
    ) -> Self {
        Self::build(OWNER_GRANTS, OWNER_EXPIRES_S, enrollments, real_receivers).await
    }
    /// A fixture whose runtime reaches the real receiver authority through
    /// `receivers`.
    pub async fn with_receivers(
        receivers: impl FnOnce(Arc<LocalReceiverAuthority>) -> Arc<dyn PairingReceivers>,
    ) -> Self {
        Self::build(
            OWNER_GRANTS,
            OWNER_EXPIRES_S,
            |registry| registry,
            receivers,
        )
        .await
    }
    async fn build(
        grants: &[&str],
        owner_expires_s: u64,
        enrollments: impl FnOnce(Arc<DeviceStore>) -> Arc<dyn PairingStore>,
        receivers: impl FnOnce(Arc<LocalReceiverAuthority>) -> Arc<dyn PairingReceivers>,
    ) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let file = Arc::new(
            RegistryFile::open(
                private_root(directory.path(), "registry"),
                "credentials.json",
                std::sync::Arc::new(
                    nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap(),
                ),
            )
            .unwrap(),
        );
        let registry = Arc::new(SignInStore::new(Arc::clone(&file)));
        let devices = Arc::new(DeviceStore::new(Arc::clone(&file)));
        let issued = registry
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto { id: "org".into() },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Ada".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: "org".into(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "credential".into(),
                issued_at: 100,
                expires_at: Some(owner_expires_s),
                grants: grants
                    .iter()
                    .map(|action| CredentialGrantDto {
                        action: (*action).into(),
                        resource: ResourceDto {
                            organization_id: "org".into(),
                            id: "gateway".into(),
                        },
                    })
                    .collect(),
            })
            .unwrap();
        let session = AuthenticateSession {
            policy: &nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap(),
            verifier: registry.as_ref(),
            access: registry.as_ref(),
            clock: &Time,
        }
        .execute(&issued.evidence, &AudienceId::new("gateway").unwrap())
        .await
        .unwrap();
        let owner_token = String::from_utf8(issued.evidence.expose_bytes().to_vec()).unwrap();
        let (_, keys) = pending(directory.path(), "gateway-private");
        let identity = restore_gateway_identity(
            devices.clone(),
            Arc::new(RegistryGatewayId(registry.clone())),
            keys.clone(),
            Arc::new(Time),
            OsEntropy,
        )
        .await
        .unwrap();
        let resource = Resource::new(
            OrganizationId::new("org").unwrap(),
            ResourceId::new("gateway").unwrap(),
        );
        let time = Arc::new(GatewayTime(AtomicU64::new(NOW_MS)));
        let authority = receiver_authority(directory.path());
        let gateway = Arc::new(
            GatewayPairing::open(PairingRuntimeDependencies {
                enrollments: enrollments(devices.clone()),
                originals: devices.clone(),
                introductions: devices.clone(),
                access: registry.clone(),
                policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
                receivers: receivers(authority.clone()),
                clock: time.clone(),
                gateway: resource,
                key_store: keys.clone(),
                identity,
                tunnel_secrets: Arc::new(
                    nessa_device_pairing::tunnel::application::MemoryDeviceSecrets::new(),
                ),
            })
            .unwrap(),
        );
        Self {
            directory,
            registry,
            devices,
            receivers: authority,
            session,
            owner_token,
            gateway,
            time,
            keys,
        }
    }
    /// Reopen actual current registry/private owners after their physical drains.
    /// No domain record or private seed is synthesized by the fixture.
    pub async fn reopen(self) -> Self {
        let Self {
            directory,
            registry,
            devices,
            receivers,
            session,
            owner_token,
            gateway,
            time,
            keys,
        } = self;
        drop(keys);
        drop(gateway);
        drop(devices);
        drop(registry);
        drop(receivers);
        #[cfg(unix)]
        let parent = directory.path().canonicalize().unwrap();
        #[cfg(not(unix))]
        let parent = directory.path().to_path_buf();
        let file = Arc::new(
            RegistryFile::open(
                parent.join("registry"),
                "credentials.json",
                std::sync::Arc::new(
                    nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap(),
                ),
            )
            .unwrap(),
        );
        let registry = Arc::new(SignInStore::new(Arc::clone(&file)));
        let devices = Arc::new(DeviceStore::new(Arc::clone(&file)));
        let keys = Arc::new(
            FilePairingState::open(&parent.join("gateway-private"), Path::new("state")).unwrap(),
        );
        let identity = restore_gateway_identity(
            devices.clone(),
            Arc::new(RegistryGatewayId(registry.clone())),
            keys.clone(),
            Arc::new(Time),
            OsEntropy,
        )
        .await
        .unwrap();
        let resource = Resource::new(
            OrganizationId::new("org").unwrap(),
            ResourceId::new("gateway").unwrap(),
        );

        let authority = receiver_authority(directory.path());
        let gateway = Arc::new(
            GatewayPairing::open(PairingRuntimeDependencies {
                enrollments: devices.clone(),
                originals: devices.clone(),
                introductions: devices.clone(),
                access: registry.clone(),
                policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
                receivers: Arc::new(ConversationReceivers::new(authority.clone())),
                clock: time.clone(),
                gateway: resource,
                key_store: keys.clone(),
                identity,
                tunnel_secrets: Arc::new(
                    nessa_device_pairing::tunnel::application::MemoryDeviceSecrets::new(),
                ),
            })
            .unwrap(),
        );
        Self {
            directory,
            registry,
            devices,
            receivers: authority,
            session,
            owner_token,
            gateway,
            time,
            keys,
        }
    }
    pub async fn listener(
        &self,
    ) -> (
        SocketAddr,
        oneshot::Sender<()>,
        JoinHandle<IoResult<()>>,
        Arc<NativeEnrollmentConnections>,
    ) {
        self.listener_serving(None).await
    }
    /// A listener whose `openProduct` connections are served by `sessions`.
    pub async fn listener_serving(
        &self,
        sessions: Option<Arc<dyn ProtectedSessions>>,
    ) -> (
        SocketAddr,
        oneshot::Sender<()>,
        JoinHandle<IoResult<()>>,
        Arc<NativeEnrollmentConnections>,
    ) {
        let socket = TcpEnrollmentAccept::new(TokioTcpListener::bind("127.0.0.1:0").await.unwrap());
        let mut connections = NativeEnrollmentConnections::new(
            self.gateway.clone(),
            RuntimeDependencies::default().clock,
        );
        if let Some(sessions) = sessions {
            connections = connections.with_protected_sessions(sessions);
        }
        let connections = Arc::new(connections);
        let address = socket.local_address().unwrap();
        let listener = NativeEnrollmentListener::new(socket, connections.clone());
        let (stop, stopped) = oneshot::channel();
        let task = tokio::spawn(listener.run(
            OsEntropy::default,
            async {
                stopped.await.unwrap();
            },
            |_| panic!("listener failed"),
        ));
        (address, stop, task, connections)
    }
}

/// The fixture's receiver journal, opened as composition opens it:
/// `receiver-access/receiver-access.sqlite3`, not under `conversations/`.
pub fn receiver_authority(parent: &Path) -> Arc<LocalReceiverAuthority> {
    let root = private_root(parent, "receiver-access");
    Arc::new(
        LocalReceiverAuthority::open(
            &root.join("receiver-access.sqlite3"),
            "policy",
            Arc::new(Time),
        )
        .unwrap(),
    )
}
fn real_receivers(authority: Arc<LocalReceiverAuthority>) -> Arc<dyn PairingReceivers> {
    Arc::new(ConversationReceivers::new(authority))
}

pub fn sockets() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    for socket in [&server, &client] {
        socket.set_read_timeout(Some(WAIT)).unwrap();
        socket.set_write_timeout(Some(WAIT)).unwrap();
    }
    (server, client)
}

/// Store calls a `FaultyStore` can refuse, each with `Unavailable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Reserve,
    Settle,
    Claim,
    /// Every read after a claim commits.
    ReadsAfterClaim,
    /// Every read.
    Reads,
}
/// The real registry behind the `PairingStore` port, refusing one chosen call.
pub struct FaultyStore {
    inner: Arc<DeviceStore>,
    fault: Mutex<Option<Fault>>,
    claimed: AtomicBool,
    async_thread: Mutex<Option<ThreadId>>,
    calls_on_async_thread: AtomicUsize,
    park: Mutex<Option<(oneshot::Sender<()>, Receiver<()>)>>,
    parked: AtomicBool,
}
impl FaultyStore {
    pub fn new(inner: Arc<DeviceStore>) -> Arc<Self> {
        Arc::new(Self {
            inner,
            fault: Mutex::new(None),
            claimed: AtomicBool::new(false),
            async_thread: Mutex::new(None),
            calls_on_async_thread: AtomicUsize::new(0),
            park: Mutex::new(None),
            parked: AtomicBool::new(false),
        })
    }
    /// The next store read parks its thread: the first receiver fires when it
    /// has parked, and it stays parked until the sender fires.
    pub fn park_next_read(&self) -> (oneshot::Receiver<()>, SyncSender<()>) {
        let (entered, has_entered) = oneshot::channel();
        let (release, released) = sync_channel(1);
        *self.park.lock().unwrap() = Some((entered, released));
        (has_entered, release)
    }
    /// Whether a read is parked now.
    pub fn parked(&self) -> bool {
        self.parked.load(Ordering::SeqCst)
    }
    /// Count every later store call made on `thread`. On a current-thread
    /// runtime every async task runs on the thread that drives it, and blocking
    /// workers run elsewhere, so a call on that thread is async-thread work.
    pub fn count_calls_on(&self, thread: ThreadId) {
        *self.async_thread.lock().unwrap() = Some(thread);
    }
    /// Store calls made on the counted thread so far.
    pub fn calls_on_async_thread(&self) -> usize {
        self.calls_on_async_thread.load(Ordering::SeqCst)
    }
    fn call(&self) {
        if *self.async_thread.lock().unwrap() == Some(thread::current().id()) {
            self.calls_on_async_thread.fetch_add(1, Ordering::SeqCst);
        }
    }
    pub fn refuse(&self, fault: Option<Fault>) {
        *self.fault.lock().unwrap() = fault;
    }
    fn refuses(&self, fault: Fault) -> Result<(), PairingStoreError> {
        self.call();
        if *self.fault.lock().unwrap() == Some(fault) {
            Err(PairingStoreError::Unavailable)
        } else {
            Ok(())
        }
    }
    fn read(&self) -> Result<(), PairingStoreError> {
        let park = self.park.lock().unwrap().take();
        if let Some((entered, released)) = park {
            self.parked.store(true, Ordering::SeqCst);
            entered.send(()).ok();
            released.recv().ok();
            self.parked.store(false, Ordering::SeqCst);
        }
        self.refuses(Fault::Reads)?;
        if self.claimed.load(Ordering::SeqCst) {
            self.refuses(Fault::ReadsAfterClaim)
        } else {
            Ok(())
        }
    }
}
impl PairingStore for FaultyStore {
    fn validate_same_person_owner(
        &self,
        intent: &nessa_auth::domain::pairing::ConsentIntent,
    ) -> Result<(), PairingStoreError> {
        self.read()?;
        self.inner.validate_same_person_owner(intent)
    }

    fn publish_first_gateway_key(
        &self,
        keys: &dyn GatewayKeyStore,
        key: &PrivateKeyMaterial,
        clock: &dyn Clock,
    ) -> Result<(), PairingStoreError> {
        self.call();
        self.inner.publish_first_gateway_key(keys, key, clock)
    }
    fn acquire_stage(
        self: Arc<Self>,
        id: InvitationId,
    ) -> Result<StageOwnership, PairingStoreError> {
        self.call();
        self.inner.clone().acquire_stage(id)
    }
    fn finish_no_receiver(
        &self,
        proof: &NoReceiverCleanupProof,
        clock: &dyn Clock,
    ) -> Result<PairingRecord, PairingStoreError> {
        self.call();
        self.inner.finish_no_receiver(proof, clock)
    }
    fn pending_pairings(&self) -> Result<Box<[PairingRecord]>, PairingStoreError> {
        let snapshot = self.inner.pending_pairings()?;
        self.read()?;
        Ok(snapshot)
    }
    fn expire_pairing_if_due(
        &self,
        id: InvitationId,
        clock: &dyn Clock,
    ) -> Result<PairingRecord, PairingStoreError> {
        self.read()?;
        self.inner.expire_pairing_if_due(id, clock)
    }
    fn end_pairing(
        &self,
        id: InvitationId,
        cause: RuntimeEnd,
        clock: &dyn Clock,
    ) -> Result<PairingRecord, PairingStoreError> {
        self.call();
        self.inner.end_pairing(id, cause, clock)
    }
    fn read_pairing(&self, id: InvitationId) -> Result<PairingRecord, PairingStoreError> {
        self.read()?;
        self.inner.read_pairing(id)
    }
    fn create_pairing<'a>(
        &'a self,
        record: &'a PairingRecord,
        admission: &'a PairingAdmission,
        clock: &'a dyn Clock,
    ) -> PortFuture<'a, PairingRecord, PairingStoreError> {
        self.call();
        self.inner.create_pairing(record, admission, clock)
    }
    fn decide_pairing<'a>(
        &'a self,
        id: InvitationId,
        decision: OwnerDecision,
        admission: &'a PairingAdmission,
        clock: &'a dyn Clock,
    ) -> PortFuture<'a, PairingRecord, PairingStoreError> {
        self.call();
        self.inner.decide_pairing(id, decision, admission, clock)
    }
    fn reserve_attempt(
        &self,
        id: InvitationId,
        attempt: AttemptId,
        device: &DeviceConnectionProof,
        input: [u8; 32],
        clock: &dyn Clock,
    ) -> Result<AttemptReservation, PairingStoreError> {
        self.refuses(Fault::Reserve)?;
        self.inner
            .reserve_attempt(id, attempt, device, input, clock)
    }
    fn confirm_claim(
        &self,
        proof: &ConfirmedClaim,
        clock: &dyn Clock,
    ) -> Result<PairingRecord, PairingStoreError> {
        self.refuses(Fault::Claim)?;
        let record = self.inner.confirm_claim(proof, clock)?;
        self.claimed.store(true, Ordering::SeqCst);
        Ok(record)
    }
    fn fail_attempt(
        &self,
        id: InvitationId,
        attempt: AttemptId,
        device: &DeviceConnectionProof,
        cause: AttemptFailure,
        clock: &dyn Clock,
    ) -> Result<PairingRecord, PairingStoreError> {
        self.refuses(Fault::Settle)?;
        self.inner.fail_attempt(id, attempt, device, cause, clock)
    }
    fn stage_pairing(
        &self,
        id: InvitationId,
        credential: CredentialId,
        request: AttemptId,
        admission: &PairingAdmission,
        clock: &dyn Clock,
    ) -> Result<PairingRecord, PairingStoreError> {
        self.call();
        self.inner
            .stage_pairing(id, credential, request, admission, clock)
    }
    fn remember_receiver(
        &self,
        id: InvitationId,
        outcome: &ReceiverOutcome,
        clock: &dyn Clock,
    ) -> Result<PairingRecord, PairingStoreError> {
        self.call();
        self.inner.remember_receiver(id, outcome, clock)
    }
    fn publish_pairing(
        &self,
        id: InvitationId,
        admission: &PairingAdmission,
        clock: &dyn Clock,
    ) -> Result<PairingRecord, PairingStoreError> {
        self.call();
        self.inner.publish_pairing(id, admission, clock)
    }
    fn finish_cleanup(
        &self,
        id: InvitationId,
        outcome: &ReceiverOutcome,
        clock: &dyn Clock,
    ) -> Result<PairingRecord, PairingStoreError> {
        self.call();
        self.inner.finish_cleanup(id, outcome, clock)
    }
}

struct JustThis;

impl AboutThisGateway for JustThis {
    fn up_for_ms(&self) -> u64 {
        1
    }

    fn webhooks(&self) -> Option<WebhookStatus> {
        None
    }

    fn tunnel(&self) -> Option<String> {
        None
    }

    fn relay(&self) -> Option<String> {
        None
    }
}

#[async_trait::async_trait]
impl RunningChats for JustThis {
    async fn work(&self) -> ChatWork {
        ChatWork::default()
    }

    async fn close_if_idle(&self, _: Duration) -> bool {
        true
    }

    fn reopen(&self) {}
}

pub fn this_gateway() -> Routes {
    let terminals = TerminalHub::new(None, Arc::new(SystemTerminalClock));
    GatewayArea::new(Arc::new(JustThis), Arc::new(JustThis), terminals).routes()
}
