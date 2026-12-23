use super::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;

use async_trait::async_trait;
use nessa_account_key::application::{AccountKeeper, AccountKeys, SignedIn, Upkept, World};
use nessa_account_key::infrastructure::stand_in::{AlwaysTo, Fault, StandInDirectory, StandInKeyService};
use nessa_account_key::infrastructure::{
    os::OsEntropy, sqlite::EncryptedStore, vault_codes::VaultCodes,
};
use nessa_artifacts::application::ArtifactStore;
use nessa_artifacts::infrastructure::{MemoryBytes, MemoryRecords};
use nessa_cloud_sealing::{copy_statement, from_text, from_text_32, signed_by, CopyStatement};
use nessa_copies::application::{CopyClock, CopyPorts, Signature, Turn, Unsigned};
use nessa_copies::infrastructure::{SqlCopies, SCHEMA};
use nessa_copies::stand_ins::{KeyRecords, StandInCloud};
use nessa_sql::{Epoch, SqlStore};
use nessa_vault::application::{
    Caller as VaultCaller, Clock as VaultClock, ObservationClock, Session as VaultSession, Vault,
};
use nessa_vault::domain::{Failure, Passphrase, RecoveryCode};
use nessa_vault::infrastructure::{EncryptedFileVault, FileAudit, OsEntropy as VaultEntropy};
use nessa_vault::test_support::StandInDeviceKeys;

use crate::nessa_cloud::account_key::application::{
    DeviceNames, KnownDevices, NamedDevice, NamedKind, ThisDevice,
};
use crate::nessa_cloud::account_key::infrastructure::{
    DurableAccountKeyAudit, KeyClock, ReadersOnceKnown,
};
use crate::nessa_cloud::application::{
    AuditUnavailable, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller,
    CloudConnectionStore, CloudConnectionWatcher, CloudDeparture, CloudSignIns, HeldConnections, NessaCloudConnections,
};
use crate::nessa_cloud::copies::application::CopyKeeper;
use crate::nessa_cloud::copies::infrastructure::{
    AccountCopyKeys, CloudCopyLocks, CopySignIns, StoredArtifacts, WhileSignedIn,
};
use crate::nessa_cloud::directory::application::DevicesError;
use crate::nessa_cloud::directory_support::{
    config, Named, NoCallbacks, Time, NOW_MS, USER,
};
use crate::nessa_cloud::domain::{
    AccountToken, AdmissionToken, CloudAccount, CloudTier, GatewayPublicKey,
    VerifiedCloudConnection,
};
use crate::nessa_cloud::infrastructure::{
    ConfiguredCloudEndpoint, Ed25519CloudTokenVerifier, NessaCloudVaultAccess,
    VaultCloudConnectionStore,
};
use crate::product::AccountKeyRoutes;

const TOKEN: &str = "account.secret-token";

struct Wall;

impl ObservationClock for Wall {
    fn unix_millis(&self) -> Result<u64, Failure> {
        Ok(NOW_MS)
    }
}

impl VaultClock for Wall {
    fn seconds(&self) -> u64 {
        NOW_MS / 1000
    }
}

#[derive(Default)]
struct Names {
    listed: Mutex<Vec<NamedDevice>>,
    asked: AtomicUsize,
    never_answers: AtomicBool,
    at_list: AtomicBool,
    reached: tokio::sync::Notify,
    go_on: tokio::sync::Notify,
}

#[async_trait]
impl DeviceNames for Names {
    async fn list(&self, _: &VerifiedCloudConnection) -> Result<Vec<NamedDevice>, DevicesError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.never_answers.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        if self.at_list.load(Ordering::SeqCst) {
            self.reached.notify_one();
            self.go_on.notified().await;
        }
        Ok(self.listed.lock().unwrap().clone())
    }
}

fn cloud_caller() -> CloudCaller {
    CloudCaller {
        organization_id: "organization".into(),
        principal_id: "person".into(),
        credential_id: "credential".into(),
    }
}

#[derive(Default)]
struct CloudHistory {
    refuses_the_end: AtomicBool,
    never_answers: AtomicBool,
}

#[async_trait]
impl CloudAudit for CloudHistory {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        if self.never_answers.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        let ends = matches!(record.event, CloudAuditEvent::Disconnected);
        if ends && self.refuses_the_end.load(Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        Ok(())
    }
}

struct Clouds {
    keys: Arc<StandInKeyService>,
    copies: Arc<StandInCloud>,
}

