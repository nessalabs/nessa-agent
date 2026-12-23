use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex as StdMutex,
};

use async_trait::async_trait;
use nessa_account_key::application::SignedIn;
use nessa_auth::application::ports::Clock;
use nessa_protocol::nessa_cloud::devices::DeviceRecord;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::json;

use crate::nessa_cloud::{
    account_key::infrastructure::CloudSignIns,
    application::{
        AuditUnavailable, CloudAccess, CloudAudit, CloudAuditEvent, CloudAuditRecord,
        CloudCallbackListener, CloudConnectionStore, CloudConnectionWatcher, HeldConnections,
        NessaCloudConnections, PendingCloudCallback, StoreError,
    },
    directory::{
        application::{DevicesControlClient, DevicesError, DirectoryStore, NativeRecordSigner},
        domain::DirectoryRecord,
    },
    domain::{
        AccountToken, AdmissionToken, CloudAccount, CloudTier, GatewayPublicKey, IssuerPublicKey,
        VerifiedCloudConnection,
    },
    infrastructure::{ConfiguredCloudEndpoint, Ed25519CloudTokenVerifier, NessaCloudConfig},
};

pub const NOW_MS: u64 = 1_765_400_000_000;
pub const USER: &str = "user_directory";

pub struct Time(pub AtomicU64);

impl Time {
    pub fn at(ms: u64) -> Arc<Self> {
        Arc::new(Self(AtomicU64::new(ms)))
    }

    pub fn set(&self, ms: u64) {
        self.0.store(ms, Ordering::SeqCst);
    }
}

impl Clock for Time {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct Access(pub AtomicU64);

impl CloudAccess for Access {
    fn generation(&self) -> Option<u64> {
        let generation = self.0.load(Ordering::SeqCst);
        (generation != 0).then_some(generation)
    }
}

#[derive(Default)]
pub struct Connections {
    pub entries: StdMutex<HashMap<u64, VerifiedCloudConnection>>,
}

#[async_trait]
impl CloudConnectionStore for Connections {
    async fn load(&self, generation: u64) -> Result<Option<VerifiedCloudConnection>, StoreError> {
        Ok(self.entries.lock().unwrap().get(&generation).cloned())
    }

    async fn save(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
    ) -> Result<(), StoreError> {
        self.entries
            .lock()
            .unwrap()
            .insert(generation, connection.clone());
        Ok(())
    }

    async fn delete(&self, generation: u64) -> Result<(), StoreError> {
        self.entries.lock().unwrap().remove(&generation);
        Ok(())
    }
}

#[derive(Default)]
pub struct Audit {
    pub records: StdMutex<Vec<CloudAuditRecord>>,
    pub fail: AtomicBool,
}

impl Audit {
    pub fn events(&self) -> Vec<CloudAuditEvent> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .map(|record| record.event.clone())
            .collect()
    }
}

#[async_trait]
impl CloudAudit for Audit {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

pub struct NoCallbacks;

#[async_trait]
impl CloudCallbackListener for NoCallbacks {
    async fn open(&self) -> std::io::Result<Box<dyn PendingCloudCallback>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

pub fn issuer() -> (Ed25519KeyPair, IssuerPublicKey) {
    let pair = Ed25519KeyPair::from_seed_unchecked(&[0x42; 32]).unwrap();
    let mut key = [0u8; 32];
    key.copy_from_slice(pair.public_key().as_ref());
    (pair, IssuerPublicKey::from_bytes(key))
}

pub fn config() -> NessaCloudConfig {
    let raw = json!({
        "webUrl": "https://cloud.nessalabs.ai",
        "hooksUrl": "https://eu1.hooks.nessalabs.ai",
        "devicesUrl": "https://devices.nessa.page",
        "pagesUrl": "https://nessa.page",
        "issuerPublicKey": hex::encode(issuer().1.as_bytes()),
    });
    NessaCloudConfig::parse(raw.to_string().as_bytes()).unwrap()
}

pub fn account_key() -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[0x24; 32]).unwrap()
}

pub fn gateway_key() -> GatewayPublicKey {
    let mut key = [0u8; 32];
    key.copy_from_slice(account_key().public_key().as_ref());
    GatewayPublicKey::from_bytes(key)
}

pub fn connection(user: &str) -> VerifiedCloudConnection {
    VerifiedCloudConnection::new(
        CloudAccount::new(
            user.into(),
            None,
            None,
            CloudTier::Free,
            NOW_MS / 1000 + 86_400,
        )
        .unwrap(),
        gateway_key(),
        "https://eu1.hooks.nessalabs.ai".into(),
        AdmissionToken::new("admission.token".into()).unwrap(),
    )
    .unwrap()
    .with_account_token(Some(AccountToken::new("account.token".into()).unwrap()))
}

pub struct Cloud {
    pub access: Arc<Access>,
    pub store: Arc<Connections>,
    pub audit: Arc<Audit>,
    pub clock: Arc<Time>,
    pub connections: Arc<NessaCloudConnections>,
    pub signed_in: Arc<SignedIn>,
}

