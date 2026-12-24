//! Protected product sessions on the native listener: slice 3 rows PR1–PR13 in
//! `docs/design/auth/device-pairing.md` ("Protected reads over the native
//! channel"). Real registry, Cedar, receiver authority, conversation store,
//! TLS and private storage; the device side is a raw probe that frames product
//! messages itself, so each refusal is observed on the wire.
use super::support::{pending, private_root, Fixture, WAIT};
use nessa_auth::domain::pairing::{peer_principal, ConsentClass, DeviceKey};
use nessa_auth::{
    adapters::{
        cedar::CedarPolicyEvaluator,
        pairing::{
            FilePairingState, GatewayTrust, ManualCode, NativeIdentity, NativeTransport, OsEntropy,
        },
    },
    application::{
        credential_admin::RevokeCredentialRequest,
        pairing::{ClientPendingStore, DeviceConnectionProof, PairingStore, PrivateKeyMaterial},
        ports::{
            AccessError, AccessReader, AccessSnapshot, CredentialEvidence, CredentialVerifier,
            PortFuture, VerifiedCredential,
        },
    },
    domain::{AudienceId, Credential, CredentialId, Grant, OrganizationId, Resource, ResourceId},
};
use nessa_client_core::pairing::NativeEnrollmentClient;
use nessa_conversation_stores::infrastructure::{
    CedarConversationAccessPolicy, LocalConversationStore, NessaCatalogueReadSource,
};
use nessa_device_pairing::infrastructure::{
    NativeEnrollmentConnections, NativeEnrollmentListener, ProtectedSessions, TcpEnrollmentAccept,
};
use nessa_protocol::pairing::{
    encode_frame,
    wire::{
        decode_reply, encode_request, NativePairingReply, NativePairingRequest,
        NativePairingStatus, RecordCarrierMode, RecordCarrierOpen,
    },
    EnrollmentChannel, FrameReader, MAX_PROTECTED_REQUEST_BYTES, MAX_PROTECTED_RESPONSE_BYTES,
};
use nessa_server::conversation::domain::Creation;
use nessa_server::{
    agents::application::{AgentProbe, AgentProbeEvidence},
    app::dependencies::RuntimeDependencies,
    conversation::{
        application::{
            ConversationCaller, ConversationError, ConversationRepository, RecordReadError,
            RecordReadFuture, RecordReadLease, RecordReadOperation, RecordReadResponse,
            RecordReadSource, ShareConversation, ShareGrants,
        },
        domain::{Capabilities, Conversation},
    },
    product::{DeviceCredentials, NativeSessions, ProductDependencies, ProductRouteState},
};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::read_scope::ReceiverReadScope;
use nessa_sync::replication::domain::{Id, Scope};
use nessa_types::agents::AgentId;
use serde_json::{json, Value};
use std::{
    io::{ErrorKind, Read, Write},
    net::{SocketAddr, TcpStream},
    sync::Arc,
    time::Duration,
};
use tokio::{net::TcpListener as TokioTcpListener, sync::oneshot};
use uuid::Uuid;

/// The checked-in conversation access policy, as composition builds it.
fn access_policy() -> Arc<CedarConversationAccessPolicy> {
    Arc::new(CedarConversationAccessPolicy::new().unwrap())
}

struct NoAgents;
impl AgentProbe for NoAgents {
    fn evidence(&self, _: AgentId) -> Option<AgentProbeEvidence> {
        None
    }
}
/// The registry's device verifier, as composition supplies it.
struct Devices(Arc<nessa_auth::adapters::local::LocalCredentialStore>);
impl DeviceCredentials for Devices {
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

/// The product state a native session is served with: the fixture's registry
/// and receivers, and a real conversation store for catalogue reads.
fn sessions(fixture: &Fixture) -> Arc<dyn ProtectedSessions> {
    sessions_with(fixture, Arc::new(Devices(fixture.registry.clone())))
}
/// The registry's device verifier whose key lookup cannot read the registry:
/// the failure a registry that is unavailable reports.
struct Unreadable(Arc<nessa_auth::adapters::local::LocalCredentialStore>);
impl DeviceCredentials for Unreadable {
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
        _: &DeviceConnectionProof,
        _: &AudienceId,
    ) -> Result<bool, AccessError> {
        Err(AccessError::Unavailable)
    }
}
fn sessions_with(
    fixture: &Fixture,
    devices: Arc<dyn DeviceCredentials>,
) -> Arc<dyn ProtectedSessions> {
    sessions_on(fixture, devices, conversation_store(fixture), false)
}
/// The fixture's conversation store, which a native session reads.
fn conversation_store(fixture: &Fixture) -> Arc<LocalConversationStore> {
    let root = private_root(fixture.directory.path(), "conversation-metadata");
    Arc::new(
        LocalConversationStore::open(&root.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(access_policy()),
    )
}
/// A record source whose every read answers `history_pruned`: a read that
/// reaches it was admitted, and one refused by admission never does.
struct PrunedRecords;
impl RecordReadSource for PrunedRecords {
    fn read<'a>(
        &'a self,
        _: ReceiverReadScope,
        _: RecordReadOperation,
        _: RecordReadLease,
    ) -> RecordReadFuture<'a, RecordReadResponse> {
        Box::pin(async { Err(RecordReadError::HistoryPruned) })
    }
}
/// Native sessions served from `metadata`, a store the test also writes.
fn sessions_on(
    fixture: &Fixture,
    devices: Arc<dyn DeviceCredentials>,
    metadata: Arc<LocalConversationStore>,
    record_mounted: bool,
) -> Arc<NativeSessions> {
    let state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            owner_phone_purpose: fixture.registry.clone(),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: Some(fixture.receivers.clone()),
            verifier: fixture.registry.clone(),
            access: fixture.registry.clone(),
            clock: Arc::new(super::support::Time),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: RuntimeDependencies::default().clock,
            agent_probe: Arc::new(NoAgents),
        },
    )
    .with_passive_read(
        fixture.receivers.clone(),
        metadata.clone(),
        metadata.clone(),
        access_policy(),
    )
    .with_catalogue_source(Arc::new(NessaCatalogueReadSource::new(
        metadata,
        access_policy(),
        Id::new("gateway").unwrap(),
    )))
    .with_record_source(Arc::new(PrunedRecords))
    .with_areas(super::support::this_gateway());
    let sessions = super::sessions_area::sessions(&state, None);
    let state = state.with_areas(sessions);
    Arc::new(
        NativeSessions::new(state, devices)
            .with_record_mount(Some(record_mounted), fixture.registry.clone()),
    )
}