impl Clouds {
    fn at(time: &Arc<Time>) -> Self {
        let keys = StandInKeyService::new(Arc::new(KeyClock(time.clone())), Arc::new(OsEntropy));
        let copies = StandInCloud::new(USER, Arc::new(RecordedKeys(keys.clone())));
        Self {
            keys,
            copies: Arc::new(copies),
        }
    }
}

struct RecordedKeys(Arc<StandInKeyService>);

impl KeyRecords for RecordedKeys {
    fn newest(&self, key: &str) -> Option<u32> {
        self.0.versions(key).last().map(|one| one.key.version)
    }

    fn account_version(&self) -> u32 {
        self.0.history(USER).last().map_or(0, |one| one.public_key.version)
    }

    fn accepts(&self, copy: Unsigned<'_>, signature: &Signature) -> bool {
        let history = self.0.history(USER);
        let version = signature.account_key_version;
        let Some(key) = history.iter().find(|one| one.public_key.version == version) else {
            return false;
        };
        let statement = copy_statement(CopyStatement {
            owner: &copy.place.owner,
            gateway: &copy.place.gateway,
            artifact: &copy.place.artifact,
            revision: copy.revision,
            key: copy.key,
            account_key_version: version,
            details: copy.details,
            contents: &copy.contents.to_owned(),
        })
        .unwrap();
        let signature = from_text(&signature.signature).unwrap();
        signed_by(
            &from_text_32(&key.public_key.signing).unwrap(),
            &statement,
            &signature,
        )
    }
}

struct CopyTime(Arc<Time>);

impl CopyClock for CopyTime {
    fn now_ms(&self) -> u64 {
        self.0 .0.load(Ordering::SeqCst)
    }
}

struct Computer {
    time: Arc<Time>,
    root: tempfile::TempDir,
    key: GatewayPublicKey,
    vault: Arc<Vault>,
    window: VaultSession,
    connections: Arc<NessaCloudConnections>,
    cloud_audit: Arc<CloudHistory>,
    service: Arc<StandInDirectory>,
    names: Arc<Names>,
    keeper: Arc<AccountKeeper>,
    copies: Arc<CopyKeeper>,
    records: Arc<SqlCopies>,
    artifacts: ArtifactStore,
    copied: Arc<StoredArtifacts>,
    signed_in: Arc<SignedIn>,
    state: ProductRouteState,
    session: AuthenticatedSession,
    authority: Arc<Authority>,
}

fn passphrase() -> Passphrase {
    Passphrase::new("a disposable vault test passphrase".into()).unwrap()
}

fn window(vault: &Arc<Vault>) -> VaultSession {
    let caller = VaultCaller {
        principal: "person".into(),
        credential: "credential".into(),
    };
    vault.session(uuid::Uuid::new_v4().to_string(), caller)
}

