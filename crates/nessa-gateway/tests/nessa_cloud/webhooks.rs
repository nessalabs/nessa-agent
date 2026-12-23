use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex as StdMutex,
};
use std::time::Duration;

use crate::nessa_cloud::application::CloudConnectionWatcher;
use async_trait::async_trait;
use axum::{
    body::Bytes,
    extract::{
        ws::{Message as AxumWsMessage, WebSocket},
        Path as AxumPath, State as AxumState, WebSocketUpgrade,
    },
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use nessa_account_key::{
    application::SignedIn,
    infrastructure::halfway::{signs_out_at, SignedOut},
};
use nessa_auth::application::ports::Clock;
use nessa_vault::{
    application::{Caller as VaultCaller, Clock as VaultClock, ObservationClock, Vault},
    domain::Passphrase,
    infrastructure::{EncryptedFileVault, FileAudit, OsEntropy},
};
use ring::{
    digest::{digest, SHA256},
    hmac,
    signature::{UnparsedPublicKey, ED25519},
};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::Notify;

use crate::nessa_cloud::{
    application::{
        AuditUnavailable, CloudAudit, CloudAuditRecord, CloudCaller, CloudConnectionStore,
        CloudSignIns, HeldConnections, NessaCloudConnections,
    },
    domain::{
        AccountToken, AdmissionToken, CloudAccount, CloudTier, GatewayPublicKey,
        VerifiedCloudConnection,
    },
    infrastructure::{
        CloudGatewayIdentity, ConfiguredCloudEndpoint, DurableNessaCloudAudit,
        Ed25519CloudTokenVerifier, LoopbackCloudCallbacks, NessaCloudConfig, NessaCloudVaultAccess,
        VaultCloudConnectionStore,
    },
    webhooks::{
        application::{
            DecryptedWebhookRequest, EnvelopeOpenError, HooksKeyMaterial, HooksListView,
            HooksTurnAdmitter, NessaCloudWebhooks, SealedInboxDelivery, SignatureProblem,
            TurnAdmissionError, WebhooksError,
        },
        domain::{
            DeadLetterReason, HookCreator, HookId, HookProvider, HookSigningSecret,
            HooksStreamState, InboxKeyRing, HOOK_MAX_TURNS_PER_WINDOW, INBOX_KEY_ROTATION_SECONDS,
            MAX_CLOUD_DEAD_LETTERS, MAX_CLOUD_HOOKS, MAX_EXTRACTED_EVENT_BYTES,
        },
        infrastructure::{
            compute_key_id, inbox_keypair_from_secret_bytes, open_sealed_request_envelope,
            seal_request_envelope_for_test, verify_and_extract_delivery, BinaryWsStreamConnector,
            EnvelopeAadInput, HpkeHooksCrypto, SealedRequestEnvelope, SignedHooksHttpClient,
            VaultCloudWebhooksStore, ENVELOPE_INFO, MAX_DECOMPRESSED_ENVELOPE_BYTES,
        },
    },
};

const CONVERSATION_A: &str = "11111111-1111-4111-8111-111111111111";
const CONVERSATION_B: &str = "22222222-2222-4222-8222-222222222222";

struct FixedClock(AtomicU64);

impl FixedClock {
    fn new(unix_ms: u64) -> Self {
        Self(AtomicU64::new(unix_ms))
    }

    fn set_seconds(&self, seconds: u64) {
        self.0.store(seconds * 1000, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct ZeroVaultClock;

impl VaultClock for ZeroVaultClock {
    fn seconds(&self) -> u64 {
        0
    }
}

impl ObservationClock for ZeroVaultClock {
    fn unix_millis(&self) -> Result<u64, nessa_vault::domain::Failure> {
        Ok(1_750_000_000_000)
    }
}

#[derive(Clone, Debug)]
struct AdmittedTurn {
    hook_id: String,
    credential_id: String,
    conversation_id: String,
    event_id: String,
    text: String,
}

struct RecordingTurnAdmitter {
    admitted: StdMutex<Vec<AdmittedTurn>>,
    revoked_credentials: StdMutex<Vec<String>>,
    missing_conversations: StdMutex<Vec<String>>,
    transient_fail: AtomicBool,
    notify: Notify,
}

impl RecordingTurnAdmitter {
    fn new() -> Self {
        Self {
            admitted: StdMutex::new(Vec::new()),
            revoked_credentials: StdMutex::new(Vec::new()),
            missing_conversations: StdMutex::new(Vec::new()),
            transient_fail: AtomicBool::new(false),
            notify: Notify::new(),
        }
    }

    fn revoke_credential(&self, credential_id: &str) {
        self.revoked_credentials
            .lock()
            .unwrap()
            .push(credential_id.to_owned());
    }

    fn mark_conversation_missing(&self, conversation_id: &str) {
        self.missing_conversations
            .lock()
            .unwrap()
            .push(conversation_id.to_owned());
    }

    fn turns(&self) -> Vec<AdmittedTurn> {
        self.admitted.lock().unwrap().clone()
    }
}

#[async_trait]
impl HooksTurnAdmitter for RecordingTurnAdmitter {
    async fn admit_turn(
        &self,
        hook_id: &HookId,
        creator: &HookCreator,
        conversation_id: &str,
        event_id: &str,
        text: String,
    ) -> Result<String, TurnAdmissionError> {
        if self.transient_fail.load(Ordering::SeqCst) {
            return Err(TurnAdmissionError::TransientUnavailable);
        }
        if self
            .revoked_credentials
            .lock()
            .unwrap()
            .iter()
            .any(|id| id == &creator.credential_id)
        {
            return Err(TurnAdmissionError::UnauthorizedCreator);
        }
        if self
            .missing_conversations
            .lock()
            .unwrap()
            .iter()
            .any(|id| id == conversation_id)
        {
            return Err(TurnAdmissionError::ConversationUnavailable);
        }
        let mut guard = self.admitted.lock().unwrap();
        let idx = guard.len() + 1;
        guard.push(AdmittedTurn {
            hook_id: hook_id.as_str().to_owned(),
            credential_id: creator.credential_id.clone(),
            conversation_id: conversation_id.to_owned(),
            event_id: event_id.to_owned(),
            text,
        });
        drop(guard);
        self.notify.notify_waiters();
        Ok(format!("exec_{idx}"))
    }
}

struct FlakyAudit {
    inner: DurableNessaCloudAudit,
    fail_hook_created: AtomicBool,
    fail_hook_revoked: AtomicBool,
    fail_delivery_audit: AtomicBool,
}

#[async_trait]
impl CloudAudit for FlakyAudit {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        if self.fail_hook_created.load(Ordering::SeqCst)
            && matches!(
                record.event,
                crate::nessa_cloud::application::CloudAuditEvent::HookCreated { .. }
            )
        {
            return Err(AuditUnavailable);
        }
        if self.fail_hook_revoked.load(Ordering::SeqCst)
            && matches!(
                record.event,
                crate::nessa_cloud::application::CloudAuditEvent::HookRevoked { .. }
            )
        {
            return Err(AuditUnavailable);
        }
        if self.fail_delivery_audit.load(Ordering::SeqCst)
            && matches!(
                record.event,
                crate::nessa_cloud::application::CloudAuditEvent::HookDeliveryAdmitted { .. }
                    | crate::nessa_cloud::application::CloudAuditEvent::HookDeliveryDeadLettered { .. }
            )
        {
            return Err(AuditUnavailable);
        }
        self.inner.record(record).await
    }
}

#[derive(Clone)]
struct QueuedDelivery {
    seq: u64,
    received_at: u64,
    key_id: [u8; 8],
    hook_id: String,
    ciphertext: Vec<u8>,
}

struct MockHooksServer {
    base_url: String,
    gateway_pk: [u8; 32],
    next_hook_num: AtomicU64,
    next_seq: AtomicU64,
    hooks: StdMutex<HashMap<String, ([u8; 32], String)>>,
    deliveries: StdMutex<Vec<QueuedDelivery>>,
    acked: StdMutex<Vec<u64>>,
    ws_connections: AtomicU64,
    quota_exceeded: AtomicBool,
    notify_delivery: Notify,
    notify_ack: Notify,
}

impl MockHooksServer {
    async fn start(gateway_pk: [u8; 32]) -> (Arc<Self>, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = Arc::new(Self {
            base_url: format!("http://127.0.0.1:{}", addr.port()),
            gateway_pk,
            next_hook_num: AtomicU64::new(0),
            next_seq: AtomicU64::new(0),
            hooks: StdMutex::new(HashMap::new()),
            deliveries: StdMutex::new(Vec::new()),
            acked: StdMutex::new(Vec::new()),
            ws_connections: AtomicU64::new(0),
            quota_exceeded: AtomicBool::new(false),
            notify_delivery: Notify::new(),
            notify_ack: Notify::new(),
        });
        let router = Router::new()
            .route("/v1/hooks", post(mock_register_hook))
            .route("/v1/hooks/{hook_id}", delete(mock_revoke_hook))
            .route("/v1/quota", get(mock_get_quota))
            .route("/v1/inbox/stream", get(mock_ws_stream))
            .with_state(state.clone());
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        (state, handle)
    }

    fn verify_control(&self, method: &Method, uri: &Uri, headers: &HeaderMap, body: &[u8]) -> bool {
        let Some(gw_hex) = headers.get("x-nessa-gateway").and_then(|v| v.to_str().ok()) else {
            return false;
        };
        if gw_hex != hex::encode(self.gateway_pk) {
            return false;
        }
        let Some(ts_str) = headers
            .get("x-nessa-timestamp")
            .and_then(|v| v.to_str().ok())
        else {
            return false;
        };
        let Ok(ts) = ts_str.parse::<u64>() else {
            return false;
        };
        let Some(nonce) = headers.get("x-nessa-nonce").and_then(|v| v.to_str().ok()) else {
            return false;
        };
        let Some(sig_hex) = headers
            .get("x-nessa-signature")
            .and_then(|v| v.to_str().ok())
        else {
            return false;
        };
        let Ok(sig_bytes) = hex::decode(sig_hex) else {
            return false;
        };
        let pq = uri.path_and_query().map(|p| p.as_str()).unwrap_or("/");
        let body_hash = digest(&SHA256, body);
        let mut msg = Vec::new();
        msg.extend_from_slice(b"nessa-hooks-req-v1\0");
        msg.extend_from_slice(method.as_str().as_bytes());
        msg.push(0);
        msg.extend_from_slice(pq.as_bytes());
        msg.push(0);
        msg.extend_from_slice(&ts.to_be_bytes());
        msg.extend_from_slice(nonce.as_bytes());
        msg.push(0);
        msg.extend_from_slice(body_hash.as_ref());
        UnparsedPublicKey::new(&ED25519, &self.gateway_pk)
            .verify(&msg, &sig_bytes)
            .is_ok()
    }

    fn enqueue_sealed(
        &self,
        hook_id: &str,
        received_at: u64,
        envelope: &SealedRequestEnvelope,
    ) -> u64 {
        let (inbox_pk, _) = self
            .hooks
            .lock()
            .unwrap()
            .get(hook_id)
            .cloned()
            .expect("hook registered");
        let key_id = compute_key_id(&inbox_pk);
        self.enqueue_with_key(hook_id, &inbox_pk, key_id, received_at, envelope)
    }

    fn enqueue_with_key(
        &self,
        hook_id: &str,
        inbox_pk: &[u8; 32],
        key_id: [u8; 8],
        received_at: u64,
        envelope: &SealedRequestEnvelope,
    ) -> u64 {
        let seq = self.next_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let ciphertext = seal_request_envelope_for_test(
            envelope,
            inbox_pk,
            EnvelopeAadInput {
                gateway_key: &self.gateway_pk,
                key_id: &key_id,
                hook_id,
                seq,
                received_at,
            },
        )
        .unwrap();
        self.deliveries.lock().unwrap().push(QueuedDelivery {
            seq,
            received_at,
            key_id,
            hook_id: hook_id.to_owned(),
            ciphertext,
        });
        self.notify_delivery.notify_waiters();
        seq
    }

    fn acked_seqs(&self) -> Vec<u64> {
        self.acked.lock().unwrap().clone()
    }
}

async fn mock_register_hook(
    AxumState(state): AxumState<Arc<MockHooksServer>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !state.verify_control(&method, &uri, &headers, &body) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"ok": false, "error": "invalid signature"})),
        )
            .into_response();
    }
    if state.quota_exceeded.load(Ordering::SeqCst) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"ok": false, "error": "Hook limit reached for tier"})),
        )
            .into_response();
    }
    let payload: Value = serde_json::from_slice(&body).unwrap();
    let pk_hex = payload["inbox_pk"].as_str().unwrap();
    let sig_hdr = payload["require_signature_header"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let pk_bytes: [u8; 32] = hex::decode(pk_hex).unwrap().try_into().unwrap();
    let n = state.next_hook_num.fetch_add(1, Ordering::SeqCst) + 1;
    let hook_id = format!("whk_test_hook_{n:04}");
    let url = format!("{}/hooks/{hook_id}", state.base_url);
    state
        .hooks
        .lock()
        .unwrap()
        .insert(hook_id.clone(), (pk_bytes, sig_hdr));
    (
        StatusCode::CREATED,
        Json(json!({
            "ok": true,
            "hookId": hook_id,
            "url": url,
            "cell": "local",
            "tier": "pro"
        })),
    )
        .into_response()
}