/// One device paired to Active through the listener: its private state, which
/// holds the saved credential, and its receiver and epoch.
struct Paired {
    store: Arc<FilePairingState>,
    credential: String,
    receiver: String,
    epoch: u64,
    /// The key the gateway pinned when it approved the claim.
    key: DeviceKey,
}
async fn pair(fixture: &Fixture, address: SocketAddr, name: &str) -> Paired {
    pair_as(fixture, address, name, ConsentClass::DeviceRead).await
}
/// One party of `class` paired to Active through the same listener and
/// enrollment: a device, or a peer gateway.
async fn pair_as(
    fixture: &Fixture,
    address: SocketAddr,
    name: &str,
    class: ConsentClass,
) -> Paired {
    let created = fixture
        .gateway
        .create(fixture.session.clone(), class, false, OsEntropy)
        .await
        .unwrap();
    let (_, store) = pending(fixture.directory.path(), name);
    // A phone enrolls as the owner's device; the owner chose full access.
    let client = NativeEnrollmentClient::enrolling(
        if class == ConsentClass::OwnerPhoneReadWrite {
            ConsentClass::DeviceRead
        } else {
            class
        },
        store.clone(),
        RuntimeDependencies::default().clock,
    );
    let code = ManualCode::parse(created.code().expose_bytes()).unwrap();
    tokio::time::timeout(
        WAIT,
        client.enroll(TcpStream::connect(address).unwrap(), code, OsEntropy),
    )
    .await
    .unwrap()
    .unwrap();
    let id = created.record().id();
    let (_, key) = fixture
        .registry
        .read_pairing(id)
        .unwrap()
        .claim_binding()
        .unwrap();
    fixture
        .gateway
        .approve(&fixture.session, id, key, OsEntropy)
        .await
        .unwrap();
    let status = tokio::time::timeout(
        WAIT,
        client.status(TcpStream::connect(address).unwrap(), None),
    )
    .await
    .unwrap()
    .unwrap();
    let NativePairingStatus::Active {
        receiver,
        access_epoch,
        ..
    } = status
    else {
        panic!("the device reads Active: {status:?}");
    };
    client.shutdown().await;
    Paired {
        credential: store
            .load_credential()
            .unwrap()
            .unwrap()
            .credential()
            .as_str()
            .to_owned(),
        store,
        receiver: receiver.as_str().to_owned(),
        epoch: access_epoch,
        key,
    }
}

/// A device-side protected connection that frames product messages itself.
struct Probe {
    transport: NativeTransport<TcpStream>,
    frames: FrameReader,
    next: u64,
    nonce: String,
}
impl Probe {
    /// TLS with `key`'s identity and the gateway pinned, then `openProduct`
    /// and the challenge. Blocking: run on a blocking thread.
    fn open(address: SocketAddr, store: &FilePairingState) -> Self {
        let (key, pin) = device_key(store);
        Self::open_with(address, NativeIdentity::restore(key).unwrap(), pin)
    }
    fn open_with(address: SocketAddr, identity: NativeIdentity, pin: [u8; 44]) -> Self {
        let socket = TcpStream::connect(address).unwrap();
        socket.set_read_timeout(Some(WAIT)).unwrap();
        let transport =
            NativeTransport::connect(socket, &identity, GatewayTrust::Pinned(pin)).unwrap();
        let mut selector = EnrollmentChannel::new(transport);
        selector
            .send_envelope(&encode_request(&NativePairingRequest::OpenProduct).unwrap())
            .unwrap();
        let mut probe = Self {
            transport: selector.into_transport(),
            frames: FrameReader::new(MAX_PROTECTED_RESPONSE_BYTES),
            next: 0,
            nonce: String::new(),
        };
        let challenge = probe.value().expect("challenge");
        assert_eq!(challenge["event"], "session.challenge", "{challenge}");
        probe.nonce = challenge["payload"]["nonce"].as_str().unwrap().to_owned();
        probe
    }
    /// The next product message, or `None` once the gateway closed.
    fn value(&mut self) -> Option<Value> {
        loop {
            let buffer = self.frames.unfilled().ok()?;
            let count = self
                .transport
                .read(buffer)
                .ok()
                .filter(|count| *count > 0)?;
            if let Some(body) = self.frames.filled(count).ok()? {
                return Some(serde_json::from_slice(&body).unwrap());
            }
        }
    }
    fn send_raw(&mut self, bytes: &[u8]) {
        self.transport.write_all(bytes).unwrap();
        self.transport.flush().unwrap();
    }
    fn call(&mut self, method: &str, params: Value) -> Option<Value> {
        self.next += 1;
        let id = self.next.to_string();
        let text = json!({"type":"req","id":id,"method":method,"params":params}).to_string();
        self.send_raw(&encode_frame(MAX_PROTECTED_REQUEST_BYTES, text.as_bytes()).unwrap());
        loop {
            let value = self.value()?;
            if value["id"] == id {
                return Some(value);
            }
        }
    }
    fn authenticate(&mut self, credential: &str, nonce: &str) -> Option<Value> {
        self.call(
            "session.authenticate",
            json!({"minVersion":1,"maxVersion":1,"nonce":nonce,"credential":credential,
                "client":{"id":"probe"},"surface":{"kind":"cli","instance":"probe"}}),
        )
    }
    fn catalogue_head(&mut self, receiver: &str, epoch: u64) -> Option<Value> {
        self.call(
            "conversation.catalogueHead",
            json!({"receiverId":receiver,"accessEpoch":epoch.to_string()}),
        )
    }
}
/// The saved device key and gateway pin, read again from the private state.
fn device_key(store: &FilePairingState) -> (PrivateKeyMaterial, [u8; 44]) {
    let (key, pin, _) = store
        .load_credential()
        .unwrap()
        .unwrap()
        .into_enrollment()
        .into_parts();
    (key, pin)
}
fn code(response: &Value) -> &str {
    response["error"]["code"].as_str().unwrap_or("")
}
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::time::timeout(WAIT, tokio::task::spawn_blocking(work))
        .await
        .unwrap()
        .unwrap()
}