impl Computer {
    async fn new(cloud: &Clouds, time: &Arc<Time>, seed: u8) -> Self {
        let root = tempfile::tempdir().unwrap();
        let wall = Arc::new(Wall);
        let files = EncryptedFileVault::new(root.path().join("vault"), Arc::new(VaultEntropy))
            .with_recovery(Arc::new(StandInDeviceKeys::default()), wall.clone());
        let vault_audit = FileAudit::new(root.path().join("vault-audit"), wall.clone());
        let vault = Vault::new(Arc::new(files), Arc::new(vault_audit), wall);
        let window = window(&vault);
        vault.create(&window.lease(), passphrase(), &[]).unwrap();

        let key = GatewayPublicKey::from_bytes([seed; 32]);
        let access = Arc::new(NessaCloudVaultAccess(vault.clone()));
        let cloud_audit = Arc::new(CloudHistory::default());
        let connection_store = Arc::new(VaultCloudConnectionStore(vault.clone()));
        let connections = Arc::new(NessaCloudConnections::new(
            access.clone(),
            connection_store.clone(),
            Arc::new(ConfiguredCloudEndpoint::new(config(), key)),
            Arc::new(Ed25519CloudTokenVerifier::from_config(&config())),
            Arc::new(NoCallbacks),
            cloud_audit.clone(),
            time.clone(),
        ));
        let signed_in = Arc::new(SignedIn::new(Arc::new(CloudSignIns {
            access,
            connections: connections.clone(),
        })));
        let watcher: Arc<dyn CloudConnectionWatcher> = signed_in.clone();
        connections.add_watcher(Arc::downgrade(&watcher));

        let store = Arc::new(EncryptedStore::new(
            root.path().join("nessa-cloud/account-key.db"),
            vault.clone(),
            Arc::new(OsEntropy),
        ));
        let codes = VaultCodes::new(vault.clone());
        let service = cloud.keys.directory(USER);
        let locks = Arc::new(CloudCopyLocks::default());
        let keys = Arc::new(AccountKeys::new(World {
            signed_in: signed_in.clone(),
            kept: store.clone(),
            people: store.clone(),
            keys_seen: store,
            codes: Arc::new(codes.clone()),
            services: Arc::new(AlwaysTo(service.clone())),
            copies: locks.clone(),
            readers: Arc::new(ReadersOnceKnown::default()),
            audit: Arc::new(DurableAccountKeyAudit::new(
                root.path().join("audit"),
                time.clone(),
            )),
            clock: Arc::new(KeyClock(time.clone())),
            entropy: Arc::new(OsEntropy),
        }));
        let keeper = Arc::new(AccountKeeper::new(keys, signed_in.clone()));
        let names = Arc::new(Names::default());
        let this = ThisDevice {
            machine: Arc::new(Named(Mutex::new(Some(format!("Laptop {seed}"))))),
            platform: "macos",
        };
        let devices = Arc::new(KnownDevices::new(
            this,
            names.clone(),
            HeldConnections {
                signed_in: signed_in.clone(),
                store: connection_store,
            },
            time.clone(),
        ));
        let artifacts = ArtifactStore::new(
            Arc::<MemoryRecords>::default(),
            Arc::<MemoryBytes>::default(),
        );
        let copied = Arc::new(StoredArtifacts::default());
        let base = config().pages_url;
        let kept = root.path().join("nessa-cloud");
        nessa_local_storage::create_directory(&kept).unwrap();
        let kept = kept.join("copies.sqlite3");
        let kept = SqlStore::sqlite(&kept, SCHEMA, Epoch::new(1).unwrap()).unwrap();
        let records = Arc::new(SqlCopies::new(kept));
        let ports = CopyPorts {
            sign_ins: Arc::new(CopySignIns {
                signed_in: signed_in.clone(),
                base: base.clone(),
            }),
            service: Arc::new(WhileSignedIn {
                service: cloud.copies.clone(),
                signed_in: signed_in.clone(),
            }),
            keys: Arc::new(AccountCopyKeys::new(keeper.clone())),
            source: copied.clone(),
            store: records.clone(),
            clock: Arc::new(CopyTime(time.clone())),
            entropy: Arc::new(OsEntropy),
        };
        let copies = Arc::new(CopyKeeper::new(ports, devices.clone(), signed_in.clone(), base));
        locks.bind(&copies.copies);
        let departure: Arc<dyn CloudDeparture> = copies.clone();
        connections.add_departure(Arc::downgrade(&departure));
        let watcher: Arc<dyn CloudConnectionWatcher> = copies.clone();
        connections.add_watcher(Arc::downgrade(&watcher));

        let (state, authority) = fixture(MembershipRole::Admin);
        *authority.snapshot.lock().unwrap() = snapshot_with(
            MembershipRole::Admin,
            MembershipStatus::Active,
            &["credential.manage"],
        );
        let session = authenticate(&state).await;
        let mut state = state.with_account_key(Arc::new(AccountKeyRoutes {
            keeper: keeper.clone(),
            codes,
            devices,
        }));
        state = state.with_copies(copies.clone());
        state.accounts.vault_lease = Some(window.lease());
        Self {
            time: time.clone(),
            root,
            key,
            vault,
            window,
            connections,
            cloud_audit,
            service,
            names,
            keeper,
            copies,
            records,
            artifacts,
            copied,
            signed_in,
            state,
            session,
            authority,
        }
    }

    async fn is_used_by_a_colleague(&mut self) {
        let colleague = PrincipalId::new("colleague").unwrap();
        self.authority
            .target_principal
            .lock()
            .unwrap()
            .insert("credential".into(), colleague);
        self.session = authenticate(&self.state).await;
        assert_eq!(self.session.context().principal_id().as_str(), "colleague");
    }