async fn mock_revoke_hook(
    AxumState(state): AxumState<Arc<MockHooksServer>>,
    AxumPath(hook_id): AxumPath<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    if !state.verify_control(&method, &uri, &headers, &[]) {
        return (StatusCode::UNAUTHORIZED, Json(json!({"ok": false}))).into_response();
    }
    let removed = state.hooks.lock().unwrap().remove(&hook_id).is_some();
    if removed {
        (StatusCode::OK, Json(json!({"ok": true}))).into_response()
    } else {
        (StatusCode::NOT_FOUND, Json(json!({"ok": false}))).into_response()
    }
}

async fn mock_get_quota(
    AxumState(state): AxumState<Arc<MockHooksServer>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    if !state.verify_control(&method, &uri, &headers, &[]) {
        return (StatusCode::UNAUTHORIZED, Json(json!({"ok": false}))).into_response();
    }
    if state.hooks.lock().unwrap().is_empty() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"ok": false, "error": "Unknown gateway"})),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "quota": {
                "tier": "pro",
                "daily_ingest_used": 7,
                "daily_ingest_limit": 20_000,
                "daily_egress_used_bytes": 2_048,
                "daily_egress_limit_bytes": 2_147_483_648u64,
                "queued_events": 0,
                "queued_events_limit": 2_000,
                "queued_bytes": 0,
                "queued_bytes_limit": 104_857_600
            }
        })),
    )
        .into_response()
}

