use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex as StdMutex,
};
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use nessa_account_key::application::SignIns;
use nessa_auth::application::ports::Clock;
use nessa_cloud_sealing::{from_text_32, lock_sign_in, SignInLock};
use nessa_vault::{
    application::{Caller as VaultCaller, Clock as VaultClock, ObservationClock, Vault},
    domain::Passphrase,
    infrastructure::{EncryptedFileVault, FileAudit, OsEntropy},
};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};

use crate::nessa_cloud::{
    application::{
        AuditUnavailable, BundleProblem, CloudAccess, CloudAudit, CloudAuditEvent,
        CloudAuditRecord, CloudCallbackListener, CloudCallbackPage, CloudCallbackQuery,
        CloudCaller, CloudConnectionStore, CloudConnectionWatcher, CloudDeparture, CloudEndCause,
        CloudError, CloudSignInView, CloudSignIns, CloudStatusView, CloudTokenVerifier,
        NessaCloudConnections, PendingCloudCallback, StoreError,
    },
    domain::{
        AdmissionToken, CloudAccount, CloudProblem, CloudTier, ConnectEnd, GatewayPublicKey,
        IssuerPublicKey, SignInProvider, VerifiedCloudConnection, MAX_EMAIL_BYTES,
        MAX_EXPIRES_AT_SECONDS, MAX_USERNAME_BYTES, MAX_USER_ID_BYTES, MIN_EXPIRES_AT_SECONDS,
    },
    infrastructure::{
        parse_callback_query, parse_get_target, CloudGatewayIdentity, ConfiguredCloudEndpoint,
        DurableNessaCloudAudit, Ed25519CloudTokenVerifier, LoopbackCloudCallbacks,
        NessaCloudConfig, NessaCloudVaultAccess, VaultCloudConnectionStore,
    },
    publish::SystemRandomness,
};

struct FixedClock(AtomicU64);