/// Rows PR1, PR3: `openProduct` makes the connection a product session; the
/// device's credential id, on the key it was issued for, authenticates; a read
/// is admitted with the issued receiver and epoch; the session holds only the
/// read grant.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn protected_session_reads_with_the_issued_credential() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions(&fixture))).await;
    let device = pair(&fixture, address, "device").await;
    let credential = device.credential.clone();
    let (receiver, epoch) = (device.receiver.clone(), device.epoch);
    let saved = device.store.clone();
    let (ready, head, write) = blocking(move || {
        let mut probe = Probe::open(address, &saved);
        let nonce = probe.nonce.clone();
        let ready = probe.authenticate(&credential, &nonce).unwrap();
        let head = probe.catalogue_head(&receiver, epoch).unwrap();
        let write = probe
            .call(
                "conversation.create",
                json!({"conversationId": Uuid::new_v4().to_string(), "requestId": "read-only-create"}),
            )
            .unwrap();
        (ready, head, write)
    })
    .await;
    assert_eq!(ready["ok"], true, "{ready}");
    assert_eq!(ready["payload"]["principalId"], "owner");
    assert_eq!(head["ok"], true, "{head}");
    assert_eq!(
        head["payload"]["scope"]["receiver"],
        device.receiver.as_str()
    );
    assert_eq!(
        head["payload"]["scope"]["accessEpoch"],
        format!("epoch-{}", device.epoch)
    );
    assert_eq!(
        code(&write),
        "forbidden",
        "the device credential reads only"
    );
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// An owner's phone paired by code, with full access, acts as the owner
/// phone: it reads an owned conversation it was never shared and calls
/// owner methods such as `server.health`. A device paired the ordinary way on
/// the same gateway is refused both.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_phone_paired_by_code_reads_every_owned_conversation() {
    let fixture = Fixture::phone_owner().await;
    let metadata = conversation_store(&fixture);
    let sessions = sessions_on(
        &fixture,
        Arc::new(Devices(fixture.registry.clone())),
        metadata.clone(),
        false,
    );
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions)).await;
    let phone = pair_as(
        &fixture,
        address,
        "phone",
        ConsentClass::OwnerPhoneReadWrite,
    )
    .await;
    let device = pair(&fixture, address, "device").await;
    let conversation = Conversation::new(
        ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                fixture.session.context().organization_id().clone(),
                fixture.session.context().principal_id().clone(),
            ),
            fixture.session.context().principal_id().clone(),
            "panel".into(),
            "create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    let id = conversation.id().to_string();
    metadata.create(conversation).await.unwrap();
    let reads = |paired: &Paired| {
        let credential = paired.credential.clone();
        let (receiver, epoch) = (paired.receiver.clone(), paired.epoch.to_string());
        let saved = paired.store.clone();
        let id = id.clone();
        blocking(move || {
            let mut probe = Probe::open(address, &saved);
            let nonce = probe.nonce.clone();
            let ready = probe.authenticate(&credential, &nonce).unwrap();
            assert_eq!(ready["ok"], true, "{ready}");
            assert_eq!(ready["payload"]["principalId"], "owner");
            let records = probe
                .call(
                    "conversation.recordsHead",
                    json!({"receiverId": receiver, "accessEpoch": epoch, "conversationId": id}),
                )
                .unwrap();
            let health = probe.call("server.health", json!({})).unwrap();
            (records, health)
        })
    };
    let (records, health) = reads(&phone).await;
    // Admitted: the read reaches the record source, which answers pruned.
    assert_eq!(code(&records), "history_pruned", "{records}");
    assert_eq!(health["ok"], true, "{health}");
    let (records, health) = reads(&device).await;
    assert_eq!(code(&records), "wrong_owner", "{records}");
    assert_eq!(code(&health), "forbidden", "{health}");
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Row PR4: another device's credential id on this key, the owner's bearer
/// secret, and an unknown id are all refused before ready.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn protected_session_refuses_another_devices_credential() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions(&fixture))).await;
    let first = pair(&fixture, address, "first").await;
    let second = pair(&fixture, address, "second").await;
    let other = first.credential.clone();
    let bearer = fixture.owner_token.clone();
    let refusals = blocking(move || {
        [other, bearer, "credential-unknown".to_owned()]
            .into_iter()
            .map(|evidence| {
                let mut probe = Probe::open(address, &second.store);
                let nonce = probe.nonce.clone();
                let refused = probe.authenticate(&evidence, &nonce);
                let terminated = probe.value();
                let closed = probe.value();
                (refused, terminated, closed)
            })
            .collect::<Vec<_>>()
    })
    .await;
    for (refused, terminated, closed) in refusals {
        let refused = refused.unwrap();
        assert_eq!(refused["ok"], false, "{refused}");
        assert_eq!(code(&refused), "unauthorized");
        let terminated = terminated.expect("the refusal names why the session ends");
        assert_eq!(terminated["event"], "session.terminated", "{terminated}");
        assert_eq!(terminated["payload"]["code"], "authentication_failed");
        assert_eq!(terminated["payload"]["retryable"], false);
        assert!(
            closed.is_none(),
            "the connection closes after the termination"
        );
    }
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Rows PR5, PR6, A9: revoking the credential refuses the open session's next
/// read, and a new connection with its key is refused at `openProduct`; the
/// device's pinned status reads Terminal.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn protected_session_refuses_after_revocation() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions(&fixture))).await;
    let device = pair(&fixture, address, "device").await;
    let credential = device.credential.clone();
    let (receiver, epoch) = (device.receiver.clone(), device.epoch);
    let registry = fixture.registry.clone();
    let revoked_credential = credential.clone();
    let saved = device.store.clone();
    let (before, after, again) = blocking(move || {
        let mut probe = Probe::open(address, &saved);
        let nonce = probe.nonce.clone();
        assert_eq!(probe.authenticate(&credential, &nonce).unwrap()["ok"], true);
        let before = probe.catalogue_head(&receiver, epoch).unwrap();
        registry
            .revoke_sync(RevokeCredentialRequest {
                request_id: "revoke-device".into(),
                issuer_principal_id: "owner".into(),
                credential_id: revoked_credential,
                revoked_at: 111,
            })
            .unwrap();
        let after = probe.catalogue_head(&receiver, epoch);
        // A new connection with the revoked key gets no product session at
        // all: `openProduct` is refused before a permit (row PR15).
        let (key, pin) = device_key(&saved);
        let again = open_product(address, NativeIdentity::restore(key).unwrap(), pin);
        (before, after, again)
    })
    .await;
    assert_eq!(before["ok"], true, "{before}");
    // Either the read's own admission refuses, or the session's periodic
    // current-state check closed it first; no page is served either way.
    if let Some(after) = after {
        assert_eq!(after["ok"], false, "{after}");
        assert_eq!(code(&after), "unauthorized");
    }
    assert!(
        matches!(again, Some(NativePairingReply::Refused)),
        "{again:?}"
    );
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Rows H1, H3 (`docs/design/auth/peer-gateways.md`): a peer gateway pairs with
/// the same enrollment, on the same listener, and its credential names a
/// principal of kind `gateway` for the key it pinned, not the owner. Until it
/// is granted a conversation, it reads nothing of the owner's: its catalogue
/// head is zero, so it has nothing to page, and the socket's owner methods
/// are forbidden to it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peer_gateway_pairs_as_its_own_principal_and_reads_nothing_ungranted() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions(&fixture))).await;
    let peer = pair_as(&fixture, address, "peer", ConsentClass::PeerRead).await;
    let credential = peer.credential.clone();
    let (receiver, epoch) = (peer.receiver.clone(), peer.epoch);
    let saved = peer.store.clone();
    let principal = peer_principal(&peer.key).unwrap();
    let (ready, head, list) = blocking(move || {
        let mut probe = Probe::open(address, &saved);
        let nonce = probe.nonce.clone();
        let ready = probe.authenticate(&credential, &nonce).unwrap();
        let head = probe.catalogue_head(&receiver, epoch).unwrap();
        let list = probe.call("conversation.list", json!({})).unwrap();
        (ready, head, list)
    })
    .await;
    assert_eq!(ready["ok"], true, "{ready}");
    assert_eq!(ready["payload"]["principalId"], principal.as_str());
    assert_ne!(ready["payload"]["principalId"], "owner");
    assert_eq!(head["ok"], true, "{head}");
    assert_eq!(head["payload"]["head"], "0", "{head}");
    assert_eq!(code(&list), "forbidden");
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Answers every read with `self.1`'s snapshot, whatever was asked.
struct MisreadAccess<A>(Arc<A>, CredentialId);
impl<A: AccessReader> AccessReader for MisreadAccess<A> {
    fn read<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        self.0.read(&self.1)
    }
}

/// Answers about the credential asked for, but names the actor of another
/// (`.1`) on it, leaving the asked credential's own membership in place.
struct ContradictoryAccess<A>(Arc<A>, CredentialId);
impl<A: AccessReader> AccessReader for ContradictoryAccess<A> {
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async move {
            let mut asked = self.0.read(credential).await?;
            let other = self.0.read(&self.1).await?;
            let named = &asked.credential;
            asked.credential = Credential::new(
                named.id().clone(),
                other.credential.principal_id().clone(),
                named.organization_id().clone(),
                named.audience_id().clone(),
                named.issued_at(),
                named.expires_at(),
                named.grants().to_vec(),
            )
            .unwrap();
            Ok(asked)
        })
    }
}