async fn mock_ws_stream(
    AxumState(state): AxumState<Arc<MockHooksServer>>,
    ws: WebSocketUpgrade,
) -> Response {
    ws.on_upgrade(move |socket| handle_mock_ws(state, socket))
}

async fn handle_mock_ws(state: Arc<MockHooksServer>, mut socket: WebSocket) {
    state.ws_connections.fetch_add(1, Ordering::SeqCst);
    let challenge = [0x42u8; 32];
    let mut challenge_frame = Vec::with_capacity(33);
    challenge_frame.push(0x01);
    challenge_frame.extend_from_slice(&challenge);
    if socket
        .send(AxumWsMessage::Binary(challenge_frame.into()))
        .await
        .is_err()
    {
        return;
    }

    let Some(Ok(AxumWsMessage::Binary(auth))) = socket.recv().await else {
        return;
    };
    if auth.len() != 105 || auth[0] != 0x02 {
        return;
    }
    let gw_pk: [u8; 32] = auth[1..33].try_into().unwrap();
    if gw_pk != state.gateway_pk {
        return;
    }
    let sig = &auth[33..97];
    let mut cursor = u64::from_be_bytes(auth[97..105].try_into().unwrap());
    let mut signed = Vec::new();
    signed.extend_from_slice(b"nessa-hooks-ws-v1\0");
    signed.extend_from_slice(&gw_pk);
    signed.extend_from_slice(&challenge);
    if UnparsedPublicKey::new(&ED25519, &gw_pk)
        .verify(&signed, sig)
        .is_err()
    {
        return;
    }

    let (mut tx, mut rx) = socket.split();
    loop {
        let pending: Vec<QueuedDelivery> = {
            let acked = state.acked.lock().unwrap();
            state
                .deliveries
                .lock()
                .unwrap()
                .iter()
                .filter(|d| d.seq > cursor && !acked.contains(&d.seq))
                .cloned()
                .collect()
        };
        if !pending.is_empty() {
            for item in pending {
                let hook_bytes = item.hook_id.as_bytes();
                let mut frame = Vec::with_capacity(27 + hook_bytes.len() + item.ciphertext.len());
                frame.push(0x03);
                frame.extend_from_slice(&item.seq.to_be_bytes());
                frame.extend_from_slice(&item.received_at.to_be_bytes());
                frame.extend_from_slice(&item.key_id);
                frame.extend_from_slice(&(hook_bytes.len() as u16).to_be_bytes());
                frame.extend_from_slice(hook_bytes);
                frame.extend_from_slice(&item.ciphertext);
                if tx.send(AxumWsMessage::Binary(frame.into())).await.is_err() {
                    return;
                }
                cursor = cursor.max(item.seq);
            }
            continue;
        }

        tokio::select! {
            () = state.notify_delivery.notified() => {}
            incoming = rx.next() => {
                match incoming {
                    Some(Ok(AxumWsMessage::Binary(data))) if data.len() >= 3 && data[0] == 0x04 => {
                        let count = u16::from_be_bytes([data[1], data[2]]) as usize;
                        if data.len() == 3 + count * 8 {
                            let mut acked = state.acked.lock().unwrap();
                            for idx in 0..count {
                                let off = 3 + idx * 8;
                                let seq = u64::from_be_bytes(data[off..off + 8].try_into().unwrap());
                                if !acked.contains(&seq) {
                                    acked.push(seq);
                                }
                            }
                            drop(acked);
                            state.notify_ack.notify_waiters();
                        }
                    }
                    Some(Ok(AxumWsMessage::Ping(p))) => {
                        if tx.send(AxumWsMessage::Pong(p)).await.is_err() {
                            return;
                        }
                    }
                    Some(Ok(AxumWsMessage::Close(_))) | None | Some(Err(_)) => return,
                    _ => {}
                }
            }
        }
    }
}

fn caller() -> CloudCaller {
    CloudCaller {
        organization_id: "org_local".into(),
        principal_id: "owner_1".into(),
        credential_id: "cred_owner_1".into(),
    }
}

fn sign_github_body(secret_hex: &str, body: &[u8]) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret_hex.as_bytes());
    format!("sha256={}", hex::encode(hmac::sign(&key, body).as_ref()))
}

fn sign_stripe_body(secret_hex: &str, ts: u64, body: &[u8]) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret_hex.as_bytes());
    let mut signed = format!("{ts}.").into_bytes();
    signed.extend_from_slice(body);
    format!(
        "t={ts},v1={}",
        hex::encode(hmac::sign(&key, &signed).as_ref())
    )
}

async fn wait_until<F>(mut check: F)
where
    F: FnMut() -> bool,
{
    for _ in 0..200 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
    assert!(check(), "timed out waiting for condition");
}

struct Harness {
    _dir: tempfile::TempDir,
    _server_task: tokio::task::JoinHandle<()>,
    vault: Arc<Vault>,
    vault_session: nessa_vault::application::Session,
    clock: Arc<FixedClock>,
    audit: Arc<FlakyAudit>,
    admitter: Arc<RecordingTurnAdmitter>,
    connections: Arc<NessaCloudConnections>,
    signed_in: Arc<SignedIn>,
    webhooks: Arc<NessaCloudWebhooks>,
    server: Arc<MockHooksServer>,
    gateway_pk: GatewayPublicKey,
}