pub fn cloud(signed_in_as: Option<&str>) -> Cloud {
    let access = Arc::new(Access(AtomicU64::new(7)));
    let store = Arc::new(Connections::default());
    if let Some(user) = signed_in_as {
        store.entries.lock().unwrap().insert(7, connection(user));
    }
    let audit = Arc::new(Audit::default());
    let clock = Time::at(NOW_MS);
    let connections = Arc::new(NessaCloudConnections::new(
        access.clone(),
        store.clone(),
        Arc::new(ConfiguredCloudEndpoint::new(config(), gateway_key())),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config())),
        Arc::new(NoCallbacks),
        audit.clone(),
        clock.clone(),
    ));
    let signed_in = Arc::new(SignedIn::new(Arc::new(CloudSignIns {
        access: access.clone(),
        connections: connections.clone(),
    })));
    let watcher: Arc<dyn CloudConnectionWatcher> = signed_in.clone();
    connections.add_watcher(Arc::downgrade(&watcher));
    Cloud {
        access,
        store,
        audit,
        clock,
        connections,
        signed_in,
    }
}

impl Cloud {
    pub fn held(&self) -> HeldConnections {
        HeldConnections {
            signed_in: self.signed_in.clone(),
            store: self.store.clone(),
        }
    }

    pub fn keeps(&self, person: &str, token: &str) {
        let token = AccountToken::new(token.to_owned()).unwrap();
        let connection = connection(person).with_account_token(Some(token));
        self.store.entries.lock().unwrap().insert(7, connection);
        self.signed_in.changes();
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Call {
    Put {
        record: Box<DeviceRecord>,
        native_signature: [u8; 64],
        token: String,
    },
    Delete {
        token: String,
        connection_still_stored: bool,
    },
}

#[derive(Default)]
pub struct Devices {
    pub calls: StdMutex<Vec<Call>>,
    pub put_answers: StdMutex<Vec<Result<Option<u64>, DevicesError>>>,
    pub delete_fails: AtomicBool,
    pub watched: StdMutex<Option<Arc<Connections>>>,
}

impl Devices {
    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    pub fn puts(&self) -> Vec<DeviceRecord> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Put { record, .. } => Some(*record),
                Call::Delete { .. } => None,
            })
            .collect()
    }
}

#[async_trait]
impl DevicesControlClient for Devices {
    async fn put_record(
        &self,
        _devices_url: &str,
        token: &AdmissionToken,
        record: &DeviceRecord,
        native_signature: &[u8; 64],
    ) -> Result<u64, DevicesError> {
        self.calls.lock().unwrap().push(Call::Put {
            record: Box::new(record.clone()),
            native_signature: *native_signature,
            token: token.as_str().to_owned(),
        });
        let mut answers = self.put_answers.lock().unwrap();
        let answer = if answers.is_empty() {
            Ok(None)
        } else {
            answers.remove(0)
        };
        answer.map(|seq| seq.unwrap_or(record.seq))
    }

    async fn delete_record(
        &self,
        _devices_url: &str,
        token: &AdmissionToken,
    ) -> Result<(), DevicesError> {
        let connection_still_stored = self
            .watched
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|store| !store.entries.lock().unwrap().is_empty());
        self.calls.lock().unwrap().push(Call::Delete {
            token: token.as_str().to_owned(),
            connection_still_stored,
        });
        if self.delete_fails.load(Ordering::SeqCst) {
            return Err(DevicesError::Offline);
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Listings {
    pub entries: StdMutex<HashMap<u64, DirectoryRecord>>,
}

#[async_trait]
impl DirectoryStore for Listings {
    async fn load(&self, generation: u64) -> Result<Option<DirectoryRecord>, StoreError> {
        Ok(self.entries.lock().unwrap().get(&generation).copied())
    }

    async fn save(&self, generation: u64, record: &DirectoryRecord) -> Result<(), StoreError> {
        self.entries.lock().unwrap().insert(generation, *record);
        Ok(())
    }

    async fn delete(&self, generation: u64) -> Result<(), StoreError> {
        self.entries.lock().unwrap().remove(&generation);
        Ok(())
    }
}

pub struct Signer(pub nessa_auth::adapters::pairing::NativeIdentity);

impl Signer {
    pub fn new() -> Self {
        Self(
            nessa_auth::adapters::pairing::NativeIdentity::restore(
                nessa_auth::application::pairing::PrivateKeyMaterial::new(zeroize::Zeroizing::new(
                    [0x33; 32],
                )),
            )
            .unwrap(),
        )
    }
}

impl NativeRecordSigner for Signer {
    fn native_key(&self) -> [u8; 32] {
        self.0.public_key()
    }

    fn sign_record(&self, digest: &[u8; 32]) -> Option<[u8; 64]> {
        self.0.sign_device_record(digest).ok()
    }
}

pub struct Named(pub StdMutex<Option<String>>);

impl nessa_device_pairing::application::MachineName for Named {
    fn machine_name(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
}