impl FixedClock {
    fn new(unix_ms: u64) -> Self {
        Self(AtomicU64::new(unix_ms))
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

struct FakeAccess(AtomicU64);

impl FakeAccess {
    fn unlocked(generation: u64) -> Self {
        Self(AtomicU64::new(generation))
    }

    fn lock(&self) {
        self.0.store(0, Ordering::SeqCst);
    }

    fn set_generation(&self, generation: u64) {
        self.0.store(generation, Ordering::SeqCst);
    }
}

impl CloudAccess for FakeAccess {
    fn generation(&self) -> Option<u64> {
        let current = self.0.load(Ordering::SeqCst);
        (current != 0).then_some(current)
    }
}

struct MemoryStore {
    entries: StdMutex<HashMap<u64, VerifiedCloudConnection>>,
    fail_saves: AtomicBool,
    fail_deletes: AtomicBool,
    lock_loads: AtomicBool,
    lock_saves: AtomicBool,
    lock_deletes: AtomicBool,
}

impl MemoryStore {
    fn new() -> Self {
        Self {
            entries: StdMutex::new(HashMap::new()),
            fail_saves: AtomicBool::new(false),
            fail_deletes: AtomicBool::new(false),
            lock_loads: AtomicBool::new(false),
            lock_saves: AtomicBool::new(false),
            lock_deletes: AtomicBool::new(false),
        }
    }
}

#[async_trait]
impl CloudConnectionStore for MemoryStore {
    async fn load(&self, generation: u64) -> Result<Option<VerifiedCloudConnection>, StoreError> {
        if self.lock_loads.load(Ordering::SeqCst) {
            return Err(StoreError::Locked);
        }
        Ok(self.entries.lock().unwrap().get(&generation).cloned())
    }

    async fn save(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
    ) -> Result<(), StoreError> {
        if self.lock_saves.load(Ordering::SeqCst) {
            return Err(StoreError::Locked);
        }
        if self.fail_saves.load(Ordering::SeqCst) {
            return Err(StoreError::Unavailable);
        }
        self.entries
            .lock()
            .unwrap()
            .insert(generation, connection.clone());
        Ok(())
    }

    async fn delete(&self, generation: u64) -> Result<(), StoreError> {
        if self.lock_deletes.load(Ordering::SeqCst) {
            return Err(StoreError::Locked);
        }
        if self.fail_deletes.load(Ordering::SeqCst) {
            return Err(StoreError::Unavailable);
        }
        self.entries.lock().unwrap().remove(&generation);
        Ok(())
    }
}

struct RecordingAudit {
    records: StdMutex<Vec<CloudAuditRecord>>,
    fail_on_connected: AtomicBool,
    fail_on_cancelled: AtomicBool,
    lock_access_on_cancelled: StdMutex<Option<Arc<FakeAccess>>>,
    fail_all: AtomicBool,
}

impl RecordingAudit {
    fn new() -> Self {
        Self {
            records: StdMutex::new(Vec::new()),
            fail_on_connected: AtomicBool::new(false),
            fail_on_cancelled: AtomicBool::new(false),
            lock_access_on_cancelled: StdMutex::new(None),
            fail_all: AtomicBool::new(false),
        }
    }

    fn snapshot(&self) -> Vec<CloudAuditRecord> {
        self.records.lock().unwrap().clone()
    }
}

#[async_trait]
impl CloudAudit for RecordingAudit {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        if self.fail_all.load(Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        if matches!(record.event, CloudAuditEvent::ConnectCancelled { .. }) {
            if self.fail_on_cancelled.load(Ordering::SeqCst) {
                return Err(AuditUnavailable);
            }
            if let Some(access) = self.lock_access_on_cancelled.lock().unwrap().clone() {
                access.lock();
            }
        }
        if self.fail_on_connected.load(Ordering::SeqCst)
            && matches!(record.event, CloudAuditEvent::Connected { .. })
        {
            return Err(AuditUnavailable);
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

type CallbackArrival = (CloudCallbackQuery, oneshot::Sender<CloudCallbackPage>);

struct ChannelCallbacks {
    senders: StdMutex<Vec<mpsc::Sender<CallbackArrival>>>,
}

impl ChannelCallbacks {
    fn new() -> Self {
        Self {
            senders: StdMutex::new(Vec::new()),
        }
    }

    fn latest_sender(&self) -> mpsc::Sender<CallbackArrival> {
        self.senders
            .lock()
            .unwrap()
            .last()
            .expect("callback listener opened")
            .clone()
    }
}

struct ChannelPending {
    rx: mpsc::Receiver<CallbackArrival>,
}

#[async_trait]
impl CloudCallbackListener for ChannelCallbacks {
    async fn open(&self) -> std::io::Result<Box<dyn PendingCloudCallback>> {
        let (tx, rx) = mpsc::channel(4);
        self.senders.lock().unwrap().push(tx);
        Ok(Box::new(ChannelPending { rx }))
    }
}

#[async_trait]
impl PendingCloudCallback for ChannelPending {
    fn redirect_uri(&self) -> String {
        "http://localhost:45123/nessa-cloud/callback".into()
    }

    async fn arrived(
        &mut self,
    ) -> Option<(CloudCallbackQuery, oneshot::Sender<CloudCallbackPage>)> {
        self.rx.recv().await
    }
}

fn sample_caller(id: &str) -> CloudCaller {
    CloudCaller {
        organization_id: "org_local".into(),
        principal_id: format!("principal_{id}"),
        credential_id: format!("cred_{id}"),
    }
}

fn issuer_pair() -> (Ed25519KeyPair, IssuerPublicKey) {
    let seed = [0x42u8; 32];
    let pair = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let mut pk = [0u8; 32];
    pk.copy_from_slice(pair.public_key().as_ref());
    (pair, IssuerPublicKey::from_bytes(pk))
}

fn test_config(issuer_pk: IssuerPublicKey) -> NessaCloudConfig {
    let issuer_hex = hex::encode(issuer_pk.as_bytes());
    let raw = json!({
        "webUrl": "https://cloud.nessalabs.ai",
        "hooksUrl": "https://eu1.hooks.nessalabs.ai",
        "devicesUrl": "https://devices.nessa.page",
        "pagesUrl": "https://nessa.page",
        "issuerPublicKey": issuer_hex,
    });
    NessaCloudConfig::parse(raw.to_string().as_bytes()).unwrap()
}

fn mint_signed_bundle(
    issuer: &Ed25519KeyPair,
    gateway: GatewayPublicKey,
    user_id: &str,
    tier: &str,
    exp: u64,
    outer_override: Option<Value>,
) -> Vec<u8> {
    let claims = json!({
        "user_id": user_id,
        "gateway_key": gateway.to_hex(),
        "tier": tier,
        "max_gateways": 500,
        "limits": {
            "max_body_bytes": 262_144,
            "max_header_bytes": 8_192,
            "burst_per_min_per_hook": 60,
            "daily_ingest_events": 1_000,
            "daily_egress_bytes": 52_428_800,
            "max_hooks_per_gateway": 10,
            "max_gateways_per_user": 500,
            "max_queued_events": 250,
            "max_queued_bytes": 10_485_760,
            "delivery_ttl_secs": 172_800
        },
        "iat": 1_700_000_000u64,
        "exp": exp,
    });
    let payload_bytes = serde_json::to_vec(&claims).unwrap();
    let mut message = b"nessa-hooks-admission-v1\0".to_vec();
    message.extend_from_slice(&payload_bytes);
    let signature = issuer.sign(&message);
    let token = format!(
        "{}.{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&payload_bytes),
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(signature.as_ref()),
    );
    let mut outer = outer_override.unwrap_or_else(|| {
        json!({
            "userId": user_id,
            "username": "nessa-dev",
            "email": "dev@nessalabs.ai",
            "tier": tier,
            "expiresAt": exp,
            "hooksUrl": "https://eu1.hooks.nessalabs.ai",
            "relayUrl": "relay.nessalabs.ai:443",
            "hooksAdmissionToken": token,
        })
    });
    if outer.get("accountToken").is_none() {
        outer["accountToken"] = json!(account_token(
            issuer,
            json!({
                "kind": "account",
                "account": user_id,
                "device": gateway.device_id(),
                "issuedAtMs": 1_750_000_000_000u64,
                "expiresAtMs": 1_750_086_400_000u64,
            }),
        ));
    }
    let mut outer_obj = outer;
    if let Some(map) = outer_obj.as_object_mut() {
        map.entry("hooksAdmissionToken")
            .or_insert_with(|| Value::String(token));
    }
    serde_json::to_vec(&outer_obj).unwrap()
}

fn asked_in(url_text: &str, asked: &str) -> String {
    url::Url::parse(url_text)
        .unwrap()
        .query_pairs()
        .find(|(name, _)| name == asked)
        .map(|(_, value)| value.into_owned())
        .unwrap()
}

fn state_from_enroll_url(url_text: &str) -> String {
    asked_in(url_text, "state")
}

fn locked_for(url: &str, answer: &[u8]) -> String {
    let lock = SignInLock {
        device: &asked_in(url, "device"),
        state: &asked_in(url, "state"),
    };
    let sealing = from_text_32(&asked_in(url, "sealing")).unwrap();
    lock_sign_in(&SystemRandomness, answer, lock, &sealing).unwrap()
}

#[test]
fn spec_ncloud_001_valid_bundle_verified() {
    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let verifier = Ed25519CloudTokenVerifier::from_config(&config);
    let gateway = GatewayPublicKey::from_bytes([0x11; 32]);

    let bundle = mint_signed_bundle(&issuer, gateway, "user_2abc", "pro", 1_800_000_000, None);
    let verified = verifier
        .verify_callback_bundle(&bundle, gateway, 1_750_000_000)
        .expect("signed bundle verifies");

    assert_eq!(verified.account().user_id(), "user_2abc");
    assert_eq!(verified.account().username(), Some("nessa-dev"));
    assert_eq!(verified.account().email(), Some("dev@nessalabs.ai"));
    assert_eq!(verified.account().tier(), CloudTier::Pro);
    assert_eq!(verified.account().expires_at_seconds(), 1_800_000_000);
    assert_eq!(verified.gateway_key(), gateway);
    assert_eq!(verified.hooks_url(), "https://eu1.hooks.nessalabs.ai");
    assert!(!format!("{verified:?}").contains(verified.admission_token().as_str()));
}

#[test]
fn spec_ncloud_001_forged_or_mismatched_bundle_rejected() {
    let (issuer, issuer_pk) = issuer_pair();
    let (rogue_issuer, _) = {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[0x99; 32]).unwrap();
        let mut pk = [0u8; 32];
        pk.copy_from_slice(pair.public_key().as_ref());
        (pair, IssuerPublicKey::from_bytes(pk))
    };
    let config = test_config(issuer_pk);
    let verifier = Ed25519CloudTokenVerifier::from_config(&config);
    let gateway = GatewayPublicKey::from_bytes([0x11; 32]);
    let other_gateway = GatewayPublicKey::from_bytes([0x22; 32]);

    let rogue_bundle = mint_signed_bundle(
        &rogue_issuer,
        gateway,
        "user_1",
        "free",
        1_800_000_000,
        None,
    );
    assert_eq!(
        verifier.verify_callback_bundle(&rogue_bundle, gateway, 1_750_000_000),
        Err(BundleProblem::Signature)
    );

    let wrong_gateway_bundle = mint_signed_bundle(
        &issuer,
        other_gateway,
        "user_1",
        "free",
        1_800_000_000,
        None,
    );
    assert_eq!(
        verifier.verify_callback_bundle(&wrong_gateway_bundle, gateway, 1_750_000_000),
        Err(BundleProblem::GatewayMismatch)
    );

    let expired_bundle =
        mint_signed_bundle(&issuer, gateway, "user_1", "free", 1_750_000_000, None);
    assert_eq!(
        verifier.verify_callback_bundle(&expired_bundle, gateway, 1_750_000_000),
        Err(BundleProblem::Expired)
    );

    let tampered_tier_bundle = mint_signed_bundle(
        &issuer,
        gateway,
        "user_1",
        "free",
        1_800_000_000,
        Some(json!({
            "userId": "user_1",
            "tier": "max",
            "expiresAt": 1_800_000_000u64,
            "hooksUrl": "https://eu1.hooks.nessalabs.ai",
            "relayUrl": "relay.nessalabs.ai:443",
        })),
    );
    assert_eq!(
        verifier.verify_callback_bundle(&tampered_tier_bundle, gateway, 1_750_000_000),
        Err(BundleProblem::ClaimMismatch)
    );

    let tampered_hooks_bundle = mint_signed_bundle(
        &issuer,
        gateway,
        "user_1",
        "free",
        1_800_000_000,
        Some(json!({
            "userId": "user_1",
            "tier": "free",
            "expiresAt": 1_800_000_000u64,
            "hooksUrl": "https://evil.example",
            "relayUrl": "relay.nessalabs.ai:443",
        })),
    );
    assert_eq!(
        verifier.verify_callback_bundle(&tampered_hooks_bundle, gateway, 1_750_000_000),
        Err(BundleProblem::EndpointMismatch)
    );

    for duplicate_raw in [
        r#"{"userId":"user_1","userId":"user_2","tier":"free","expiresAt":1800000000,"hooksUrl":"https://eu1.hooks.nessalabs.ai","relayUrl":"relay.nessalabs.ai:443","hooksAdmissionToken":"a.b"}"#,
        r#"{"userId":"user_2","userId":"user_1","tier":"free","expiresAt":1800000000,"hooksUrl":"https://eu1.hooks.nessalabs.ai","relayUrl":"relay.nessalabs.ai:443","hooksAdmissionToken":"a.b"}"#,
    ] {
        assert_eq!(
            verifier.verify_callback_bundle(duplicate_raw.as_bytes(), gateway, 1_750_000_000),
            Err(BundleProblem::MalformedJson)
        );
    }
}

fn account_token(issuer: &Ed25519KeyPair, claims: Value) -> String {
    nessa_protocol::nessa_cloud::tokens::sign_token(
        &serde_json::to_vec(&claims).unwrap(),
        nessa_protocol::nessa_cloud::tokens::ACCOUNT_CONTEXT,
        |message| issuer.sign(message).as_ref().try_into().unwrap(),
    )
}

fn bundle_with_account_token(issuer: &Ed25519KeyPair, token: &str) -> Vec<u8> {
    mint_signed_bundle(
        issuer,
        GatewayPublicKey::from_bytes([0x11; 32]),
        "user_1",
        "free",
        1_750_100_000,
        Some(json!({
            "userId": "user_1",
            "tier": "free",
            "expiresAt": 1_750_100_000u64,
            "hooksUrl": "https://eu1.hooks.nessalabs.ai",
            "accountToken": token,
        })),
    )
}

#[test]
fn spec_ncloud_004_account_token_is_kept_for_its_account_and_device_only() {
    const NOW_MS: u64 = 1_750_000_000_000;
    let (issuer, issuer_pk) = issuer_pair();
    let verifier = Ed25519CloudTokenVerifier::from_config(&test_config(issuer_pk));
    let gateway = GatewayPublicKey::from_bytes([0x11; 32]);
    let device = gateway.device_id();
    let rogue = Ed25519KeyPair::from_seed_unchecked(&[0x99; 32]).unwrap();
    let claims = |account: &str, device: &str, issued: u64, expires: u64| {
        json!({"kind": "account", "account": account, "device": device,
               "issuedAtMs": issued, "expiresAtMs": expires})
    };
    let good = claims("user_1", &device, NOW_MS, NOW_MS + 1_000);
    let read = |token: &str| {
        verifier.verify_callback_bundle(
            &bundle_with_account_token(&issuer, token),
            gateway,
            NOW_MS / 1000,
        )
    };

    let token = account_token(&issuer, good.clone());
    let connection = read(&token).expect("the token is for this account and device");
    let access = connection.account_access().unwrap();
    assert_eq!(access.token.as_str(), token);
    assert_eq!(
        (access.account.as_str(), access.device),
        ("user_1", device.clone())
    );
    assert!(!format!("{connection:?}").contains(&token));

    let month = 30 * 24 * 3_600_000;
    for (why, token, expected) in [
        (
            "another signer",
            account_token(&rogue, good),
            BundleProblem::Signature,
        ),
        (
            "another account",
            account_token(&issuer, claims("user_2", &device, NOW_MS, NOW_MS + 1)),
            BundleProblem::ClaimMismatch,
        ),
        (
            "another device",
            account_token(&issuer, claims("user_1", "device_0", NOW_MS, NOW_MS + 1)),
            BundleProblem::ClaimMismatch,
        ),
        (
            "ended",
            account_token(&issuer, claims("user_1", &device, NOW_MS - 1, NOW_MS)),
            BundleProblem::Expired,
        ),
        (
            "from the future",
            account_token(
                &issuer,
                claims("user_1", &device, NOW_MS + 60_001, NOW_MS + 60_002),
            ),
            BundleProblem::ClaimMismatch,
        ),
        (
            "too long",
            account_token(
                &issuer,
                claims("user_1", &device, NOW_MS, NOW_MS + month + 1),
            ),
            BundleProblem::ClaimMismatch,
        ),
        (
            "another kind",
            account_token(
                &issuer,
                json!({"kind": "service", "service": "pages",
                       "issuedAtMs": NOW_MS, "expiresAtMs": NOW_MS + 1}),
            ),
            BundleProblem::ClaimMismatch,
        ),
    ] {
        assert_eq!(read(&token), Err(expected), "{why}");
    }
}

#[test]
fn spec_ncloud_004_sign_in_without_an_account_token_is_refused() {
    let (issuer, issuer_pk) = issuer_pair();
    let verifier = Ed25519CloudTokenVerifier::from_config(&test_config(issuer_pk));
    let gateway = GatewayPublicKey::from_bytes([0x11; 32]);
    let outer = json!({
        "userId": "user_1",
        "tier": "free",
        "expiresAt": 1_800_000_000u64,
        "hooksUrl": "https://eu1.hooks.nessalabs.ai",
        "accountToken": null,
    });
    let bundle = mint_signed_bundle(
        &issuer,
        gateway,
        "user_1",
        "free",
        1_800_000_000,
        Some(outer),
    );
    assert_eq!(
        verifier.verify_callback_bundle(&bundle, gateway, 1_750_000_000),
        Err(BundleProblem::MalformedJson)
    );
}

#[test]
fn spec_ncloud_004_sign_in_names_this_device() {
    let (_, issuer_pk) = issuer_pair();
    let gateway = GatewayPublicKey::from_bytes([0x11; 32]);
    let other = GatewayPublicKey::from_bytes([0x12; 32]);
    let device = gateway.device_id();
    assert_ne!(device, other.device_id());
    let hex = device.strip_prefix("device_").unwrap();
    assert!(
        hex.len() == 32
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    );

    let endpoint = ConfiguredCloudEndpoint::new(test_config(issuer_pk), gateway);
    let url = crate::nessa_cloud::application::CloudEndpoint::enroll_url(
        &endpoint,
        "http://localhost:45123/nessa-cloud/callback",
        "state",
        "half",
        None,
    );
    let named = url::Url::parse(&url)
        .unwrap()
        .query_pairs()
        .find(|(name, _)| name == "device")
        .map(|(_, value)| value.into_owned());
    assert_eq!(named, Some(device));
}

#[tokio::test]
async fn spec_ncloud_002_sign_in_saved_and_audited() {
    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let gateway = GatewayPublicKey::from_bytes([0x33; 32]);
    let access = Arc::new(FakeAccess::unlocked(7));
    let store = Arc::new(MemoryStore::new());
    let callbacks = Arc::new(ChannelCallbacks::new());
    let audit = Arc::new(RecordingAudit::new());
    let clock = Arc::new(FixedClock::new(1_750_000_000_000));

    let connections = NessaCloudConnections::new(
        access.clone(),
        store.clone(),
        Arc::new(ConfiguredCloudEndpoint::new(config.clone(), gateway)),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        callbacks.clone(),
        audit.clone(),
        clock,
    );

    let started = connections
        .start_sign_in(sample_caller("alice"), Some(SignInProvider::Google))
        .await
        .unwrap();
    let CloudStatusView::Disconnected {
        sign_in: Some(CloudSignInView::Waiting { url, provider, .. }),
    } = started
    else {
        panic!("expected waiting sign-in");
    };
    assert_eq!(provider, Some(SignInProvider::Google));
    assert!(url.contains("provider=google"));

    let state = state_from_enroll_url(&url);
    let sender = callbacks.latest_sender();

    let (wrong_tx, wrong_rx) = oneshot::channel();
    sender
        .send((
            CloudCallbackQuery {
                state: Some("wrong_state_value_12345".into()),
                bundle: Some("ignored".into()),
                error: None,
            },
            wrong_tx,
        ))
        .await
        .unwrap();
    assert_eq!(wrong_rx.await.unwrap(), CloudCallbackPage::Failed);

    let bundle = mint_signed_bundle(&issuer, gateway, "user_ok", "pro", 1_800_000_000, None);
    let (ok_tx, ok_rx) = oneshot::channel();
    sender
        .send((
            CloudCallbackQuery {
                state: Some(state),
                bundle: Some(locked_for(&url, &bundle)),
                error: None,
            },
            ok_tx,
        ))
        .await
        .unwrap();
    assert_eq!(ok_rx.await.unwrap(), CloudCallbackPage::Connected);

    let settled = connections.status().await.unwrap();
    assert_eq!(
        settled,
        CloudStatusView::Connected {
            account: CloudAccount::new(
                "user_ok".into(),
                Some("nessa-dev".into()),
                Some("dev@nessalabs.ai".into()),
                CloudTier::Pro,
                1_800_000_000,
            )
            .unwrap(),
            sign_in: None,
        }
    );

    let events: Vec<CloudAuditEvent> = audit
        .snapshot()
        .into_iter()
        .map(|record| record.event)
        .collect();
    assert_eq!(events.len(), 2);
    assert!(matches!(
        events[0],
        CloudAuditEvent::ConnectRequested {
            provider: Some(SignInProvider::Google)
        }
    ));
    assert!(matches!(
        events[1],
        CloudAuditEvent::Connected {
            provider: Some(SignInProvider::Google),
            ..
        }
    ));
}

#[tokio::test]
async fn spec_ncloud_005_only_the_attempt_that_asked_opens_the_answer() {
    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let gateway = GatewayPublicKey::from_bytes([0x34; 32]);
    let answer = mint_signed_bundle(&issuer, gateway, "user_ok", "pro", 1_800_000_000, None);
    let store = Arc::new(MemoryStore::new());
    let callbacks = Arc::new(ChannelCallbacks::new());
    let connections = NessaCloudConnections::new(
        Arc::new(FakeAccess::unlocked(7)),
        store.clone(),
        Arc::new(ConfiguredCloudEndpoint::new(config.clone(), gateway)),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        callbacks.clone(),
        Arc::new(RecordingAudit::new()),
        Arc::new(FixedClock::new(1_750_000_000_000)),
    );
    let ask = || async {
        let started = connections
            .start_sign_in(sample_caller("alice"), None)
            .await
            .unwrap();
        let CloudStatusView::Disconnected {
            sign_in: Some(CloudSignInView::Waiting { url, .. }),
        } = started
        else {
            panic!("expected waiting sign-in");
        };
        url
    };
    let tell = |url: String, bundle: String| {
        let sender = callbacks.latest_sender();
        async move {
            let (reply, page) = oneshot::channel();
            let query = CloudCallbackQuery {
                state: Some(state_from_enroll_url(&url)),
                bundle: Some(bundle),
                error: None,
            };
            sender.send((query, reply)).await.unwrap();
            page.await.unwrap()
        }
    };
    let locked_to_half_of = |asked: &str, half_of: &str| {
        let lock = SignInLock {
            device: &gateway.device_id(),
            state: &asked_in(asked, "state"),
        };
        let sealing = from_text_32(&asked_in(half_of, "sealing")).unwrap();
        lock_sign_in(&SystemRandomness, &answer, lock, &sealing).unwrap()
    };

    let earlier = ask().await;
    let readable = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&answer);
    let url = ask().await;
    assert_ne!(asked_in(&earlier, "sealing"), asked_in(&url, "sealing"));
    assert_eq!(tell(url, readable).await, CloudCallbackPage::Failed);
    let url = ask().await;
    let other_state = locked_to_half_of(&earlier, &url);
    assert_eq!(tell(url, other_state).await, CloudCallbackPage::Failed);
    let url = ask().await;
    let other_half = locked_to_half_of(&url, &earlier);
    assert_eq!(tell(url, other_half).await, CloudCallbackPage::Failed);
    assert!(store.load(7).await.unwrap().is_none());

    let url = ask().await;
    let locked = locked_for(&url, &answer);
    assert_eq!(tell(url, locked).await, CloudCallbackPage::Connected);
    assert!(store.load(7).await.unwrap().is_some());
}

#[tokio::test]
async fn spec_ncloud_002_vault_locked_mid_attempt_refused() {
    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let gateway = GatewayPublicKey::from_bytes([0x44; 32]);
    let access = Arc::new(FakeAccess::unlocked(3));
    let store = Arc::new(MemoryStore::new());
    let callbacks = Arc::new(ChannelCallbacks::new());
    let audit = Arc::new(RecordingAudit::new());
    let clock = Arc::new(FixedClock::new(1_750_000_000_000));

    let connections = NessaCloudConnections::new(
        access.clone(),
        store.clone(),
        Arc::new(ConfiguredCloudEndpoint::new(config.clone(), gateway)),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        callbacks.clone(),
        audit.clone(),
        clock,
    );

    let started = connections
        .start_sign_in(sample_caller("alice"), Some(SignInProvider::Apple))
        .await
        .unwrap();
    let CloudStatusView::Disconnected {
        sign_in: Some(CloudSignInView::Waiting { url, .. }),
    } = started
    else {
        panic!("expected waiting");
    };
    let state = state_from_enroll_url(&url);

    access.set_generation(4);

    let bundle = mint_signed_bundle(&issuer, gateway, "user_gen", "free", 1_800_000_000, None);
    let (tx, rx) = oneshot::channel();
    callbacks
        .latest_sender()
        .send((
            CloudCallbackQuery {
                state: Some(state),
                bundle: Some(locked_for(&url, &bundle)),
                error: None,
            },
            tx,
        ))
        .await
        .unwrap();
    assert_eq!(rx.await.unwrap(), CloudCallbackPage::Failed);

    assert!(store.load(3).await.unwrap().is_none());
    assert!(store.load(4).await.unwrap().is_none());

    access.lock();
    assert_eq!(connections.status().await.unwrap(), CloudStatusView::Locked);
}

struct SavedWhenTold {
    store: Arc<MemoryStore>,
    saved: StdMutex<Vec<bool>>,
}

impl CloudConnectionWatcher for SavedWhenTold {
    fn connection_changed(&self) {
        let is_saved = !self.store.entries.lock().unwrap().is_empty();
        self.saved.lock().unwrap().push(is_saved);
    }
}

#[tokio::test]
async fn spec_ncloud_002_audit_failure_rolls_back_save() {
    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let gateway = GatewayPublicKey::from_bytes([0x55; 32]);
    let access = Arc::new(FakeAccess::unlocked(9));
    let store = Arc::new(MemoryStore::new());
    let callbacks = Arc::new(ChannelCallbacks::new());
    let audit = Arc::new(RecordingAudit::new());
    audit.fail_on_connected.store(true, Ordering::SeqCst);
    let clock = Arc::new(FixedClock::new(1_750_000_000_000));

    let connections = NessaCloudConnections::new(
        access,
        store.clone(),
        Arc::new(ConfiguredCloudEndpoint::new(config.clone(), gateway)),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        callbacks.clone(),
        audit,
        clock,
    );

    let told = Arc::new(SavedWhenTold {
        store: store.clone(),
        saved: StdMutex::default(),
    });
    let watcher: Arc<dyn CloudConnectionWatcher> = told.clone();
    connections.add_watcher(Arc::downgrade(&watcher));

    let run = nessa_telemetry::Run::here();
    let started = run
        .carry(connections.start_sign_in(sample_caller("alice"), Some(SignInProvider::Github)))
        .await
        .unwrap();
    let CloudStatusView::Disconnected {
        sign_in: Some(CloudSignInView::Waiting { url, .. }),
    } = started
    else {
        panic!("expected waiting");
    };
    let state = state_from_enroll_url(&url);

    let bundle = mint_signed_bundle(&issuer, gateway, "user_rb", "free", 1_800_000_000, None);
    let (tx, rx) = oneshot::channel();
    callbacks
        .latest_sender()
        .send((
            CloudCallbackQuery {
                state: Some(state),
                bundle: Some(locked_for(&url, &bundle)),
                error: None,
            },
            tx,
        ))
        .await
        .unwrap();
    assert_eq!(rx.await.unwrap(), CloudCallbackPage::Failed);

    assert!(store.load(9).await.unwrap().is_none());
    assert_eq!(told.saved.lock().unwrap().last(), Some(&false));
    assert_eq!(
        connections.status().await.unwrap(),
        CloudStatusView::Disconnected {
            sign_in: Some(CloudSignInView::Failed {
                cause: ConnectEnd::AuditUnavailable,
                run: Some(run.id()),
            })
        }
    );
    assert!(run.has_failed());
}

async fn a_sign_in_that_ends(
    store: MemoryStore,
    audit: RecordingAudit,
    is_refused: bool,
) -> (nessa_telemetry::Run, CloudStatusView) {
    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let gateway = GatewayPublicKey::from_bytes([0x55; 32]);
    let callbacks = Arc::new(ChannelCallbacks::new());
    let connections = NessaCloudConnections::new(
        Arc::new(FakeAccess::unlocked(9)),
        Arc::new(store),
        Arc::new(ConfiguredCloudEndpoint::new(config.clone(), gateway)),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        callbacks.clone(),
        Arc::new(audit),
        Arc::new(FixedClock::new(1_750_000_000_000)),
    );
    let run = nessa_telemetry::Run::here();
    let started = run
        .carry(connections.start_sign_in(sample_caller("alice"), None))
        .await
        .unwrap();
    let CloudStatusView::Disconnected {
        sign_in: Some(CloudSignInView::Waiting { url, .. }),
    } = started
    else {
        panic!("expected waiting");
    };
    let bundle = mint_signed_bundle(&issuer, gateway, "user_rb", "free", 1_800_000_000, None);
    let (tx, rx) = oneshot::channel();
    let answer = CloudCallbackQuery {
        state: Some(state_from_enroll_url(&url)),
        bundle: (!is_refused).then(|| locked_for(&url, &bundle)),
        error: is_refused.then(|| "access_denied".into()),
    };
    callbacks.latest_sender().send((answer, tx)).await.unwrap();
    assert_eq!(rx.await.unwrap(), CloudCallbackPage::Failed);
    (run, connections.status().await.unwrap())
}

fn failed_sign_in(cause: ConnectEnd, run: Option<nessa_telemetry::RunId>) -> CloudStatusView {
    CloudStatusView::Disconnected {
        sign_in: Some(CloudSignInView::Failed { cause, run }),
    }
}

#[tokio::test]
async fn spec_devrun_008_a_sign_in_that_could_not_be_kept_names_its_run() {
    let full = MemoryStore::new();
    full.fail_saves.store(true, Ordering::SeqCst);
    let (run, status) = a_sign_in_that_ends(full, RecordingAudit::new(), false).await;
    let kept = failed_sign_in(ConnectEnd::StoreUnavailable, Some(run.id()));
    assert_eq!(status, kept);
    assert!(run.has_failed());

    let unwritten = RecordingAudit::new();
    unwritten.fail_on_connected.store(true, Ordering::SeqCst);
    let (run, status) = a_sign_in_that_ends(MemoryStore::new(), unwritten, false).await;
    let kept = failed_sign_in(ConnectEnd::AuditUnavailable, Some(run.id()));
    assert_eq!(status, kept);
    assert!(run.has_failed());
}

#[tokio::test]
async fn spec_devrun_008_a_sign_in_the_person_refused_names_no_run() {
    let (run, status) = a_sign_in_that_ends(MemoryStore::new(), RecordingAudit::new(), true).await;
    assert_eq!(status, failed_sign_in(ConnectEnd::Denied, None));
    assert!(!run.has_failed());
}

#[tokio::test]
async fn spec_ncloud_002_disconnect_audited() {
    let temp = tempfile::tempdir().unwrap();
    let vault = Vault::new(
        Arc::new(EncryptedFileVault::new(
            temp.path().join("vault"),
            Arc::new(OsEntropy),
        )),
        Arc::new(FileAudit::new(
            temp.path().join("vault-audit"),
            Arc::new(ZeroVaultClock),
        )),
        Arc::new(ZeroVaultClock),
    );
    let mut vault_session = vault.session(
        "test-session".into(),
        VaultCaller {
            principal: "owner".into(),
            credential: "panel".into(),
        },
    );
    vault
        .create(
            &vault_session.lease(),
            Passphrase::new("correct-horse-battery-staple-nessa".into()).unwrap(),
            &[],
        )
        .expect("vault setup");

    let identity = CloudGatewayIdentity::load_or_create(&temp.path().join("nessa-cloud")).unwrap();
    let reloaded = CloudGatewayIdentity::load_or_create(&temp.path().join("nessa-cloud")).unwrap();
    assert_eq!(identity.public_key(), reloaded.public_key());

    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let clock = Arc::new(FixedClock::new(1_750_000_000_000));
    let audit_dir = temp.path().join("audit");

    let access = Arc::new(NessaCloudVaultAccess(vault.clone()));
    let connections = NessaCloudConnections::new(
        access.clone(),
        Arc::new(VaultCloudConnectionStore(vault.clone())),
        Arc::new(ConfiguredCloudEndpoint::new(
            config.clone(),
            identity.public_key(),
        )),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        Arc::new(LoopbackCloudCallbacks),
        Arc::new(DurableNessaCloudAudit::new(
            audit_dir.clone(),
            clock.clone(),
        )),
        clock,
    )
    .with_deadline(Duration::from_secs(30));
    let connections = Arc::new(connections);
    let sign_ins = CloudSignIns {
        access,
        connections: connections.clone(),
    };

    let started = connections
        .start_sign_in(sample_caller("owner"), Some(SignInProvider::Email))
        .await
        .unwrap();
    let CloudStatusView::Disconnected {
        sign_in: Some(CloudSignInView::Waiting { url, .. }),
    } = started
    else {
        panic!("expected waiting");
    };

    let parsed = url::Url::parse(&url).unwrap();
    let state = parsed
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.into_owned())
        .unwrap();
    let redirect_uri = parsed
        .query_pairs()
        .find(|(k, _)| k == "redirect_uri")
        .map(|(_, v)| v.into_owned())
        .unwrap();
    let redirect_parsed = url::Url::parse(&redirect_uri).unwrap();
    let port = redirect_parsed.port().unwrap();

    let token = account_token(
        &issuer,
        json!({"kind": "account", "account": "user_real_vault",
               "device": identity.public_key().device_id(),
               "issuedAtMs": 1_750_000_000_000u64, "expiresAtMs": 1_750_000_100_000u64}),
    );
    let bundle = mint_signed_bundle(
        &issuer,
        identity.public_key(),
        "user_real_vault",
        "max",
        1_800_000_000,
        Some(json!({
            "userId": "user_real_vault",
            "tier": "max",
            "expiresAt": 1_800_000_000u64,
            "hooksUrl": "https://eu1.hooks.nessalabs.ai",
            "accountToken": token,
        })),
    );

    let locked = locked_for(&url, &bundle);
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let request = format!(
        "GET /nessa-cloud/callback?state={state}&bundle={locked} HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    assert!(response.contains("200 OK"));
    assert!(response.contains("Nessa is connected to Nessa Cloud"));
    assert!(response.contains(r#"<a href="nessa://open">Open Nessa</a>"#));

    let (_, signed_in) = sign_ins.read().await.unwrap().unwrap();
    assert_eq!(signed_in.token.as_str(), token);
    assert_eq!(signed_in.person, "principal_owner");
    for entry in std::fs::read_dir(&audit_dir).unwrap() {
        let record = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!record.contains(&token));
    }

    let after_disconnect = connections
        .disconnect(sample_caller("owner"))
        .await
        .unwrap();
    assert_eq!(
        after_disconnect,
        CloudStatusView::Disconnected { sign_in: None }
    );
    assert!(sign_ins.read().await.unwrap().is_none());

    let audit_files: Vec<_> = std::fs::read_dir(&audit_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(audit_files.len(), 4);
    assert!(audit_files
        .iter()
        .any(|name| name.ends_with("-connect-requested.json")));
    assert!(audit_files
        .iter()
        .any(|name| name.ends_with("-connected.json")));
    assert!(audit_files
        .iter()
        .any(|name| name.ends_with("-disconnect-requested.json")));
    assert!(audit_files
        .iter()
        .any(|name| name.ends_with("-disconnected.json")));

    assert_eq!(
        parse_get_target(b"POST /nessa-cloud/callback HTTP/1.1\r\n\r\n"),
        None
    );
    assert_eq!(
        parse_callback_query("/nessa-cloud/callback?state=a&state=b")
            .unwrap()
            .error
            .as_deref(),
        Some("invalid_request")
    );

    vault_session.close().unwrap();
    assert_eq!(
        connections.disconnect(sample_caller("owner")).await,
        Err(CloudError::VaultLocked)
    );
}

#[tokio::test]
async fn spec_ncloud_002_resignin_audit_failure_preserves_prior_account_and_retires_stale_waits() {
    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let gateway = GatewayPublicKey::from_bytes([0x66; 32]);
    let access = Arc::new(FakeAccess::unlocked(5));
    let store = Arc::new(MemoryStore::new());
    let callbacks = Arc::new(ChannelCallbacks::new());
    let audit = Arc::new(RecordingAudit::new());
    let clock = Arc::new(FixedClock::new(1_750_000_000_000));

    let connections = NessaCloudConnections::new(
        access.clone(),
        store.clone(),
        Arc::new(ConfiguredCloudEndpoint::new(config.clone(), gateway)),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        callbacks.clone(),
        audit.clone(),
        clock,
    );

    let first_started = connections
        .start_sign_in(sample_caller("alice"), Some(SignInProvider::Google))
        .await
        .unwrap();
    let CloudStatusView::Disconnected {
        sign_in: Some(CloudSignInView::Waiting { url: first_url, .. }),
    } = first_started
    else {
        panic!("expected waiting");
    };
    let first_state = state_from_enroll_url(&first_url);
    let first_bundle = mint_signed_bundle(
        &issuer,
        gateway,
        "user_account_a",
        "pro",
        1_800_000_000,
        None,
    );
    let (tx_a, rx_a) = oneshot::channel();
    callbacks
        .latest_sender()
        .send((
            CloudCallbackQuery {
                state: Some(first_state),
                bundle: Some(locked_for(&first_url, &first_bundle)),
                error: None,
            },
            tx_a,
        ))
        .await
        .unwrap();
    assert_eq!(rx_a.await.unwrap(), CloudCallbackPage::Connected);
    let saved_a = store.load(5).await.unwrap().expect("account A saved");
    assert_eq!(saved_a.account().user_id(), "user_account_a");

    let run = nessa_telemetry::Run::here();
    let second_started = run
        .carry(connections.start_sign_in(sample_caller("alice"), Some(SignInProvider::Github)))
        .await
        .unwrap();
    let CloudStatusView::Connected {
        sign_in: Some(CloudSignInView::Waiting {
            url: second_url, ..
        }),
        ..
    } = second_started
    else {
        panic!("expected connected + waiting");
    };
    let second_state = state_from_enroll_url(&second_url);

    audit.fail_on_connected.store(true, Ordering::SeqCst);
    let second_bundle = mint_signed_bundle(
        &issuer,
        gateway,
        "user_account_b",
        "max",
        1_850_000_000,
        None,
    );
    let (tx_b, rx_b) = oneshot::channel();
    callbacks
        .latest_sender()
        .send((
            CloudCallbackQuery {
                state: Some(second_state),
                bundle: Some(locked_for(&second_url, &second_bundle)),
                error: None,
            },
            tx_b,
        ))
        .await
        .unwrap();
    assert_eq!(rx_b.await.unwrap(), CloudCallbackPage::Failed);

    let restored = store.load(5).await.unwrap().expect("account A preserved");
    assert_eq!(restored, saved_a);
    assert_eq!(
        connections.status().await.unwrap(),
        CloudStatusView::Connected {
            account: saved_a.account().clone(),
            sign_in: Some(CloudSignInView::Failed {
                cause: ConnectEnd::AuditUnavailable,
                run: Some(run.id()),
            }),
        }
    );

    audit.fail_on_connected.store(false, Ordering::SeqCst);
    let _ = connections
        .start_sign_in(sample_caller("alice"), Some(SignInProvider::Apple))
        .await
        .unwrap();
    let count_before_cancel_fail = audit.snapshot().len();
    audit.fail_on_cancelled.store(true, Ordering::SeqCst);
    assert_eq!(
        connections
            .start_sign_in(sample_caller("alice"), Some(SignInProvider::Email))
            .await,
        Err(CloudError::AuditUnavailable)
    );
    assert_eq!(audit.snapshot().len(), count_before_cancel_fail);
    audit.fail_on_cancelled.store(false, Ordering::SeqCst);

    let _ = connections
        .start_sign_in(sample_caller("alice"), Some(SignInProvider::Apple))
        .await
        .unwrap();
    *audit.lock_access_on_cancelled.lock().unwrap() = Some(access.clone());
    assert_eq!(
        connections
            .start_sign_in(sample_caller("alice"), Some(SignInProvider::Email))
            .await,
        Err(CloudError::VaultLocked)
    );
    *audit.lock_access_on_cancelled.lock().unwrap() = None;

    access.set_generation(6);
    let _ = connections
        .start_sign_in(sample_caller("alice"), Some(SignInProvider::Google))
        .await
        .unwrap();
    access.set_generation(7);
    assert_eq!(
        connections.status().await.unwrap(),
        CloudStatusView::Disconnected { sign_in: None }
    );
    assert!(audit.snapshot().iter().any(|record| matches!(
        record.event,
        CloudAuditEvent::ConnectEnded {
            end: ConnectEnd::VaultLocked,
            cause: CloudEndCause::VaultLocked,
        }
    )));

    store.lock_loads.store(true, Ordering::SeqCst);
    assert_eq!(connections.status().await.unwrap(), CloudStatusView::Locked);
    assert_eq!(
        connections.disconnect(sample_caller("alice")).await,
        Err(CloudError::VaultLocked)
    );
}

#[test]
fn spec_ncloud_001_duplicate_keys_http_targets_relay_bounds_and_schema_agreement() {
    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let verifier = Ed25519CloudTokenVerifier::from_config(&config);
    let gateway = GatewayPublicKey::from_bytes([0x77; 32]);

    assert_eq!(
        CloudAccount::new(
            " user_1 ".into(),
            None,
            None,
            CloudTier::Free,
            1_800_000_000
        ),
        Err(CloudProblem::UserId)
    );
    assert_eq!(
        CloudAccount::new("user_1".into(), None, None, CloudTier::Free, 0),
        Err(CloudProblem::Expiry)
    );

    let bad_relay_bundle = mint_signed_bundle(
        &issuer,
        gateway,
        "user_1",
        "free",
        1_800_000_000,
        Some(json!({
            "userId": "user_1",
            "tier": "free",
            "expiresAt": 1_800_000_000u64,
            "hooksUrl": "https://eu1.hooks.nessalabs.ai",
            "relayUrl": "not a host:port",
        })),
    );
    assert_eq!(
        verifier.verify_callback_bundle(&bad_relay_bundle, gateway, 1_750_000_000),
        Err(BundleProblem::EndpointMismatch)
    );

    let dup_outer_raw = br#"{"userId":"user_1","userId":"user_2","tier":"free","expiresAt":1800000000,"hooksUrl":"https://eu1.hooks.nessalabs.ai","hooksAdmissionToken":"a.b"}"#;
    assert_eq!(
        verifier.verify_callback_bundle(dup_outer_raw, gateway, 1_750_000_000),
        Err(BundleProblem::MalformedJson)
    );

    let dup_claims_raw = format!(
        r#"{{"user_id":"user_1","user_id":"user_2","gateway_key":"{}","tier":"free","max_gateways":500,"limits":{{"max_body_bytes":1,"max_header_bytes":1,"burst_per_min_per_hook":1,"daily_ingest_events":1,"daily_egress_bytes":1,"max_hooks_per_gateway":1,"max_gateways_per_user":1,"max_queued_events":1,"max_queued_bytes":1,"delivery_ttl_secs":1}},"iat":1700000000,"exp":1800000000}}"#,
        gateway.to_hex()
    );
    let mut signed_msg = b"nessa-hooks-admission-v1\0".to_vec();
    signed_msg.extend_from_slice(dup_claims_raw.as_bytes());
    let dup_sig = issuer.sign(&signed_msg);
    let dup_token = format!(
        "{}.{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(dup_claims_raw.as_bytes()),
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(dup_sig.as_ref()),
    );
    let dup_claims_bundle = serde_json::to_vec(&json!({
        "userId": "user_1",
        "tier": "free",
        "expiresAt": 1_800_000_000u64,
        "hooksUrl": "https://eu1.hooks.nessalabs.ai",
        "hooksAdmissionToken": dup_token,
    }))
    .unwrap();
    assert_eq!(
        verifier.verify_callback_bundle(&dup_claims_bundle, gateway, 1_750_000_000),
        Err(BundleProblem::MalformedJson)
    );

    let dup_config = format!(
        r#"{{"webUrl":"https://cloud.nessalabs.ai","webUrl":"https://evil.example","hooksUrl":"https://eu1.hooks.nessalabs.ai","devicesUrl":"https://devices.nessa.page","pagesUrl":"https://nessa.page","issuerPublicKey":"{}"}}"#,
        hex::encode(issuer_pk.as_bytes())
    );
    assert!(NessaCloudConfig::parse(dup_config.as_bytes()).is_err());

    assert_eq!(
        parse_get_target(b"GET /nessa-cloud/callback?state=x HTTP/1.1 EXTRA\r\n\r\n"),
        None
    );
    assert_eq!(
        parse_get_target(b"GET @evil.example/nessa-cloud/callback?state=x HTTP/1.1\r\n\r\n"),
        None
    );
    assert_eq!(
        parse_get_target(b"GET /nessa-cloud/callback?state=x HTTP/2.0\r\n\r\n"),
        None
    );

    let dup_state_first =
        parse_callback_query("/nessa-cloud/callback?state=attacker&state=active").unwrap();
    let dup_state_second =
        parse_callback_query("/nessa-cloud/callback?state=active&state=attacker").unwrap();
    assert_eq!(dup_state_first, dup_state_second);
    assert_eq!(dup_state_first.state, None);
    assert_eq!(dup_state_first.error.as_deref(), Some("invalid_request"));

    let dup_bundle_first =
        parse_callback_query("/nessa-cloud/callback?state=active&bundle=a&bundle=b").unwrap();
    let dup_bundle_second =
        parse_callback_query("/nessa-cloud/callback?bundle=a&bundle=b&state=active").unwrap();
    assert_eq!(dup_bundle_first, dup_bundle_second);
    assert_eq!(dup_bundle_first.state.as_deref(), Some("active"));
    assert_eq!(dup_bundle_first.bundle, None);
    assert_eq!(dup_bundle_first.error.as_deref(), Some("invalid_request"));

    let mixed_payload =
        parse_callback_query("/nessa-cloud/callback?bundle=a&error=access_denied&state=active")
            .unwrap();
    assert_eq!(mixed_payload.state.as_deref(), Some("active"));
    assert_eq!(mixed_payload.bundle, None);
    assert_eq!(mixed_payload.error.as_deref(), Some("invalid_request"));

    let schema: Value =
        serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
    let props = &schema["$defs"]["NessaCloudAccount"]["properties"];
    assert_eq!(
        props["userId"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_USER_ID_BYTES as u64)
    );
    assert_eq!(
        props["userId"]["maxLength"].as_u64(),
        Some(MAX_USER_ID_BYTES as u64)
    );
    assert_eq!(
        props["username"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_USERNAME_BYTES as u64)
    );
    assert_eq!(
        props["email"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_EMAIL_BYTES as u64)
    );
    assert_eq!(
        props["expiresAt"]["minimum"].as_u64(),
        Some(MIN_EXPIRES_AT_SECONDS)
    );
    assert_eq!(
        props["expiresAt"]["maximum"].as_u64(),
        Some(MAX_EXPIRES_AT_SECONDS)
    );
}

struct Leaves {
    told: Arc<StdMutex<Vec<&'static str>>>,
    meets: Arc<tokio::sync::Barrier>,
    access: Option<Arc<FakeAccess>>,
}

#[async_trait]
impl CloudDeparture for Leaves {
    async fn departing(&self, _: u64, _: &VerifiedCloudConnection, _: &CloudCaller) {
        self.meets.wait().await;
        self.told.lock().unwrap().push("left");
        if let Some(access) = &self.access {
            access.lock();
        }
    }
}

struct Watches(Arc<StdMutex<Vec<&'static str>>>);

#[async_trait]
impl CloudConnectionWatcher for Watches {
    async fn connection_ends(&self) {
        self.0.lock().unwrap().push("ends");
    }

    fn connection_changed(&self) {
        self.0.lock().unwrap().push("changed");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SignOutEnds {
    Well,
    WithoutDeleting,
    WithTheVaultLocked,
    Cancelled,
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_002_every_end_of_a_sign_out_is_told_after_all_that_leave() {
    for end in [
        SignOutEnds::Well,
        SignOutEnds::WithoutDeleting,
        SignOutEnds::WithTheVaultLocked,
        SignOutEnds::Cancelled,
    ] {
        let (_, issuer_pk) = issuer_pair();
        let config = test_config(issuer_pk);
        let key = GatewayPublicKey::from_bytes([1; 32]);
        let account =
            CloudAccount::new("user_a".into(), None, None, CloudTier::Free, 1_800_000_000).unwrap();
        let connection = VerifiedCloudConnection::new(
            account,
            key,
            "https://eu1.hooks.nessalabs.ai".into(),
            AdmissionToken::new("admission.token".into()).unwrap(),
        )
        .unwrap();
        let store = Arc::new(MemoryStore::new());
        store.save(1, &connection).await.unwrap();
        store
            .fail_deletes
            .store(end == SignOutEnds::WithoutDeleting, Ordering::SeqCst);
        let access = Arc::new(FakeAccess::unlocked(1));
        let connections = NessaCloudConnections::new(
            access.clone(),
            store,
            Arc::new(ConfiguredCloudEndpoint::new(config.clone(), key)),
            Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
            Arc::new(ChannelCallbacks::new()),
            Arc::new(RecordingAudit::new()),
            Arc::new(FixedClock::new(1_750_000_000_000)),
        );
        let told = Arc::new(StdMutex::new(Vec::new()));
        let waited_for = if end == SignOutEnds::Cancelled { 3 } else { 2 };
        let meets = Arc::new(tokio::sync::Barrier::new(waited_for));
        let leaving = |access| -> Arc<dyn CloudDeparture> {
            Arc::new(Leaves {
                told: told.clone(),
                meets: meets.clone(),
                access,
            })
        };
        let locks = (end == SignOutEnds::WithTheVaultLocked).then(|| access.clone());
        let both = [leaving(None), leaving(locks)];
        for one in &both {
            connections.add_departure(Arc::downgrade(one));
        }
        let watcher: Arc<dyn CloudConnectionWatcher> = Arc::new(Watches(told.clone()));
        connections.add_watcher(Arc::downgrade(&watcher));

        let signing_out = connections.disconnect(sample_caller("owner"));
        let signed_out = tokio::time::timeout(Duration::from_secs(60), signing_out).await;
        let error = signed_out.ok().map(Result::err);
        let (expected, order): (_, &[&str]) = match end {
            SignOutEnds::Well => (Some(None), &["ends", "left", "left", "changed"]),
            SignOutEnds::WithoutDeleting => (
                Some(Some(CloudError::StorageUnavailable)),
                &["ends", "left", "left", "changed"],
            ),
            SignOutEnds::WithTheVaultLocked => (
                Some(Some(CloudError::VaultLocked)),
                &["ends", "left", "left", "changed"],
            ),
            SignOutEnds::Cancelled => (None, &["ends", "changed"]),
        };
        assert_eq!(error, expected, "{end:?}");
        assert_eq!(*told.lock().unwrap(), order, "{end:?}");
    }
}

struct WhoIsSaved {
    store: Arc<MemoryStore>,
    told: StdMutex<Vec<(&'static str, Option<String>)>>,
}

impl WhoIsSaved {
    fn is_told(&self, what: &'static str) {
        let entries = self.store.entries.lock().unwrap();
        let saved = entries.values().next();
        let saved = saved.map(|one| one.account().user_id().to_owned());
        self.told.lock().unwrap().push((what, saved));
    }
}

#[async_trait]
impl CloudConnectionWatcher for WhoIsSaved {
    async fn connection_ends(&self) {
        self.is_told("ends");
    }

    fn connection_changed(&self) {
        self.is_told("changed");
    }
}

#[tokio::test]
async fn spec_keyrun_013_signing_in_over_a_sign_in_ends_it_first() {
    let (issuer, issuer_pk) = issuer_pair();
    let config = test_config(issuer_pk);
    let gateway = GatewayPublicKey::from_bytes([0x67; 32]);
    let store = Arc::new(MemoryStore::new());
    let callbacks = Arc::new(ChannelCallbacks::new());
    let audit = Arc::new(RecordingAudit::new());
    let connections = NessaCloudConnections::new(
        Arc::new(FakeAccess::unlocked(5)),
        store.clone(),
        Arc::new(ConfiguredCloudEndpoint::new(config.clone(), gateway)),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        callbacks.clone(),
        audit.clone(),
        Arc::new(FixedClock::new(1_750_000_000_000)),
    );
    let who = Arc::new(WhoIsSaved {
        store,
        told: StdMutex::default(),
    });
    let watcher: Arc<dyn CloudConnectionWatcher> = who.clone();
    connections.add_watcher(Arc::downgrade(&watcher));
    let (ann, bob) = (Some("user_ann".to_owned()), Some("user_bob".to_owned()));
    for (user, is_recorded, expected) in [
        ("user_ann", true, [("ends", None), ("changed", ann.clone())]),
        (
            "user_bob",
            false,
            [("ends", ann.clone()), ("changed", ann.clone())],
        ),
        ("user_bob", true, [("ends", ann), ("changed", bob)]),
    ] {
        audit
            .fail_on_connected
            .store(!is_recorded, Ordering::SeqCst);
        let started =
            connections.start_sign_in(sample_caller("alice"), Some(SignInProvider::Github));
        let (CloudStatusView::Disconnected { sign_in }
        | CloudStatusView::Connected { sign_in, .. }) = started.await.unwrap()
        else {
            panic!("expected an open vault");
        };
        let Some(CloudSignInView::Waiting { url, .. }) = sign_in else {
            panic!("expected waiting");
        };
        let bundle = mint_signed_bundle(&issuer, gateway, user, "pro", 1_800_000_000, None);
        let query = CloudCallbackQuery {
            state: Some(state_from_enroll_url(&url)),
            bundle: Some(locked_for(&url, &bundle)),
            error: None,
        };
        let (reply, page) = oneshot::channel();
        callbacks
            .latest_sender()
            .send((query, reply))
            .await
            .unwrap();
        page.await.unwrap();
        connections.status().await.unwrap();
        let told = std::mem::take(&mut *who.told.lock().unwrap());
        assert_eq!(told, expected, "{user}");
    }
}