impl Harness {
    fn recorded(&self, event: &str) -> usize {
        let ending = format!("-{event}.json");
        let audit = std::fs::read_dir(self._dir.path().join("audit")).unwrap();
        audit
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(&ending))
            .count()
    }

    async fn setup() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let identity = Arc::new(CloudGatewayIdentity::from_seed(&[0x37u8; 32]).unwrap());
        let gateway_pk = identity.public_key();
        let (server, server_task) = MockHooksServer::start(*gateway_pk.as_bytes()).await;

        let vault = Vault::new(
            Arc::new(EncryptedFileVault::new(
                dir.path().join("vault"),
                Arc::new(OsEntropy),
            )),
            Arc::new(FileAudit::new(
                dir.path().join("vault-audit"),
                Arc::new(ZeroVaultClock),
            )),
            Arc::new(ZeroVaultClock),
        );
        let vault_session = vault.session(
            "sess_1".into(),
            VaultCaller {
                principal: "owner_1".into(),
                credential: "cred_owner_1".into(),
            },
        );
        let phrase = Passphrase::new("correct-horse-battery-staple-nessa".into()).unwrap();
        vault.create(&vault_session.lease(), phrase, &[]).unwrap();

        let clock = Arc::new(FixedClock::new(1_750_000_000_000));
        let config_json = json!({
            "webUrl": format!("{}/web", server.base_url),
            "hooksUrl": server.base_url,
            "devicesUrl": server.base_url,
            "pagesUrl": "https://nessa.page",
            "issuerPublicKey": "66792d4423a35cf5d94660fa838dcf4f6f5ac3fcf4c887fcbad5eaffa99e948f"
        });
        let config = NessaCloudConfig::parse(&serde_json::to_vec(&config_json).unwrap()).unwrap();
        let access = Arc::new(NessaCloudVaultAccess(vault.clone()));
        let conn_store = Arc::new(VaultCloudConnectionStore(vault.clone()));
        let audit = Arc::new(FlakyAudit {
            inner: DurableNessaCloudAudit::new(dir.path().join("audit"), clock.clone()),
            fail_hook_created: AtomicBool::new(false),
            fail_hook_revoked: AtomicBool::new(false),
            fail_delivery_audit: AtomicBool::new(false),
        });

        let connections = Arc::new(NessaCloudConnections::new(
            access.clone(),
            conn_store.clone(),
            Arc::new(ConfiguredCloudEndpoint::new(config.clone(), gateway_pk)),
            Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
            Arc::new(LoopbackCloudCallbacks),
            audit.clone(),
            clock.clone(),
        ));

        let admitter = Arc::new(RecordingTurnAdmitter::new());
        let control =
            Arc::new(SignedHooksHttpClient::new(identity.clone(), clock.clone()).unwrap());
        let signed_in = Arc::new(SignedIn::new(Arc::new(CloudSignIns {
            access: access.clone(),
            connections: connections.clone(),
        })));
        let webhooks = NessaCloudWebhooks::new_with_backoff(
            access,
            HeldConnections {
                signed_in: signed_in.clone(),
                store: conn_store,
            },
            Arc::new(VaultCloudWebhooksStore(vault.clone())),
            Arc::new(HpkeHooksCrypto::without_cloud_issuer()),
            control,
            Arc::new(BinaryWsStreamConnector::new(identity)),
            admitter.clone(),
            audit.clone(),
            clock.clone(),
            Duration::from_millis(50),
        );
        let watchers: [Arc<dyn CloudConnectionWatcher>; 2] = [signed_in.clone(), webhooks.clone()];
        for watcher in &watchers {
            connections.add_watcher(Arc::downgrade(watcher));
        }

        Self {
            _dir: dir,
            _server_task: server_task,
            vault,
            vault_session,
            clock,
            audit,
            admitter,
            connections,
            signed_in,
            webhooks,
            server,
            gateway_pk,
        }
    }

    async fn connect_account(&self, expires_at: u64) {
        self.connect_user("user_1", expires_at).await;
    }

    async fn connect_user(&self, user_id: &str, expires_at: u64) {
        let gen = self.vault.unlocked_generation().unwrap();
        let account = CloudAccount::new(
            user_id.into(),
            Some("nessa".into()),
            Some("nessa@example.com".into()),
            CloudTier::Pro,
            expires_at,
        )
        .unwrap();
        let verified = VerifiedCloudConnection::new(
            account,
            self.gateway_pk,
            self.server.base_url.clone(),
            AdmissionToken::new("eyJ1c2VyX2lkIjoidXNlcl8xIn0.c2lnbmF0dXJl".into()).unwrap(),
        )
        .unwrap()
        .with_account_token(Some(AccountToken::new("account.token".into()).unwrap()));
        VaultCloudConnectionStore(self.vault.clone())
            .save(gen, &verified)
            .await
            .unwrap();
        self.signed_in.changes();
        CloudConnectionWatcher::connection_changed(self.webhooks.as_ref());
    }
}

#[test]
fn spec_nchook_001_hpke_envelope_roundtrip_and_reference_vector() {
    let recipient_sk = [0x11u8; 32];
    let entropy = [0x22u8; 32];
    let keypair = inbox_keypair_from_secret_bytes(recipient_sk, 1_750_000_000);
    assert_eq!(
        hex::encode(keypair.public_key()),
        "7b4e909bbe7ffe44c465a220037d608ee35897d31ef972f07f74892cb0f73f13"
    );

    let aad = b"nessa-hooks-v1-vector-aad";
    let plaintext = b"hello from rfc9180 dhkem-x25519 chacha20poly1305";
    let sealed = nessa_hpke::seal(
        &entropy,
        keypair.public_key(),
        ENVELOPE_INFO,
        aad,
        plaintext,
    )
    .unwrap();
    let mut encapped = [0u8; 32];
    encapped.copy_from_slice(&sealed[..32]);
    let opened = nessa_hpke::open(
        &encapped,
        keypair.secret_key(),
        ENVELOPE_INFO,
        aad,
        &sealed[32..],
    )
    .unwrap();
    assert_eq!(opened.as_slice(), plaintext);

    let gateway_key = [0x55u8; 32];
    let envelope = SealedRequestEnvelope {
        method: "POST".into(),
        path: "/hooks/whk_abc123".into(),
        headers: vec![("x-hub-signature-256".into(), b"sha256=deadbeef".to_vec())],
        body: br#"{"action":"opened"}"#.to_vec(),
    };
    let key_id = keypair.key_id();
    let full_ct = seal_request_envelope_for_test(
        &envelope,
        keypair.public_key(),
        EnvelopeAadInput {
            gateway_key: &gateway_key,
            key_id: &key_id,
            hook_id: "whk_abc123",
            seq: 7,
            received_at: 1_750_000_050,
        },
    )
    .unwrap();
    let decoded = open_sealed_request_envelope(
        &full_ct,
        keypair.secret_key(),
        EnvelopeAadInput {
            gateway_key: &gateway_key,
            key_id: &key_id,
            hook_id: "whk_abc123",
            seq: 7,
            received_at: 1_750_000_050,
        },
        MAX_DECOMPRESSED_ENVELOPE_BYTES,
    )
    .unwrap();
    assert_eq!(decoded, envelope);
}

#[test]
fn spec_nchook_001_key_rotation_opens_previous_key_id() {
    let crypto = HpkeHooksCrypto::without_cloud_issuer();
    let first = inbox_keypair_from_secret_bytes([0x31u8; 32], 1_700_000_000);
    let second =
        inbox_keypair_from_secret_bytes([0x32u8; 32], 1_700_000_000 + INBOX_KEY_ROTATION_SECONDS);
    let ring = InboxKeyRing::new(first.clone(), None).rotate(second.clone());
    let gw = GatewayPublicKey::from_bytes([0x44u8; 32]);
    let env = SealedRequestEnvelope {
        method: "POST".into(),
        path: "/hooks/whk_rot".into(),
        headers: vec![],
        body: b"rotated".to_vec(),
    };

    let first_id = first.key_id();
    let sealed_old = seal_request_envelope_for_test(
        &env,
        first.public_key(),
        EnvelopeAadInput {
            gateway_key: gw.as_bytes(),
            key_id: &first_id,
            hook_id: "whk_rot",
            seq: 1,
            received_at: 1_750_000_000,
        },
    )
    .unwrap();
    let opened_old = crypto
        .open_envelope(
            &ring,
            gw,
            &SealedInboxDelivery {
                seq: 1,
                received_at_seconds: 1_750_000_000,
                key_id: first_id,
                hook_id: "whk_rot".into(),
                ciphertext: sealed_old.clone(),
            },
        )
        .unwrap();
    assert_eq!(opened_old.body, b"rotated");

    let unknown_id = [0xFFu8; 8];
    assert_eq!(
        crypto.open_envelope(
            &ring,
            gw,
            &SealedInboxDelivery {
                seq: 1,
                received_at_seconds: 1_750_000_000,
                key_id: unknown_id,
                hook_id: "whk_rot".into(),
                ciphertext: sealed_old,
            },
        ),
        Err(EnvelopeOpenError::UnknownKey)
    );
}