/// An access reader whose answer about the asked credential is coherent but
/// puts every grant it holds on another resource of the same organization.
struct ElsewhereAccess<A>(Arc<A>);
impl<A: AccessReader> AccessReader for ElsewhereAccess<A> {
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async move {
            let mut asked = self.0.read(credential).await?;
            let named = &asked.credential;
            let elsewhere = named
                .grants()
                .iter()
                .map(|grant| {
                    Grant::new(
                        grant.action().clone(),
                        Resource::new(
                            grant.resource().organization_id().clone(),
                            ResourceId::new("another-gateway").unwrap(),
                        ),
                    )
                })
                .collect();
            asked.credential = Credential::new(
                named.id().clone(),
                named.principal_id().clone(),
                named.organization_id().clone(),
                named.audience_id().clone(),
                named.issued_at(),
                named.expires_at(),
                elsewhere,
            )
            .unwrap();
            Ok(asked)
        })
    }
}

/// This gateway, as the share route names it.
fn gateway() -> Resource {
    Resource::new(
        OrganizationId::new("org").unwrap(),
        ResourceId::new("gateway").unwrap(),
    )
}

/// Row I1 (`docs/design/auth/peer-gateways.md`, "Environment peers"): a
/// gateway paired as an environment enrolls over the native listener as the
/// peer principal holding `environment.serve` alone. A share to it is refused
/// `ShareTargetNotPaired` and grants nothing, since it can never read.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_environment_is_paired_but_never_shared_with() {
    let fixture = Fixture::new().await;
    let metadata = conversation_store(&fixture);
    let sessions = sessions_on(
        &fixture,
        Arc::new(Devices(fixture.registry.clone())),
        metadata.clone(),
        false,
    );
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions)).await;
    let environment = pair_as(
        &fixture,
        address,
        "environment",
        ConsentClass::PeerEnvironment,
    )
    .await;
    let credential = CredentialId::new(environment.credential.clone()).unwrap();
    let snapshot = fixture.registry.read(&credential).await.unwrap();
    assert!(snapshot
        .credential
        .principal_id()
        .as_str()
        .starts_with("gateway:"));
    assert_eq!(
        snapshot
            .credential
            .grants()
            .iter()
            .map(|grant| grant.action().as_str())
            .collect::<Vec<_>>(),
        ["environment.serve"]
    );
    let conversation = Conversation::new(
        ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                fixture.session.context().organization_id().clone(),
                fixture.session.context().principal_id().clone(),
            ),
            fixture.session.context().principal_id().clone(),
            "panel".into(),
            "create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    let id = conversation.id().clone();
    metadata.create(conversation).await.unwrap();
    let policy = access_policy();
    let shares = ShareConversation {
        conversations: metadata.as_ref(),
        receivers: fixture.receivers.as_ref(),
        grants: metadata.as_ref(),
        access: fixture.registry.as_ref(),
        gateway: &gateway(),
        policy: policy.as_ref(),
        inventory: None,
    };
    let caller = ConversationCaller {
        organization_id: fixture.session.context().organization_id().clone(),
        principal_id: fixture.session.context().principal_id().clone(),
        surface_id: "panel".into(),
        action_id: "share-environment".into(),
        person: None,
    };
    assert!(matches!(
        shares
            .share(
                caller,
                id.clone(),
                credential,
                Capabilities::read(),
                None,
                None,
                110
            )
            .await,
        Err(ConversationError::ShareTargetNotPaired)
    ));
    assert!(!metadata
        .is_granted(&id, &environment.receiver)
        .await
        .unwrap());
    assert!(metadata.grants(&id).await.unwrap().grants.is_empty());
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
}