    async fn signs_in(&self) {
        let seconds = NOW_MS / 1000 + 86_400;
        let account =
            CloudAccount::new(USER.into(), None, None, CloudTier::Free, seconds).unwrap();
        let connection = VerifiedCloudConnection::new(
            account,
            self.key,
            "https://eu1.hooks.nessalabs.ai".into(),
            AdmissionToken::new("admission.token".into()).unwrap(),
        )
        .unwrap()
        .with_account_token(Some(AccountToken::new(TOKEN.into()).unwrap()))
        .with_signed_in_by(self.session.context().principal_id().as_str().to_owned());
        let generation = self.vault.unlocked_generation().unwrap();
        VaultCloudConnectionStore(self.vault.clone())
            .save(generation, &connection)
            .await
            .unwrap();
        self.signed_in.connection_changed();
        self.copies.connection_changed();
    }

    fn makes_a_code(&self) -> String {
        let lease = self.window.lease();
        let written = self.vault.make_recovery_code(&lease).unwrap();
        let written = written.written().to_string();
        let typed = RecoveryCode::read(&written).unwrap();
        self.vault.confirm_recovery_code(&lease, &typed).unwrap();
        written
    }

    async fn answers(&self, method: &str, params: Value) -> Value {
        let mut frame = request("asked", method);
        frame.params = params;
        let answer = dispatch(&self.state, &self.session, frame).await;
        serde_json::to_value(answer).unwrap()
    }

    async fn asks(&self, method: &str, params: Value) -> Value {
        let answer = self.answers(method, params).await;
        assert_eq!(answer["ok"], true, "{method}: {answer}");
        answer["payload"].clone()
    }

    async fn refuses(&self, method: &str, params: Value) -> String {
        let answer = self.answers(method, params).await;
        assert_eq!(answer["ok"], false, "{method}: {answer}");
        answer["error"]["code"].as_str().unwrap().to_owned()
    }

    async fn settles(&self) {
        let keys = self.keeper.keys();
        for _ in 0..20 {
            if keys.keep_up().await.unwrap() == Upkept::Resting {
                break;
            }
        }
        assert_eq!(self.state().await["state"], "ready");
    }

    async fn state(&self) -> Value {
        self.asks("accountKey.status", json!({})).await
    }

    fn device(&self) -> String {
        self.key.device_id()
    }

    fn records(&self) -> Vec<Value> {
        files(&self.root.path().join("audit"))
            .iter()
            .map(|path| serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap())
            .collect()
    }
}

fn files(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    entries.map(|entry| entry.unwrap().path()).collect()
}

async fn two_computers() -> (Computer, Computer, String) {
    let (_, first, second, code) = computers_and_clouds().await;
    (first, second, code)
}

async fn computers_and_clouds() -> (Clouds, Computer, Computer, String) {
    let time = Time::at(NOW_MS);
    let cloud = Clouds::at(&time);
    let first = Computer::new(&cloud, &time, 1).await;
    first.signs_in().await;
    let code = first.makes_a_code();
    let second = Computer::new(&cloud, &time, 2).await;
    second.signs_in().await;
    (cloud, first, second, code)
}

async fn has_a_key(computer: &Computer) {
    let made = computer
        .asks("accountKey.create", json!({"requestId": "make"}))
        .await;
    assert_eq!(made["requestId"], "make");
    assert_eq!(made["status"]["state"], "ready");
}

async fn shows_numbers(on: &Computer, new: &Computer) -> (String, String) {
    let asked = new
        .asks("accountKey.requestApproval", json!({"requestId": "ask"}))
        .await;
    let request = &asked["status"]["request"];
    assert_eq!(asked["status"]["state"], "waiting");
    assert_eq!(request["confirmed"], false);
    assert!(request.get("number").is_none());
    let approval = request["approvalId"].as_str().unwrap().to_owned();
    let first = on.asks("accountKey.approvals", json!({})).await;
    assert_eq!(first, json!({"approvals": [], "numberPending": true}));
    new.state().await;
    for _ in 0..3 {
        on.asks("accountKey.approvals", json!({})).await;
        new.state().await;
    }
    let shown = new.state().await["request"]["number"].clone();
    (approval, shown.as_str().unwrap().to_owned())
}

async fn lets_in(on: &Computer, new: &Computer) {
    let (approval, number) = shows_numbers(on, new).await;
    let said = json!({"requestId": "yes", "approvalId": approval, "number": number});
    new.asks("accountKey.confirmRequest", said.clone()).await;
    on.asks("accountKey.approve", said).await;
    assert_eq!(new.state().await["state"], "changing");
    new.settles().await;
}

async fn has_code(on: &Computer, method: &str, params: Value, code: &str) {
    assert_eq!(on.refuses(method, params).await, code, "{method}");
}