#[test]
fn spec_nchook_001_tampered_aad_or_oversized_zstd_rejected() {
    let keypair = inbox_keypair_from_secret_bytes([0x61u8; 32], 1_750_000_000);
    let gateway_key = [0x71u8; 32];
    let key_id = keypair.key_id();
    let env = SealedRequestEnvelope {
        method: "POST".into(),
        path: "/hooks/whk_1".into(),
        headers: vec![],
        body: vec![b'A'; 4096],
    };
    let ct = seal_request_envelope_for_test(
        &env,
        keypair.public_key(),
        EnvelopeAadInput {
            gateway_key: &gateway_key,
            key_id: &key_id,
            hook_id: "whk_1",
            seq: 9,
            received_at: 1_750_000_000,
        },
    )
    .unwrap();

    assert_eq!(
        open_sealed_request_envelope(
            &ct,
            keypair.secret_key(),
            EnvelopeAadInput {
                gateway_key: &gateway_key,
                key_id: &key_id,
                hook_id: "whk_1",
                seq: 10,
                received_at: 1_750_000_000,
            },
            MAX_DECOMPRESSED_ENVELOPE_BYTES,
        ),
        Err(EnvelopeOpenError::DecryptionFailed)
    );

    assert_eq!(
        open_sealed_request_envelope(
            &ct,
            keypair.secret_key(),
            EnvelopeAadInput {
                gateway_key: &gateway_key,
                key_id: &key_id,
                hook_id: "whk_1",
                seq: 9,
                received_at: 1_750_000_000,
            },
            1024,
        ),
        Err(EnvelopeOpenError::InvalidEnvelope)
    );
}

#[test]
fn spec_nchook_002_signature_verifiers_and_16kib_extraction_bound() {
    let secret = HookSigningSecret::from_bytes([0x88u8; 32]);
    let secret_hex = secret.to_hex();
    let hook_id = HookId::new("whk_sigtest".into()).unwrap();

    let huge_comment = "X".repeat(40_000);
    let gh_body = serde_json::to_vec(&json!({
        "action": "created",
        "repository": { "full_name": "nessalabs/nessa-agent" },
        "sender": { "login": "octocat" },
        "issue": { "title": "Webhook test", "html_url": "https://github.com/nessalabs/nessa-agent/issues/1" },
        "comment": { "body": huge_comment }
    }))
    .unwrap();
    let gh_sig = sign_github_body(&secret_hex, &gh_body);
    let gh_req = DecryptedWebhookRequest {
        method: "POST".into(),
        path: "/hooks/whk_sigtest".into(),
        headers: vec![
            ("x-github-event".into(), b"issue_comment".to_vec()),
            ("x-github-delivery".into(), b"deliv_123".to_vec()),
            ("x-hub-signature-256".into(), gh_sig.clone().into_bytes()),
        ],
        body: gh_body.clone(),
    };
    let extracted = verify_and_extract_delivery(
        HookProvider::Github,
        &secret,
        None,
        &hook_id,
        1,
        1_750_000_000,
        &gh_req,
    )
    .unwrap();
    assert_eq!(extracted.event_id, "deliv_123");
    assert!(extracted.formatted_text.len() <= MAX_EXTRACTED_EVENT_BYTES);
    assert!(extracted.formatted_text.contains("issue_comment.created"));

    let dup_req = DecryptedWebhookRequest {
        headers: vec![
            ("x-hub-signature-256".into(), b"sha256=00".to_vec()),
            ("X-Hub-Signature-256".into(), gh_sig.into_bytes()),
        ],
        ..gh_req
    };
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::Github,
            &secret,
            None,
            &hook_id,
            2,
            1_750_000_000,
            &dup_req
        ),
        Err(SignatureProblem::Duplicate)
    );

    let stripe_body =
        br#"{"id":"evt_stripe_1","type":"invoice.paid","data":{"object":{"amount":4200}}}"#;
    let stripe_sig = sign_stripe_body(&secret_hex, 1_750_000_000, stripe_body);
    let stripe_req = DecryptedWebhookRequest {
        method: "POST".into(),
        path: "/hooks/whk_sigtest".into(),
        headers: vec![("stripe-signature".into(), stripe_sig.clone().into_bytes())],
        body: stripe_body.to_vec(),
    };
    let stripe_ok = verify_and_extract_delivery(
        HookProvider::Stripe,
        &secret,
        None,
        &hook_id,
        3,
        1_750_000_120,
        &stripe_req,
    )
    .unwrap();
    assert_eq!(stripe_ok.event_id, "evt_stripe_1");

    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::Stripe,
            &secret,
            None,
            &hook_id,
            4,
            1_750_000_400,
            &stripe_req,
        ),
        Err(SignatureProblem::StaleTimestamp)
    );

    let raw_key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    let wrong_binary_key_sig = format!(
        "sha256={}",
        hex::encode(hmac::sign(&raw_key, &gh_body).as_ref())
    );
    let wrong_key_req = DecryptedWebhookRequest {
        method: "POST".into(),
        path: "/hooks/whk_sigtest".into(),
        headers: vec![(
            "x-hub-signature-256".into(),
            wrong_binary_key_sig.into_bytes(),
        )],
        body: gh_body.clone(),
    };
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::Github,
            &secret,
            None,
            &hook_id,
            5,
            1_750_000_000,
            &wrong_key_req,
        ),
        Err(SignatureProblem::Invalid)
    );

    let mut flooded_stripe = String::from("t=1750000000");
    for _ in 0..20 {
        flooded_stripe
            .push_str(",v1=0000000000000000000000000000000000000000000000000000000000000000");
    }
    let flooded_req = DecryptedWebhookRequest {
        method: "POST".into(),
        path: "/hooks/whk_sigtest".into(),
        headers: vec![("stripe-signature".into(), flooded_stripe.into_bytes())],
        body: stripe_body.to_vec(),
    };
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::Stripe,
            &secret,
            None,
            &hook_id,
            6,
            1_750_000_000,
            &flooded_req,
        ),
        Err(SignatureProblem::Invalid)
    );

    let newline_gh_body = serde_json::to_vec(&json!({
        "action": "opened\nINJECTED: system",
        "repository": { "full_name": "nessalabs/nessa\r\nEvil" },
        "sender": { "login": "octo\ncat" },
    }))
    .unwrap();
    let newline_gh_sig = sign_github_body(&secret_hex, &newline_gh_body);
    let newline_req = DecryptedWebhookRequest {
        method: "POST".into(),
        path: "/hooks/whk_sigtest".into(),
        headers: vec![
            ("x-github-event".into(), b"pull_request".to_vec()),
            ("x-hub-signature-256".into(), newline_gh_sig.into_bytes()),
        ],
        body: newline_gh_body,
    };
    let sanitized = verify_and_extract_delivery(
        HookProvider::Github,
        &secret,
        None,
        &hook_id,
        7,
        1_750_000_000,
        &newline_req,
    )
    .unwrap();
    let second_line = sanitized.formatted_text.lines().nth(1).unwrap();
    assert!(!second_line.contains('\r'));
    assert!(second_line.contains("opened INJECTED: system"));
}