/// Row K3 (`docs/design/auth/peer-gateways.md`): a hosted worker holds no
/// read grant outside its leases. Paired as an environment, its key and
/// credential open a session on the gateway it serves, holding
/// `environment.serve` alone, and the catalogue head and a conversation's
/// records head are each refused `forbidden`. A device the owner shared that
/// conversation with is let past the same checks with the same calls.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn k3_a_worker_reads_nothing_on_the_gateway_it_serves() {
    let fixture = Fixture::new().await;
    let metadata = conversation_store(&fixture);
    let sessions = sessions_on(
        &fixture,
        Arc::new(Devices(fixture.registry.clone())),
        metadata.clone(),
        false,
    );
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions)).await;
    let worker = pair_as(&fixture, address, "worker", ConsentClass::PeerEnvironment).await;
    let device = pair(&fixture, address, "device").await;
    let conversation = Conversation::new(
        ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                fixture.session.context().organization_id().clone(),
                fixture.session.context().principal_id().clone(),
            ),
            fixture.session.context().principal_id().clone(),
            "panel".into(),
            "create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    let id = conversation.id().clone();
    metadata.create(conversation).await.unwrap();
    let policy = access_policy();
    let shares = ShareConversation {
        conversations: metadata.as_ref(),
        receivers: fixture.receivers.as_ref(),
        grants: metadata.as_ref(),
        access: fixture.registry.as_ref(),
        gateway: &gateway(),
        policy: policy.as_ref(),
        inventory: None,
    };
    let caller = ConversationCaller {
        organization_id: fixture.session.context().organization_id().clone(),
        principal_id: fixture.session.context().principal_id().clone(),
        surface_id: "panel".into(),
        action_id: "share-device".into(),
        person: None,
    };
    assert!(
        shares
            .share(
                caller,
                id.clone(),
                CredentialId::new(device.credential.clone()).unwrap(),
                Capabilities::read(),
                None,
                None,
                110
            )
            .await
            .unwrap()
            .applied
    );
    // The same calls, made by `paired`: its session's answer, and each
    // call's.
    let calls = |paired: &Paired| {
        let credential = paired.credential.clone();
        let (receiver, epoch) = (paired.receiver.clone(), paired.epoch.to_string());
        let saved = paired.store.clone();
        let conversation = id.to_string();
        blocking(move || {
            let mut probe = Probe::open(address, &saved);
            let nonce = probe.nonce.clone();
            let ready = probe.authenticate(&credential, &nonce).unwrap();
            let by_receiver = json!({"receiverId": receiver, "accessEpoch": epoch});
            let mut in_conversation = by_receiver.clone();
            in_conversation["conversationId"] = json!(conversation);
            let calls = [
                ("conversation.catalogueHead", by_receiver),
                ("conversation.recordsHead", in_conversation),
            ]
            .map(|(method, params)| (method, probe.call(method, params).unwrap()));
            (ready, calls)
        })
    };
    // The device, shared with, is let past each check of who may read, as
    // row H8 finds: its catalogue head is answered, and its records head
    // finds no history yet.
    let (_, by_device) = calls(&device).await;
    let device_codes: Vec<_> = by_device
        .iter()
        .map(|(method, answer)| (*method, code(answer).to_owned()))
        .collect();
    assert_eq!(
        device_codes,
        [
            ("conversation.catalogueHead", String::new()),
            ("conversation.recordsHead", "history_pruned".into()),
        ]
    );
    assert_eq!(by_device[0].1["ok"], true, "{}", by_device[0].1);
    // The worker is who it was paired as, holding serving alone, and is
    // refused each.
    let (ready, by_worker) = calls(&worker).await;
    assert_eq!(ready["ok"], true, "{ready}");
    assert_eq!(
        ready["payload"]["grants"],
        json!([{
            "action": "environment.serve",
            "resource": {"organizationId": "org", "id": "gateway"},
        }])
    );
    for (method, answer) in &by_worker {
        assert_eq!(code(answer), "forbidden", "worker {method}: {answer}");
    }
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Row H8 (`docs/design/auth/peer-gateways.md`): a paired peer reads, on the
/// native channel, exactly what the owner granted it, as a device does. The
/// owner shares one of two conversations with the peer's credential, which
/// applies; an access answer about another credential, or one that
/// contradicts itself, is still refused. The peer's record head on the
/// granted conversation reaches the source, while the ungranted one is
/// refused `wrong_owner`; its catalogue head is the granted rows' revision
/// and its manifest lists the granted conversation alone. An unshare takes
/// the conversation away again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peer_reads_only_what_it_was_granted() {
    let fixture = Fixture::new().await;
    let metadata = conversation_store(&fixture);
    let sessions = sessions_on(
        &fixture,
        Arc::new(Devices(fixture.registry.clone())),
        metadata.clone(),
        false,
    );
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions)).await;
    let peer = pair_as(&fixture, address, "peer", ConsentClass::PeerRead).await;
    let device = pair(&fixture, address, "device").await;
    let owned = || {
        Conversation::new(
            ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
            Creation::new(
                nessa_auth::domain::Owner::person(
                    fixture.session.context().organization_id().clone(),
                    fixture.session.context().principal_id().clone(),
                ),
                fixture.session.context().principal_id().clone(),
                "panel".into(),
                "create".into(),
                1,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("model").unwrap(),
            ConversationApprovalMode::Ask,
        )
    };
    let (granted, other) = (owned(), owned());
    let (id, ungranted) = (granted.id().clone(), other.id().clone());
    metadata.create(granted).await.unwrap();
    metadata.create(other).await.unwrap();
    let caller = |request: &str| ConversationCaller {
        organization_id: fixture.session.context().organization_id().clone(),
        principal_id: fixture.session.context().principal_id().clone(),
        surface_id: "panel".into(),
        action_id: request.into(),
        person: None,
    };
    let peer_credential = CredentialId::new(peer.credential.clone()).unwrap();
    // An access reader that answers about another credential (here, always
    // the device's), one that names the device's actor on the peer's
    // credential against the peer's own membership, or one whose read is on
    // another gateway, grants nothing.
    let misread = MisreadAccess(
        fixture.registry.clone(),
        CredentialId::new(device.credential.clone()).unwrap(),
    );
    let contradictory = ContradictoryAccess(
        fixture.registry.clone(),
        CredentialId::new(device.credential.clone()).unwrap(),
    );
    let elsewhere = ElsewhereAccess(fixture.registry.clone());
    let readers: [(&dyn AccessReader, &str); 3] = [
        (&misread, "share-peer-misread"),
        (&contradictory, "share-peer-contradictory"),
        (&elsewhere, "share-peer-elsewhere"),
    ];
    for (access, request) in readers {
        let policy = access_policy();
        let shares = ShareConversation {
            conversations: metadata.as_ref(),
            receivers: fixture.receivers.as_ref(),
            grants: metadata.as_ref(),
            access,
            gateway: &gateway(),
            policy: policy.as_ref(),
            inventory: None,
        };
        assert!(matches!(
            shares
                .share(
                    caller(request),
                    id.clone(),
                    peer_credential.clone(),
                    Capabilities::read(),
                    None,
                    None,
                    110,
                )
                .await,
            Err(ConversationError::ShareTargetNotPaired)
        ));
        assert!(!metadata.is_granted(&id, &peer.receiver).await.unwrap());
    }
    let policy = access_policy();
    let shares = ShareConversation {
        conversations: metadata.as_ref(),
        receivers: fixture.receivers.as_ref(),
        grants: metadata.as_ref(),
        access: fixture.registry.as_ref(),
        gateway: &gateway(),
        policy: policy.as_ref(),
        inventory: None,
    };
    assert!(
        shares
            .share(
                caller("share-peer"),
                id.clone(),
                peer_credential.clone(),
                Capabilities::read(),
                None,
                None,
                110
            )
            .await
            .unwrap()
            .applied
    );
    assert!(metadata.is_granted(&id, &peer.receiver).await.unwrap());
    let reads = |paired: &Paired| {
        let credential = paired.credential.clone();
        let (receiver, epoch) = (paired.receiver.clone(), paired.epoch.to_string());
        let saved = paired.store.clone();
        let (granted, ungranted) = (id.to_string(), ungranted.to_string());
        blocking(move || {
            let mut probe = Probe::open(address, &saved);
            let nonce = probe.nonce.clone();
            let ready = probe.authenticate(&credential, &nonce).unwrap();
            assert_eq!(ready["ok"], true, "{ready}");
            let by_receiver = json!({"receiverId": receiver, "accessEpoch": epoch});
            let in_conversation = |conversation: &str| {
                let mut params = by_receiver.clone();
                params["conversationId"] = json!(conversation);
                params
            };
            let head = probe
                .call("conversation.catalogueHead", by_receiver.clone())
                .unwrap();
            let manifest = (head["ok"] == true).then(|| {
                let payload = &head["payload"];
                probe
                    .call(
                        "conversation.catalogueManifest",
                        json!({"accessEpoch": epoch, "request": {
                            "pass": {"scope": payload["scope"], "completed": "0",
                                     "boundary": payload["head"], "generation": "1"},
                            "maxEntries": 16}}),
                    )
                    .unwrap()
            });
            let calls = [
                ("recordsHead granted", in_conversation(&granted)),
                ("recordsHead ungranted", in_conversation(&ungranted)),
            ]
            .map(|(label, params)| {
                (
                    label,
                    probe.call("conversation.recordsHead", params).unwrap(),
                )
            });
            (head, manifest, calls)
        })
    };
    let entries = |manifest: &Option<Value>| -> Vec<String> {
        let manifest = manifest.as_ref().expect("an answered head");
        assert_eq!(manifest["ok"], true, "{manifest}");
        manifest["payload"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["key"]["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let answer = |calls: &[(&str, Value); 2], label: &str| {
        calls
            .iter()
            .find(|(name, _)| *name == label)
            .unwrap()
            .1
            .clone()
    };
    let (head, manifest, calls) = reads(&peer).await;
    assert_eq!(head["ok"], true, "{head}");
    let peer_head = head["payload"]["head"].as_str().unwrap().to_owned();
    assert_eq!(entries(&manifest), vec![id.to_string()]);
    for (label, expected) in [
        ("recordsHead granted", "history_pruned"),
        ("recordsHead ungranted", "wrong_owner"),
    ] {
        let answer = answer(&calls, label);
        assert_eq!(code(&answer), expected, "peer {label}: {answer}");
    }
    // The owner's work on a conversation the peer was not granted moves the
    // owner's head (here, a share to the device) and not the peer's.
    assert!(
        shares
            .share(
                caller("share-device"),
                ungranted.clone(),
                CredentialId::new(device.credential.clone()).unwrap(),
                Capabilities::read(),
                None,
                None,
                110,
            )
            .await
            .unwrap()
            .applied
    );
    let (head, _, calls) = reads(&device).await;
    assert_ne!(head["payload"]["head"].as_str().unwrap(), peer_head);
    assert_eq!(code(&answer(&calls, "recordsHead granted")), "wrong_owner");
    let (head, _, _) = reads(&peer).await;
    assert_eq!(head["payload"]["head"].as_str().unwrap(), peer_head);
    // Now the owner's head is past the peer's. Probe it as a peer would.
    let probes = {
        let credential = peer.credential.clone();
        let (receiver, epoch) = (peer.receiver.clone(), peer.epoch.to_string());
        let saved = peer.store.clone();
        let ungranted = ungranted.to_string();
        blocking(move || {
            let mut probe = Probe::open(address, &saved);
            let nonce = probe.nonce.clone();
            let ready = probe.authenticate(&credential, &nonce).unwrap();
            assert_eq!(ready["ok"], true, "{ready}");
            let head = probe
                .call(
                    "conversation.catalogueHead",
                    json!({"receiverId": receiver, "accessEpoch": epoch}),
                )
                .unwrap();
            let payload = &head["payload"];
            let shown: u64 = payload["head"].as_str().unwrap().parse().unwrap();
            let pass = |boundary: u64| {
                json!({"scope": payload["scope"], "completed": "0",
                       "boundary": boundary.to_string(), "generation": "1"})
            };
            let over = probe
                .call(
                    "conversation.catalogueManifest",
                    json!({"accessEpoch": epoch, "request": {"pass": pass(shown + 1), "maxEntries": 16}}),
                )
                .unwrap();
            let mut resolve = |id: &str| {
                probe
                    .call(
                        "conversation.catalogueResolve",
                        json!({"accessEpoch": epoch, "pass": pass(shown),
                               "descriptor": {"key": {"creation": "2", "id": id},
                                              "revision": "2", "deleted": false},
                               "maxPayloadBytes": 65536}),
                    )
                    .unwrap()
            };
            let resolve = (
                resolve(&ungranted),
                resolve(&Uuid::new_v4().to_string()),
            );
            let mut scope = payload["scope"].clone();
            scope["stream"] = json!(format!("conversation:{ungranted}"));
            let page = probe
                .call(
                    "conversation.recordsPage",
                    json!({"conversationId": ungranted, "accessEpoch": epoch,
                           "request": {"scope": scope, "after": "0", "target": "1",
                                       "maxRecords": 16, "maxPayloadBytes": 1024,
                                       "maxRecordBytes": 1024}}),
                )
                .unwrap();
            (over, resolve, page)
        })
        .await
    };
    let (over, (resolved, missing), page) = probes;
    // A boundary past the peer's own head is refused, so probing boundaries
    // finds that head and never the owner's.
    assert_eq!(code(&over), "invalid_request", "{over}");
    // An ungranted conversation resolves exactly as one that does not exist.
    assert_eq!(resolved["ok"], false, "{resolved}");
    assert_eq!(
        resolved["error"], missing["error"],
        "{resolved} / {missing}"
    );
    // Its record pages are refused before any source is read.
    assert_eq!(code(&page), "wrong_owner", "{page}");
    // An unshare takes it away, and moves the peer's head forward.
    assert!(shares
        .unshare(
            caller("unshare-peer"),
            id.clone(),
            peer_credential,
            None,
            110
        )
        .await
        .unwrap());
    let (head, manifest, calls) = reads(&peer).await;
    let after: u64 = head["payload"]["head"].as_str().unwrap().parse().unwrap();
    assert!(after > peer_head.parse().unwrap(), "{head}");
    assert!(entries(&manifest).is_empty());
    assert_eq!(code(&answer(&calls, "recordsHead granted")), "wrong_owner");
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Row H5: revoking a peer's credential refuses its next connection at
/// `openProduct`, the same as a device's.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_revoked_peer_gateway_is_refused_its_next_connection() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions(&fixture))).await;
    let peer = pair_as(&fixture, address, "peer", ConsentClass::PeerRead).await;
    let registry = fixture.registry.clone();
    let credential = peer.credential.clone();
    let saved = peer.store.clone();
    let after = blocking(move || {
        // A paired peer is admitted: `openProduct` answers a challenge.
        drop(Probe::open(address, &saved));
        registry
            .revoke_sync(RevokeCredentialRequest {
                request_id: "revoke-peer".into(),
                issuer_principal_id: "owner".into(),
                credential_id: credential,
                revoked_at: 111,
            })
            .unwrap();
        let (key, pin) = device_key(&saved);
        open_product(address, NativeIdentity::restore(key).unwrap(), pin)
    })
    .await;
    assert!(
        matches!(after, Some(NativePairingReply::Refused)),
        "{after:?}"
    );
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Row PR7: a read naming another receiver or a stale epoch is refused by
/// admission with its own code.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn protected_session_refuses_scope_substitution() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions(&fixture))).await;
    let first = pair(&fixture, address, "first").await;
    let second = pair(&fixture, address, "second").await;
    let credential = first.credential.clone();
    let (receiver, epoch, other) = (first.receiver.clone(), first.epoch, second.receiver.clone());
    let saved = first.store.clone();
    let (wrong, stale, current) = blocking(move || {
        let mut probe = Probe::open(address, &saved);
        let nonce = probe.nonce.clone();
        assert_eq!(probe.authenticate(&credential, &nonce).unwrap()["ok"], true);
        let wrong = probe.catalogue_head(&other, epoch).unwrap();
        let stale = probe.catalogue_head(&receiver, epoch + 1).unwrap();
        let current = probe.catalogue_head(&receiver, epoch).unwrap();
        (wrong, stale, current)
    })
    .await;
    assert_eq!(code(&wrong), "wrong_receiver", "{wrong}");
    assert_eq!(code(&stale), "stale_epoch", "{stale}");
    assert_eq!(
        current["ok"], true,
        "the exact scope still reads: {current}"
    );
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Row PR8: an authentication frame carrying another connection's nonce is
/// refused, though the key and credential are right.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn protected_session_refuses_replayed_authentication() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, _) = fixture.listener_serving(Some(sessions(&fixture))).await;
    let device = pair(&fixture, address, "device").await;
    let credential = device.credential.clone();
    let saved = device.store.clone();
    let (replayed, fresh) = blocking(move || {
        let first = Probe::open(address, &saved);
        let mut second = Probe::open(address, &saved);
        let replayed = second.authenticate(&credential, &first.nonce).unwrap();
        let mut third = Probe::open(address, &saved);
        let nonce = third.nonce.clone();
        let fresh = third.authenticate(&credential, &nonce).unwrap();
        (replayed, fresh)
    })
    .await;
    assert_eq!(code(&replayed), "unauthorized", "{replayed}");
    assert_eq!(fresh["ok"], true, "{fresh}");
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Row PR9: an announced frame above the request bound, and a frame cut short
/// by the device's close, end the session without a reply; the gateway goes on
/// serving and every permit returns.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn protected_session_ends_on_truncated_and_oversized_frames() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, connections) =
        fixture.listener_serving(Some(sessions(&fixture))).await;
    let device = pair(&fixture, address, "device").await;
    let credential = device.credential.clone();
    let saved = device.store.clone();
    let (oversized, healthy) = blocking(move || {
        let mut probe = Probe::open(address, &saved);
        let nonce = probe.nonce.clone();
        assert_eq!(probe.authenticate(&credential, &nonce).unwrap()["ok"], true);
        let announced = u32::try_from(MAX_PROTECTED_REQUEST_BYTES + 1).unwrap();
        probe.send_raw(&announced.to_be_bytes());
        let oversized = probe.value();
        let mut truncated = Probe::open(address, &saved);
        let nonce = truncated.nonce.clone();
        assert_eq!(
            truncated.authenticate(&credential, &nonce).unwrap()["ok"],
            true
        );
        truncated.send_raw(&100u32.to_be_bytes());
        truncated.send_raw(b"{\"type\":");
        drop(truncated);
        let mut healthy = Probe::open(address, &saved);
        let nonce = healthy.nonce.clone();
        (
            oversized,
            healthy.authenticate(&credential, &nonce).unwrap(),
        )
    })
    .await;
    assert!(oversized.is_none(), "no reply to an oversized frame");
    assert_eq!(healthy["ok"], true, "{healthy}");
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    tokio::time::timeout(WAIT, connections.shutdown())
        .await
        .expect("every protected session returned its permit");
    fixture.gateway.shutdown().await;
}

/// Rows PR2, PR13: only a first envelope selects the product session, and
/// only where sessions are composed; otherwise the answer is `Refused`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn open_product_is_only_a_first_envelope_and_needs_sessions() {
    let fixture = Fixture::new().await;
    let (served, stop, listener, _) = fixture.listener_serving(Some(sessions(&fixture))).await;
    let (unserved, stop_unserved, unserved_listener, _) = fixture.listener_serving(None).await;
    let pin = fixture.gateway.identity().public_spki();
    // An open invitation, so the Hello is answered and the next envelope is
    // the one under test.
    fixture
        .gateway
        .create(
            fixture.session.clone(),
            ConsentClass::DeviceRead,
            false,
            OsEntropy,
        )
        .await
        .unwrap();
    let replies = blocking(move || {
        let exchange = |address: SocketAddr, requests: Vec<NativePairingRequest>| {
            let identity = NativeIdentity::generate(&mut OsEntropy).unwrap();
            let socket = TcpStream::connect(address).unwrap();
            socket.set_read_timeout(Some(WAIT)).unwrap();
            let transport =
                NativeTransport::connect(socket, &identity, GatewayTrust::Pinned(pin)).unwrap();
            let mut channel = EnrollmentChannel::new(transport);
            let mut replies = Vec::new();
            for request in requests {
                channel
                    .send_envelope(&encode_request(&request).unwrap())
                    .unwrap();
                replies.push(decode_reply(&channel.receive_envelope().unwrap()).unwrap());
            }
            replies
        };
        let after_hello = exchange(
            served,
            vec![
                NativePairingRequest::Hello(nessa_auth::domain::pairing::AttemptId::new([7; 16])),
                NativePairingRequest::OpenProduct,
            ],
        );
        let without_sessions = exchange(unserved, vec![NativePairingRequest::OpenProduct]);
        (after_hello, without_sessions)
    })
    .await;
    let (after_hello, without_sessions) = replies;
    // After Hello, OpenProduct is out of order: the enrollment rows' Phase
    // refusal, answered `Refused`.
    assert!(matches!(
        after_hello.as_slice(),
        [NativePairingReply::Hello(_), NativePairingReply::Refused]
    ));
    assert!(matches!(
        without_sessions.as_slice(),
        [NativePairingReply::Refused]
    ));
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
    stop_unserved.send(()).unwrap();
    unserved_listener.await.unwrap().unwrap();
    fixture.gateway.shutdown().await;
}

/// Rows PR10, PR11 and review F6b/F6c: product sessions have a pool of their
/// own, so eight held sessions refuse a ninth `openProduct` with `Refused` yet
/// leave enrollment and pinned status served; a stop wakes every held
/// session at once, an unauthenticated one included, well inside the
/// handshake deadline.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn protected_sessions_have_their_own_pool_and_are_woken_by_shutdown() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, connections) =
        fixture.listener_serving(Some(sessions(&fixture))).await;
    let device = pair(&fixture, address, "device").await;
    let credential = device.credential.clone();
    let saved = device.store.clone();
    let (held, ninth) = blocking(move || {
        let mut held = (0..7)
            .map(|_| {
                let mut probe = Probe::open(address, &saved);
                let nonce = probe.nonce.clone();
                assert_eq!(probe.authenticate(&credential, &nonce).unwrap()["ok"], true);
                probe
            })
            .collect::<Vec<_>>();
        // The eighth holds its permit before authenticating.
        held.push(Probe::open(address, &saved));
        let (key, pin) = device_key(&saved);
        let identity = NativeIdentity::restore(key).unwrap();
        let socket = TcpStream::connect(address).unwrap();
        socket.set_read_timeout(Some(WAIT)).unwrap();
        let transport =
            NativeTransport::connect(socket, &identity, GatewayTrust::Pinned(pin)).unwrap();
        let mut channel = EnrollmentChannel::new(transport);
        channel
            .send_envelope(&encode_request(&NativePairingRequest::OpenProduct).unwrap())
            .unwrap();
        let ninth = decode_reply(&channel.receive_envelope().unwrap()).unwrap();
        (held, ninth)
    })
    .await;
    assert!(
        matches!(ninth, NativePairingReply::Refused),
        "a full product pool refuses the ninth session: {ninth:?}"
    );
    // Pinned status, which a purge depends on, is still served.
    let client =
        NativeEnrollmentClient::new(device.store.clone(), RuntimeDependencies::default().clock);
    let status = tokio::time::timeout(
        WAIT,
        client.status(TcpStream::connect(address).unwrap(), None),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        matches!(status, NativePairingStatus::Active { .. }),
        "{status:?}"
    );
    client.shutdown().await;
    let stopped = std::time::Instant::now();
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, listener)
        .await
        .expect("stop wakes and collects every held protected session")
        .unwrap()
        .unwrap();
    assert!(
        stopped.elapsed() < std::time::Duration::from_secs(5),
        "woken at once, not at the 10 s handshake deadline: {:?}",
        stopped.elapsed()
    );
    tokio::time::timeout(WAIT, connections.shutdown())
        .await
        .expect("every permit, connection and product, is back");
    assert_eq!(connections.product_wake_report().unwrap().iter().count(), 8);
    let closed = blocking(move || held.into_iter().all(|mut probe| probe.value().is_none())).await;
    assert!(closed, "every held session was closed by the wake");
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_idle_record_carrier_uses_product_wake_while_status_and_product_keep_serving() {
    let fixture = Fixture::phone_owner().await;
    let metadata = conversation_store(&fixture);
    let sessions = sessions_on(
        &fixture,
        Arc::new(Devices(fixture.registry.clone())),
        metadata.clone(),
        true,
    );
    let connections = Arc::new(
        NativeEnrollmentConnections::new(
            fixture.gateway.clone(),
            RuntimeDependencies::default().clock,
        )
        .with_protected_sessions(sessions.clone())
        .with_record_carrier(sessions),
    );
    let socket = TcpEnrollmentAccept::new(TokioTcpListener::bind("127.0.0.1:0").await.unwrap());
    let address = socket.local_address().unwrap();
    let listener = NativeEnrollmentListener::new(socket, connections.clone());
    let (stop, stopped) = oneshot::channel();
    let serving = tokio::spawn(listener.run(
        OsEntropy::default,
        async { stopped.await.unwrap() },
        |_| panic!("listener failed"),
    ));
    let phone = pair_as(
        &fixture,
        address,
        "record-owner",
        ConsentClass::OwnerPhoneReadWrite,
    )
    .await;
    let conversation = Conversation::new(
        ConversationId::new(&Uuid::new_v4().to_string()).unwrap(),
        Creation::new(
            nessa_auth::domain::Owner::person(
                fixture.session.context().organization_id().clone(),
                fixture.session.context().principal_id().clone(),
            ),
            fixture.session.context().principal_id().clone(),
            "panel".into(),
            "create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    let stream = Id::new(conversation.id().to_string()).unwrap();
    metadata.create(conversation).await.unwrap();
    let scope = Scope::new(
        Id::new(&phone.receiver).unwrap(),
        Id::new("gateway").unwrap(),
        stream,
        Id::new("fixture-generation").unwrap(),
        Id::new("fixture-schema").unwrap(),
        Id::new(format!("epoch-{}", phone.epoch)).unwrap(),
    );
    let credential = phone.credential.clone();
    let saved = phone.store.clone();
    let epoch = phone.epoch;
    let (mut idle, target) = blocking(move || {
        let (key, pin) = device_key(&saved);
        let identity = NativeIdentity::restore(key).unwrap();
        let socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let target = socket.local_addr().unwrap();
        let transport =
            NativeTransport::connect(socket, &identity, GatewayTrust::Pinned(pin)).unwrap();
        let mut channel = EnrollmentChannel::new(transport);
        let selected = NativePairingRequest::OpenRecordCarrierV1(RecordCarrierOpen {
            credential: CredentialId::new(credential).unwrap(),
            access_epoch: epoch,
            scope,
            mode: RecordCarrierMode::Head,
        });
        channel
            .send_envelope(&encode_request(&selected).unwrap())
            .unwrap();
        assert!(matches!(
            decode_reply(&channel.receive_envelope().unwrap()).unwrap(),
            NativePairingReply::RecordCarrierV1Accepted
        ));
        // No source request is sent; the selected worker waits for Bind.
        (channel.into_transport(), target)
    })
    .await;

    let enrollment =
        NativeEnrollmentClient::new(phone.store.clone(), RuntimeDependencies::default().clock);
    assert!(matches!(
        tokio::time::timeout(
            Duration::from_secs(3),
            enrollment.status(TcpStream::connect(address).unwrap(), None)
        )
        .await
        .unwrap()
        .unwrap(),
        NativePairingStatus::Active { .. }
    ));
    enrollment.shutdown().await;
    blocking(move || {
        let mut product = Probe::open(address, &phone.store);
        let nonce = product.nonce.clone();
        assert_eq!(
            product.authenticate(&phone.credential, &nonce).unwrap()["ok"],
            true
        );
        assert_eq!(
            product.call("server.health", json!({})).unwrap()["ok"],
            true
        );
    })
    .await;

    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(3), serving)
        .await
        .expect("wake drains the idle record worker without waiting for its phase deadline")
        .unwrap()
        .unwrap();
    assert!(connections
        .product_wake_report()
        .unwrap()
        .iter()
        .any(|wake| wake.target() == target));
    assert!(!connections
        .wake_report()
        .unwrap()
        .iter()
        .any(|wake| wake.target() == target));
    blocking(move || match idle.read(&mut [0_u8; 1]) {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset
            ) => {}
        outcome => panic!("shutdown did not close the original record stream: {outcome:?}"),
    })
    .await;
    fixture.gateway.shutdown().await;
}

