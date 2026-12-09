use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex as StdMutex,
};
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use nessa_auth::application::ports::Clock;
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
        CloudCaller, CloudConnectionStore, CloudError, CloudSignInView, CloudStatusView,
        CloudTokenVerifier, NessaCloudConnections, PendingCloudCallback, StoreUnavailable,
    },
    domain::{
        CloudAccount, CloudTier, ConnectEnd, GatewayPublicKey, IssuerPublicKey, SignInProvider,
        VerifiedCloudConnection,
    },
    infrastructure::{
        parse_callback_query, parse_get_target, CloudGatewayIdentity, ConfiguredCloudEndpoint,
        DurableNessaCloudAudit, Ed25519CloudTokenVerifier, LoopbackCloudCallbacks,
        NessaCloudConfig, NessaCloudVaultAccess, VaultCloudConnectionStore,
    },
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
}

impl MemoryStore {
    fn new() -> Self {
        Self {
            entries: StdMutex::new(HashMap::new()),
            fail_saves: AtomicBool::new(false),
            fail_deletes: AtomicBool::new(false),
        }
    }
}

#[async_trait]
impl CloudConnectionStore for MemoryStore {
    async fn load(
        &self,
        generation: u64,
    ) -> Result<Option<VerifiedCloudConnection>, StoreUnavailable> {
        Ok(self.entries.lock().unwrap().get(&generation).cloned())
    }

    async fn save(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
    ) -> Result<(), StoreUnavailable> {
        if self.fail_saves.load(Ordering::SeqCst) {
            return Err(StoreUnavailable);
        }
        self.entries
            .lock()
            .unwrap()
            .insert(generation, connection.clone());
        Ok(())
    }

    async fn delete(&self, generation: u64) -> Result<(), StoreUnavailable> {
        if self.fail_deletes.load(Ordering::SeqCst) {
            return Err(StoreUnavailable);
        }
        self.entries.lock().unwrap().remove(&generation);
        Ok(())
    }
}

struct RecordingAudit {
    records: StdMutex<Vec<CloudAuditRecord>>,
    fail_on_connected: AtomicBool,
    fail_all: AtomicBool,
}

impl RecordingAudit {
    fn new() -> Self {
        Self {
            records: StdMutex::new(Vec::new()),
            fail_on_connected: AtomicBool::new(false),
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
) -> String {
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
    let outer = outer_override.unwrap_or_else(|| {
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
    let mut outer_obj = outer;
    if let Some(map) = outer_obj.as_object_mut() {
        map.entry("hooksAdmissionToken")
            .or_insert_with(|| Value::String(token));
    }
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(serde_json::to_vec(&outer_obj).unwrap())
}

fn state_from_enroll_url(url_text: &str) -> String {
    let parsed = url::Url::parse(url_text).unwrap();
    parsed
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.into_owned())
        .unwrap()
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
        let encoded =
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(duplicate_raw.as_bytes());
        assert_eq!(
            verifier.verify_callback_bundle(&encoded, gateway, 1_750_000_000),
            Err(BundleProblem::MalformedJson)
        );
    }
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
        sign_in: Some(CloudSignInView::Waiting { url, provider }),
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
                bundle: Some(bundle),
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
                bundle: Some(bundle),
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

    let started = connections
        .start_sign_in(sample_caller("alice"), Some(SignInProvider::Github))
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
                bundle: Some(bundle),
                error: None,
            },
            tx,
        ))
        .await
        .unwrap();
    assert_eq!(rx.await.unwrap(), CloudCallbackPage::Failed);

    assert!(store.load(9).await.unwrap().is_none());
    assert_eq!(
        connections.status().await.unwrap(),
        CloudStatusView::Disconnected {
            sign_in: Some(CloudSignInView::Failed {
                cause: ConnectEnd::AuditUnavailable
            })
        }
    );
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

    let connections = NessaCloudConnections::new(
        Arc::new(NessaCloudVaultAccess(vault.clone())),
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

    let bundle = mint_signed_bundle(
        &issuer,
        identity.public_key(),
        "user_real_vault",
        "max",
        1_800_000_000,
        None,
    );

    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let request = format!(
        "GET /nessa-cloud/callback?state={state}&bundle={bundle} HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    assert!(response.contains("200 OK"));
    assert!(response.contains("Nessa is connected to Nessa Cloud"));
    assert!(response.contains(r#"<a href="nessa://open">Open Nessa</a>"#));

    let current = connections.current_connection().await.unwrap();
    assert!(current.is_some());

    let after_disconnect = connections
        .disconnect(sample_caller("owner"))
        .await
        .unwrap();
    assert_eq!(
        after_disconnect,
        CloudStatusView::Disconnected { sign_in: None }
    );
    assert!(connections.current_connection().await.unwrap().is_none());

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