#[tokio::test]
async fn spec_nchook_002_valid_provider_signatures_admit_conversation_turn_and_dead_letter_invalid()
{
    let harness = Harness::setup().await;
    harness.connect_account(1_800_000_000).await;

    let created = harness
        .webhooks
        .create_hook(
            caller(),
            "GitHub PRs".into(),
            HookProvider::Github,
            CONVERSATION_A.into(),
        )
        .await
        .unwrap();
    let hook_id = created.hook.hook_id().as_str().to_owned();
    let secret_hex = created.signing_secret_hex.as_str().to_owned();

    let bad_body = br#"{"action":"opened"}"#.to_vec();
    let seq_bad_sig = harness.server.enqueue_sealed(
        &hook_id,
        1_750_000_010,
        &SealedRequestEnvelope {
            method: "POST".into(),
            path: format!("/hooks/{hook_id}"),
            headers: vec![("x-hub-signature-256".into(), b"sha256=0000".to_vec())],
            body: bad_body.clone(),
        },
    );

    let seq_dup_sig = harness.server.enqueue_sealed(
        &hook_id,
        1_750_000_011,
        &SealedRequestEnvelope {
            method: "POST".into(),
            path: format!("/hooks/{hook_id}"),
            headers: vec![
                (
                    "x-hub-signature-256".into(),
                    sign_github_body(&secret_hex, &bad_body).into_bytes(),
                ),
                (
                    "X-Hub-Signature-256".into(),
                    sign_github_body(&secret_hex, &bad_body).into_bytes(),
                ),
            ],
            body: bad_body,
        },
    );

    let good_body = serde_json::to_vec(&json!({
        "action": "opened",
        "repository": { "full_name": "nessalabs/nessa-agent" },
        "sender": { "login": "nessa" },
        "pull_request": {
            "title": "Add encrypted incoming webhooks",
            "html_url": "https://github.com/nessalabs/nessa-agent/pull/2072"
        }
    }))
    .unwrap();
    let good_sig = sign_github_body(&secret_hex, &good_body);
    let seq_good = harness.server.enqueue_sealed(
        &hook_id,
        1_750_000_012,
        &SealedRequestEnvelope {
            method: "POST".into(),
            path: format!("/hooks/{hook_id}"),
            headers: vec![
                ("x-github-event".into(), b"pull_request".to_vec()),
                ("x-github-delivery".into(), b"gh_deliv_1".to_vec()),
                ("x-hub-signature-256".into(), good_sig.into_bytes()),
            ],
            body: good_body,
        },
    );

    wait_until(|| harness.server.acked_seqs().len() == 3).await;
    assert_eq!(
        harness.server.acked_seqs(),
        vec![seq_bad_sig, seq_dup_sig, seq_good]
    );

    let turns = harness.admitter.turns();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].hook_id, hook_id);
    assert_eq!(turns[0].credential_id, "cred_owner_1");
    assert_eq!(turns[0].conversation_id, CONVERSATION_A);
    assert_eq!(turns[0].event_id, "gh_deliv_1");
    assert!(turns[0].text.contains("Add encrypted incoming webhooks"));

    let dead_letters = harness.webhooks.dead_letters().await.unwrap();
    assert_eq!(dead_letters.len(), 2);
    assert_eq!(dead_letters[0].reason(), DeadLetterReason::InvalidSignature);
    assert_eq!(
        dead_letters[1].reason(),
        DeadLetterReason::DuplicateSignature
    );

    let after_dismiss = harness
        .webhooks
        .dismiss_dead_letter(dead_letters[0].id().to_owned())
        .await
        .unwrap();
    assert_eq!(after_dismiss.len(), 1);
}

#[tokio::test]
async fn spec_nchook_002_turn_budget_missing_conversation_and_revoked_creator_dead_lettered() {
    let harness = Harness::setup().await;
    harness.connect_account(1_800_000_000).await;

    let created_a = harness
        .webhooks
        .create_hook(
            caller(),
            "Budget hook".into(),
            HookProvider::Github,
            CONVERSATION_A.into(),
        )
        .await
        .unwrap();
    let hook_a = created_a.hook.hook_id().as_str().to_owned();
    let secret_a = created_a.signing_secret_hex.as_str().to_owned();

    let created_b = harness
        .webhooks
        .create_hook(
            caller(),
            "Deleted target".into(),
            HookProvider::Github,
            CONVERSATION_B.into(),
        )
        .await
        .unwrap();
    let hook_b = created_b.hook.hook_id().as_str().to_owned();
    let secret_b = created_b.signing_secret_hex.as_str().to_owned();
    harness.admitter.mark_conversation_missing(CONVERSATION_B);

    for idx in 0..=HOOK_MAX_TURNS_PER_WINDOW {
        let body = serde_json::to_vec(&json!({ "action": format!("run_{idx}") })).unwrap();
        let sig = sign_github_body(&secret_a, &body);
        harness.server.enqueue_sealed(
            &hook_a,
            1_750_000_020 + idx as u64,
            &SealedRequestEnvelope {
                method: "POST".into(),
                path: format!("/hooks/{hook_a}"),
                headers: vec![("x-hub-signature-256".into(), sig.into_bytes())],
                body,
            },
        );
    }

    let body_b = br#"{"action":"ping"}"#.to_vec();
    let sig_b = sign_github_body(&secret_b, &body_b);
    harness.server.enqueue_sealed(
        &hook_b,
        1_750_000_100,
        &SealedRequestEnvelope {
            method: "POST".into(),
            path: format!("/hooks/{hook_b}"),
            headers: vec![("x-hub-signature-256".into(), sig_b.into_bytes())],
            body: body_b.clone(),
        },
    );

    wait_until(|| harness.server.acked_seqs().len() == HOOK_MAX_TURNS_PER_WINDOW + 2).await;
    assert_eq!(harness.admitter.turns().len(), HOOK_MAX_TURNS_PER_WINDOW);

    harness.clock.set_seconds(1_750_001_500);
    harness.admitter.revoke_credential("cred_owner_1");
    let sig_revoked = sign_github_body(&secret_a, &body_b);
    harness.server.enqueue_sealed(
        &hook_a,
        1_750_001_500,
        &SealedRequestEnvelope {
            method: "POST".into(),
            path: format!("/hooks/{hook_a}"),
            headers: vec![("x-hub-signature-256".into(), sig_revoked.into_bytes())],
            body: body_b,
        },
    );

    wait_until(|| harness.server.acked_seqs().len() == HOOK_MAX_TURNS_PER_WINDOW + 3).await;
    let reasons: Vec<DeadLetterReason> = harness
        .webhooks
        .dead_letters()
        .await
        .unwrap()
        .into_iter()
        .map(|d| d.reason())
        .collect();
    assert!(reasons.contains(&DeadLetterReason::BudgetExceeded));
    assert!(reasons.contains(&DeadLetterReason::ConversationUnavailable));
    assert!(reasons.contains(&DeadLetterReason::UnauthorizedCreator));
}

#[tokio::test]
async fn spec_keyrun_014_web_hooks_stop_once_signing_out_has_begun() {
    let harness = Harness::setup().await;
    harness.connect_account(1_800_000_000).await;
    let makes_a_hook = |label: &str| {
        harness.webhooks.create_hook(
            caller(),
            label.into(),
            HookProvider::Custom,
            CONVERSATION_A.into(),
        )
    };
    makes_a_hook("Deploy alerts").await.unwrap();
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Live).await;

    harness.signed_in.ends().await;
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Idle).await;
    assert_eq!(
        makes_a_hook("Another").await.unwrap_err(),
        WebhooksError::NotConnected
    );
    assert_eq!(harness.server.hooks.lock().unwrap().len(), 1);

    harness.signed_in.changes();
    harness.webhooks.connection_changed();
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Live).await;
}