/// `openProduct` on a TLS connection with `identity`'s key: the gateway's
/// first reply, or `None` once it closed. A product session's first reply is
/// its challenge, which is not an enrollment envelope.
fn open_product(
    address: SocketAddr,
    identity: NativeIdentity,
    pin: [u8; 44],
) -> Option<NativePairingReply> {
    open_product_held(address, identity, pin).0
}
/// As [`open_product`], keeping the device's end of the connection open.
fn open_product_held(
    address: SocketAddr,
    identity: NativeIdentity,
    pin: [u8; 44],
) -> (Option<NativePairingReply>, EnrollmentChannel<TcpStream>) {
    let socket = TcpStream::connect(address).unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    let transport = NativeTransport::connect(socket, &identity, GatewayTrust::Pinned(pin)).unwrap();
    let mut channel = EnrollmentChannel::new(transport);
    channel
        .send_envelope(&encode_request(&NativePairingRequest::OpenProduct).unwrap())
        .unwrap();
    let reply = channel
        .receive_envelope()
        .ok()
        .and_then(|bytes| decode_reply(&bytes).ok());
    (reply, channel)
}

/// Row PR15 (review round 2): only a key holding an active device credential
/// may take a product permit. Keys that are not paired, and a revoked one, are
/// answered `Refused` and hold nothing: after more refusals than the pool has
/// permits, the paired device still opens all eight sessions.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unregistered_and_revoked_keys_take_no_product_permit() {
    let fixture = Fixture::new().await;
    let (address, stop, listener, connections) =
        fixture.listener_serving(Some(sessions(&fixture))).await;
    let paired = pair(&fixture, address, "paired").await;
    let revoked = pair(&fixture, address, "revoked").await;
    fixture
        .registry
        .revoke_sync(RevokeCredentialRequest {
            request_id: "revoke-device".into(),
            issuer_principal_id: "owner".into(),
            credential_id: revoked.credential.clone(),
            revoked_at: 111,
        })
        .unwrap();
    let pin = fixture.gateway.identity().public_spki();
    let credential = paired.credential.clone();
    let saved = paired.store.clone();
    let revoked_store = revoked.store.clone();
    let (strangers, revoked_reply, held) = blocking(move || {
        // Every refused peer keeps its end open while the paired device takes
        // the pool: a refusal that took a product permit first would leave
        // these connections holding it, and the paired device short.
        let mut open = Vec::new();
        let mut strangers = Vec::new();
        for _ in 0..8 {
            let (reply, channel) = open_product_held(
                address,
                NativeIdentity::generate(&mut OsEntropy).unwrap(),
                pin,
            );
            strangers.push(reply);
            open.push(channel);
        }
        let (key, pin) = device_key(&revoked_store);
        let (revoked_reply, channel) =
            open_product_held(address, NativeIdentity::restore(key).unwrap(), pin);
        open.push(channel);
        let held = (0..8)
            .map(|_| {
                let mut probe = Probe::open(address, &saved);
                let nonce = probe.nonce.clone();
                assert_eq!(probe.authenticate(&credential, &nonce).unwrap()["ok"], true);
                probe
            })
            .collect::<Vec<_>>();
        (strangers, revoked_reply, (held, open))
    })
    .await;
    let (held, open) = held;
    assert!(
        strangers
            .iter()
            .all(|reply| matches!(reply, Some(NativePairingReply::Refused))),
        "{strangers:?}"
    );
    assert!(
        matches!(revoked_reply, Some(NativePairingReply::Refused)),
        "{revoked_reply:?}"
    );
    assert_eq!(held.len(), 8, "the paired device holds the whole pool");
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, listener)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    tokio::time::timeout(WAIT, connections.shutdown())
        .await
        .unwrap();
    drop(held);
    drop(open);
    fixture.gateway.shutdown().await;
}