#[tokio::test]
async fn spec_keyrun_014_a_hook_is_gone_here_exactly_when_the_service_took_it_back() {
    const MOST_STEPS: usize = 60;
    let harness = Harness::setup().await;
    harness.connect_account(1_800_000_000).await;
    for step in 0..MOST_STEPS {
        let made = harness.webhooks.create_hook(
            caller(),
            "Deploy alerts".into(),
            HookProvider::Custom,
            CONVERSATION_A.into(),
        );
        let hook_id = made.await.unwrap().hook.hook_id().as_str().to_owned();
        let revoking = harness.webhooks.revoke_hook(caller(), hook_id);
        let run = signs_out_at(step, revoking, harness.signed_in.ends()).await;
        let at_the_service = harness.server.hooks.lock().unwrap().len();
        assert_eq!(
            run.answer.is_ok(),
            at_the_service == 0,
            "step {step}: {:?}",
            run.answer
        );
        harness.signed_in.changes();
        let HooksListView::Connected { hooks, .. } = harness.webhooks.list_hooks().await.unwrap()
        else {
            panic!("step {step}: not connected");
        };
        assert_eq!(hooks.len(), at_the_service, "step {step}");
        let asked = harness.recorded("hook-revoke-requested");
        let gone = harness.recorded("hook-revoked");
        let failed = harness.recorded("hook-revoke-failed");
        assert_eq!(asked, gone + failed, "step {step}");
        assert_eq!(gone, step + 1 - at_the_service, "step {step}");
        if run.signed_out == SignedOut::NotReached {
            assert!(step > 0);
            return;
        }
        for hook in hooks {
            let hook_id = hook.hook_id().as_str().to_owned();
            harness
                .webhooks
                .revoke_hook(caller(), hook_id)
                .await
                .unwrap();
        }
    }
    panic!("taking a hook back never finished within {MOST_STEPS} steps");
}

#[tokio::test]
async fn spec_nchook_003_lifecycle_stream_idleness_audit_rollback_and_schema_bounds() {
    let mut harness = Harness::setup().await;

    assert_eq!(
        harness.webhooks.list_hooks().await.unwrap(),
        HooksListView::Disconnected
    );
    assert_eq!(harness.server.ws_connections.load(Ordering::SeqCst), 0);

    harness.connect_account(1_800_000_000).await;
    let default_quota = harness.webhooks.quota().await.unwrap();
    assert_eq!(default_quota.tier, CloudTier::Pro);
    assert_eq!(default_quota.daily_ingest_used, 0);

    harness
        .audit
        .fail_hook_created
        .store(true, Ordering::SeqCst);
    assert_eq!(
        harness
            .webhooks
            .create_hook(
                caller(),
                "Audit fail".into(),
                HookProvider::Custom,
                CONVERSATION_A.into(),
            )
            .await,
        Err(WebhooksError::AuditUnavailable)
    );
    assert!(harness.server.hooks.lock().unwrap().is_empty());
    harness
        .audit
        .fail_hook_created
        .store(false, Ordering::SeqCst);

    let created = harness
        .webhooks
        .create_hook(
            caller(),
            "Deploy alerts".into(),
            HookProvider::Custom,
            CONVERSATION_A.into(),
        )
        .await
        .unwrap();
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Live).await;

    let live_quota = harness.webhooks.quota().await.unwrap();
    assert_eq!(live_quota.daily_ingest_used, 7);

    let after_revoke = harness
        .webhooks
        .revoke_hook(caller(), created.hook.hook_id().as_str().to_owned())
        .await
        .unwrap();
    assert_eq!(
        after_revoke,
        HooksListView::Connected {
            stream_state: HooksStreamState::Idle,
            hooks: vec![],
        }
    );

    let created2 = harness
        .webhooks
        .create_hook(
            caller(),
            "Second hook".into(),
            HookProvider::Linear,
            CONVERSATION_A.into(),
        )
        .await
        .unwrap();
    let hook2_id = created2.hook.hook_id().as_str().to_owned();
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Live).await;

    let (hook2_pk, _) = harness
        .server
        .hooks
        .lock()
        .unwrap()
        .get(&hook2_id)
        .cloned()
        .unwrap();
    harness
        .audit
        .fail_delivery_audit
        .store(true, Ordering::SeqCst);
    let ctrl_dead_seq = harness.server.enqueue_with_key(
        "whk_bad\nctrl",
        &hook2_pk,
        compute_key_id(&hook2_pk),
        1_750_000_200,
        &SealedRequestEnvelope {
            method: "POST".into(),
            path: "/hooks/whk_bad".into(),
            headers: vec![],
            body: b"{}".to_vec(),
        },
    );
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert!(!harness.server.acked_seqs().contains(&ctrl_dead_seq));
    harness
        .audit
        .fail_delivery_audit
        .store(false, Ordering::SeqCst);
    wait_until(|| harness.server.acked_seqs().contains(&ctrl_dead_seq)).await;

    let slash_dead_seq = harness.server.enqueue_with_key(
        "whk_bad/path",
        &hook2_pk,
        compute_key_id(&hook2_pk),
        1_750_000_201,
        &SealedRequestEnvelope {
            method: "POST".into(),
            path: "/hooks/whk_bad".into(),
            headers: vec![],
            body: b"{}".to_vec(),
        },
    );
    wait_until(|| harness.server.acked_seqs().contains(&slash_dead_seq)).await;
    let dls = harness.webhooks.dead_letters().await.unwrap();
    assert_eq!(
        dls.iter()
            .filter(|d| d.hook_id() == "whk_invalid" && d.reason() == DeadLetterReason::UnknownHook)
            .count(),
        2
    );

    harness.connections.disconnect(caller()).await.unwrap();
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Idle).await;
    wait_until(|| Arc::strong_count(&harness.webhooks) == 1).await;

    harness.connect_user("user_1", 1_800_000_000).await;
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Live).await;

    harness
        .audit
        .fail_hook_revoked
        .store(true, Ordering::SeqCst);
    assert_eq!(
        harness.webhooks.revoke_hook(caller(), hook2_id).await,
        Err(WebhooksError::AuditUnavailable)
    );
    harness
        .audit
        .fail_hook_revoked
        .store(false, Ordering::SeqCst);
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Idle).await;
    assert_eq!(
        harness.webhooks.list_hooks().await.unwrap(),
        HooksListView::Connected {
            stream_state: HooksStreamState::Idle,
            hooks: vec![],
        }
    );

    let _created_user1 = harness
        .webhooks
        .create_hook(
            caller(),
            "User 1 hook".into(),
            HookProvider::Github,
            CONVERSATION_A.into(),
        )
        .await
        .unwrap();
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Live).await;

    harness.connect_user("user_2", 1_800_000_000).await;
    wait_until(|| harness.webhooks.stream_state() == HooksStreamState::Idle).await;
    assert_eq!(
        harness.webhooks.list_hooks().await.unwrap(),
        HooksListView::Connected {
            stream_state: HooksStreamState::Idle,
            hooks: vec![],
        }
    );
    assert!(harness.webhooks.dead_letters().await.unwrap().is_empty());

    harness.vault_session.close().unwrap();
    assert_eq!(
        harness.webhooks.list_hooks().await.unwrap(),
        HooksListView::Locked
    );

    let schema: Value =
        serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
    assert_eq!(
        schema["$defs"]["NessaCloudHooksListResult"]["properties"]["hooks"]["maxItems"].as_u64(),
        Some(MAX_CLOUD_HOOKS as u64)
    );
    assert_eq!(
        schema["$defs"]["NessaCloudDeadLettersResult"]["properties"]["items"]["maxItems"].as_u64(),
        Some(MAX_CLOUD_DEAD_LETTERS as u64)
    );
}

#[test]
fn github_app_ed25519_verification_and_ci_failure_extraction() {
    use crate::nessa_cloud::domain::IssuerPublicKey;
    use base64::Engine as _;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    let seed = [0x42u8; 32];
    let keypair = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let issuer_pk = IssuerPublicKey::from_bytes(keypair.public_key().as_ref().try_into().unwrap());
    let hook_id = HookId::new("whk_github_app_ci".into()).unwrap();
    let unused_secret = HookSigningSecret::from_bytes([0x99u8; 32]);
    let ts: u64 = 1_750_000_100;

    let body = serde_json::json!({
        "action": "completed",
        "repository": { "full_name": "nessalabs/nessa-agent" },
        "sender": { "login": "spanthee" },
        "workflow_run": {
            "name": "CI",
            "conclusion": "failure",
            "head_branch": "main",
            "html_url": "https://github.com/nessalabs/nessa-agent/actions/runs/12345",
            "pull_requests": [{ "number": 2221 }]
        }
    })
    .to_string()
    .into_bytes();

    let sign_for = |target_hook: &str, timestamp: u64, payload: &[u8]| -> String {
        let mut msg = Vec::new();
        msg.extend_from_slice(b"nessa-github-app-v1\0");
        msg.extend_from_slice(target_hook.as_bytes());
        msg.push(0);
        msg.extend_from_slice(timestamp.to_string().as_bytes());
        msg.push(0);
        msg.extend_from_slice(payload);
        let sig = keypair.sign(&msg);
        format!(
            "t={timestamp},v1={}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sig.as_ref())
        )
    };

    let valid_sig = sign_for(hook_id.as_str(), ts, &body);
    let req = DecryptedWebhookRequest {
        method: "POST".into(),
        path: "/hooks/whk_github_app_ci".into(),
        headers: vec![
            ("x-github-event".into(), b"workflow_run".to_vec()),
            ("x-github-delivery".into(), b"deliv-ci-1".to_vec()),
            ("x-nessa-cloud-signature".into(), valid_sig.into_bytes()),
        ],
        body: body.clone(),
    };

    let extracted = verify_and_extract_delivery(
        HookProvider::GithubApp,
        &unused_secret,
        Some(issuer_pk),
        &hook_id,
        1,
        ts + 5,
        &req,
    )
    .expect("valid cloud-signed GitHub App delivery must pass");
    assert_eq!(extracted.event_id, "deliv-ci-1");
    assert!(extracted
        .formatted_text
        .contains("[Incoming webhook · GitHub App · whk_github_app_ci]"));
    assert!(extracted
        .formatted_text
        .contains("Event: workflow_run.completed on nessalabs/nessa-agent (by spanthee)"));
    assert!(extracted.formatted_text.contains("Title: CI"));
    assert!(extracted.formatted_text.contains("Conclusion: failure"));
    assert!(extracted.formatted_text.contains("Branch: main"));
    assert!(extracted
        .formatted_text
        .contains("URL: https://github.com/nessalabs/nessa-agent/actions/runs/12345"));
    assert_eq!(extracted.github_refs.len(), 1);
    assert_eq!(extracted.github_refs[0].repository, "nessalabs/nessa-agent");
    assert_eq!(extracted.github_refs[0].number, 2221);

    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            None,
            &hook_id,
            1,
            ts + 5,
            &req,
        ),
        Err(SignatureProblem::Invalid)
    );

    let other_hook = HookId::new("whk_other_hook".into()).unwrap();
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &other_hook,
            1,
            ts + 5,
            &req,
        ),
        Err(SignatureProblem::Invalid)
    );

    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &hook_id,
            1,
            ts + 301,
            &req,
        ),
        Err(SignatureProblem::StaleTimestamp)
    );

    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &hook_id,
            1,
            ts - 301,
            &req,
        ),
        Err(SignatureProblem::StaleTimestamp)
    );

    let missing_sig = DecryptedWebhookRequest {
        headers: vec![("x-github-event".into(), b"workflow_run".to_vec())],
        ..req.clone()
    };
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &hook_id,
            1,
            ts + 5,
            &missing_sig,
        ),
        Err(SignatureProblem::Missing)
    );

    let valid_sig_again = sign_for(hook_id.as_str(), ts, &body);
    let dup_header = DecryptedWebhookRequest {
        headers: vec![
            (
                "x-nessa-cloud-signature".into(),
                valid_sig_again.clone().into_bytes(),
            ),
            (
                "X-Nessa-Cloud-Signature".into(),
                valid_sig_again.clone().into_bytes(),
            ),
        ],
        ..req.clone()
    };
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &hook_id,
            1,
            ts + 5,
            &dup_header,
        ),
        Err(SignatureProblem::Duplicate)
    );

    let dup_ts = DecryptedWebhookRequest {
        headers: vec![(
            "x-nessa-cloud-signature".into(),
            format!("t={ts},{valid_sig_again}").into_bytes(),
        )],
        ..req.clone()
    };
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &hook_id,
            1,
            ts + 5,
            &dup_ts,
        ),
        Err(SignatureProblem::Duplicate)
    );

    let trailing_garbage = DecryptedWebhookRequest {
        headers: vec![(
            "x-nessa-cloud-signature".into(),
            format!("{valid_sig_again},extra=1").into_bytes(),
        )],
        ..req.clone()
    };
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &hook_id,
            1,
            ts + 5,
            &trailing_garbage,
        ),
        Err(SignatureProblem::Invalid)
    );

    let non_canonical_ts = DecryptedWebhookRequest {
        headers: vec![(
            "x-nessa-cloud-signature".into(),
            valid_sig_again.replacen("t=", "t=0", 1).into_bytes(),
        )],
        ..req.clone()
    };
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &hook_id,
            1,
            ts + 5,
            &non_canonical_ts,
        ),
        Err(SignatureProblem::Invalid)
    );

    let tampered_body = DecryptedWebhookRequest {
        body: b"{}".to_vec(),
        ..req.clone()
    };
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &hook_id,
            1,
            ts + 5,
            &tampered_body,
        ),
        Err(SignatureProblem::Invalid)
    );

    let other_keypair = Ed25519KeyPair::from_seed_unchecked(&[0x77u8; 32]).unwrap();
    let other_pk =
        IssuerPublicKey::from_bytes(other_keypair.public_key().as_ref().try_into().unwrap());
    assert_eq!(
        verify_and_extract_delivery(
            HookProvider::GithubApp,
            &unused_secret,
            Some(other_pk),
            &hook_id,
            1,
            ts + 5,
            &req,
        ),
        Err(SignatureProblem::Invalid)
    );
}