/// Row PR15 (review round 3): when the key lookup cannot read the registry,
/// a paired device's `openProduct` is refused too, and no product permit is
/// taken: with eight such refused connections held open, the stop sweeps no
/// product session.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unreadable_registry_refuses_product_admission() {
    let fixture = Fixture::new().await;
    let devices = Arc::new(Unreadable(fixture.registry.clone()));
    let (address, stop, listener, connections) = fixture
        .listener_serving(Some(sessions_with(&fixture, devices)))
        .await;
    let paired = pair(&fixture, address, "paired").await;
    let saved = paired.store.clone();
    let (replies, open) = blocking(move || {
        let mut replies = Vec::new();
        let mut open = Vec::new();
        for _ in 0..8 {
            let (key, pin) = device_key(&saved);
            let (reply, channel) =
                open_product_held(address, NativeIdentity::restore(key).unwrap(), pin);
            replies.push(reply);
            open.push(channel);
        }
        (replies, open)
    })
    .await;
    assert!(
        replies
            .iter()
            .all(|reply| matches!(reply, Some(NativePairingReply::Refused))),
        "{replies:?}"
    );
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, listener)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    tokio::time::timeout(WAIT, connections.shutdown())
        .await
        .unwrap();
    assert_eq!(
        connections
            .product_wake_report()
            .map_or(0, |report| report.iter().count()),
        0,
        "no refused connection holds a product permit"
    );
    drop(open);
    fixture.gateway.shutdown().await;
}
