use super::front::{signed_in as the_person, Front};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeeper, AccountKeys, Holding, SignedIn, Upkept, World,
};
use nessa_account_key::infrastructure::cloud::CloudCalls;
use nessa_account_key::infrastructure::stand_in::{
    AlwaysTo, Fault, StandInDirectory, StandInKeyService,
};
use nessa_account_key::infrastructure::{
    os::OsEntropy, sqlite::EncryptedStore, vault_codes::VaultCodes,
};
use nessa_artifacts::application::ArtifactStore;
use nessa_artifacts::infrastructure::{MemoryBytes, MemoryRecords};
use nessa_cloud_sealing::{copy_statement, from_text, from_text_32, signed_by, CopyStatement};
use nessa_copies::application::{CopyClock, CopyPorts, Signature, Turn, Unsigned};
use nessa_copies::infrastructure::{CloudCopies, SqlCopies, SCHEMA};
use nessa_copies::stand_ins::{KeyRecords, StandInCloud};
use nessa_data::{Epoch, SqlStore};
use nessa_vault::application::{
    Caller as VaultCaller, Clock as VaultClock, ObservationClock, Session as VaultSession, Vault,
};
use nessa_vault::domain::{Failure, Passphrase, RecoveryCode};
use nessa_vault::infrastructure::{EncryptedFileVault, FileAudit, OsEntropy as VaultEntropy};
use nessa_vault::test_support::StandInDeviceKeys;

use nessa_cloud_client::stand_in::StandInCloud as StandInDevices;
use nessa_cloud_client::{CallError, CloudClient, DeviceToken, ServiceAddress, SystemEntropy};
use nessa_cloud_contract::{Device, DeviceKind, DeviceList};

use crate::nessa_cloud::account_key::application::KnownDevices;
use crate::nessa_cloud::account_key::infrastructure::{
    CopiesAndPages, DurableAccountKeyAudit, KeyClock, ReadersOnceKnown,
};
use crate::nessa_cloud::application::{
    AuditUnavailable, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCallbackPage,
    CloudCallbackQuery, CloudCaller, CloudConnectionWatcher, CloudDeparture, CloudSignInStore,
    CloudSignInView, CloudSignIns, CloudStatusView, ConnectionParts, DeviceIdentities,
    HeldConnections, NessaCloudConnections,
};
use crate::nessa_cloud::copies::application::CopyKeeper;
use crate::nessa_cloud::copies::infrastructure::{
    AccountCopyKeys, CloudCopyLocks, CopySignIns, StoredArtifacts,
};
use crate::nessa_cloud::directory::application::{AccountDevices, DeviceRemover, NewDescription};
use crate::nessa_cloud::infrastructure::{
    NessaCloudVaultAccess, VaultDeviceIdentities, VaultSignIns,
};
use crate::nessa_cloud::seat::{knows_accounts, Callbacks, Named, Time, NOW_MS};
use crate::AccountKeyParts;
use nessa_auth_ports::application::session::AuthenticatedSession;
use serde_json::{json, Value};

const USER: &str = "maya";

mod account_key;
mod copies;

#[path = "../../../../nessa-copies/tests/copies/served.rs"]
mod served;

mod world {
    use std::sync::Arc;

    use nessa_cloud_client::{CallError, CloudRequest, SignedCalls};
    use nessa_copies::application::{SignedIn, Span};

    struct NoCalls;

    #[async_trait::async_trait]
    impl SignedCalls for NoCalls {
        async fn send(&self, _: &CloudRequest) -> Result<Vec<u8>, CallError> {
            panic!("the service itself calls nobody")
        }
    }

    pub fn signed_in(account: &str, gateway: &str) -> SignedIn {
        SignedIn {
            account: account.into(),
            gateway: gateway.into(),
            calls: Arc::new(NoCalls),
            span: Span::default(),
        }
    }
}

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
    listed: Mutex<Vec<Device>>,
    asked: AtomicUsize,
    never_answers: AtomicBool,
    at_list: AtomicBool,
    reached: tokio::sync::Notify,
    go_on: tokio::sync::Notify,
}

impl Names {
    fn calls(&self, device: &str, name: &str) {
        *self.listed.lock().unwrap() = vec![Device {
            device: device.into(),
            sign_in: "sign_in_named".into(),
            revision: 1,
            kind: DeviceKind::Computer,
            name: name.into(),
            signing: String::new(),
            sealing: String::new(),
            reach: None,
            signed_in_at_ms: NOW_MS,
            seen_at_ms: NOW_MS,
        }];
    }
}

#[async_trait]
impl AccountDevices for Names {
    fn service_now_ms(&self) -> u64 {
        NOW_MS
    }

    async fn list(&self, _: &Arc<Holding>) -> Result<DeviceList, CallError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.never_answers.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        if self.at_list.load(Ordering::SeqCst) {
            self.reached.notify_one();
            self.go_on.notified().await;
        }
        Ok(DeviceList {
            account: USER.into(),
            devices: self.listed.lock().unwrap().clone(),
        })
    }

    async fn describe(&self, _: &Arc<Holding>, _: NewDescription<'_>) -> Result<Device, CallError> {
        unreachable!("only the directory describes a device")
    }

    async fn remove(&self, _: &Arc<Holding>, sign_in: &str) -> Result<(), CallError> {
        let mut listed = self.listed.lock().unwrap();
        listed.retain(|one| one.sign_in != sign_in);
        Ok(())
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
    events: Mutex<Vec<CloudAuditEvent>>,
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
        self.events.lock().unwrap().push(record.event.clone());
        Ok(())
    }
}

struct Clouds {
    devices: StandInDevices,
    keys: Arc<StandInKeyService>,
    copies: Arc<StandInCloud>,
}

impl Clouds {
    fn at(time: &Arc<Time>) -> Self {
        let keys = StandInKeyService::new(Arc::new(KeyClock(time.clone())), Arc::new(OsEntropy));
        let copies = Arc::new(StandInCloud::new(
            USER,
            Arc::new(RecordedKeys(keys.clone())),
        ));
        let address = ServiceAddress::read("https://service.example").unwrap();
        Self {
            devices: StandInDevices::routed(
                address,
                knows_accounts().merge(served::router(copies.clone())),
            ),
            keys,
            copies,
        }
    }
}

struct RecordedKeys(Arc<StandInKeyService>);

impl KeyRecords for RecordedKeys {
    fn newest(&self, key: &str) -> Option<u32> {
        self.0.versions(key).last().map(|one| one.key.version)
    }

    fn account_version(&self) -> u32 {
        self.0
            .history(USER)
            .last()
            .map_or(0, |one| one.public_key.version)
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
    device: String,
    devices: StandInDevices,
    callbacks: Arc<Callbacks>,
    vault: Arc<Vault>,
    window: VaultSession,
    connections: Arc<NessaCloudConnections>,
    cloud_audit: Arc<CloudHistory>,
    service: Arc<StandInDirectory>,
    names: Arc<Names>,
    keeper: Arc<AccountKeeper>,
    copies: Arc<CopyKeeper>,
    things: Arc<CopiesAndPages>,
    records: Arc<SqlCopies>,
    artifacts: ArtifactStore,
    copied: Arc<StoredArtifacts>,
    signed_in: Arc<SignedIn>,
    front: Front,
    session: AuthenticatedSession,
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

        let access = Arc::new(NessaCloudVaultAccess(vault.clone()));
        let cloud_audit = Arc::new(CloudHistory::default());
        let callbacks = Arc::new(Callbacks::default());
        let identities = Arc::new(VaultDeviceIdentities::new(vault.clone()));
        let generation = vault.unlocked_generation().unwrap();
        let device = identities.own(generation).await.unwrap().device;
        let machine = Arc::new(Named(Mutex::new(Some(format!("Laptop {seed}")))));
        let address = ServiceAddress::read("https://service.example").unwrap();
        let client = CloudClient::builder(address, cloud.devices.clone()).tries(1);
        let client = client.build().unwrap();
        let calls = CloudCalls::new(client.clone());
        let connections = Arc::new(NessaCloudConnections::new(ConnectionParts {
            access: access.clone(),
            store: Arc::new(VaultSignIns(vault.clone())),
            identities,
            cloud: client,
            sign_in_page: "https://web.example/device".parse().unwrap(),
            machine: machine.clone(),
            callbacks: callbacks.clone(),
            audit: cloud_audit.clone(),
        }));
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
        service.asks_as(&device);
        let locks = Arc::new(CloudCopyLocks::default());
        let things = Arc::new(CopiesAndPages::new(locks.clone()));
        let keys = Arc::new(AccountKeys::new(World {
            signed_in: signed_in.clone(),
            kept: store.clone(),
            people: store.clone(),
            keys_seen: store,
            codes: Arc::new(codes.clone()),
            services: Arc::new(AlwaysTo(service.clone())),
            copies: locks.clone(),
            things: things.clone(),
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
        let devices = Arc::new(KnownDevices::new(
            machine,
            names.clone(),
            HeldConnections {
                signed_in: signed_in.clone(),
            },
            time.clone(),
        ));
        let artifacts = ArtifactStore::new(
            Arc::<MemoryRecords>::default(),
            Arc::<MemoryBytes>::default(),
        );
        let copied = Arc::new(StoredArtifacts::default());
        let kept = root.path().join("nessa-cloud");
        nessa_local_storage::create_directory(&kept).unwrap();
        let kept = kept.join("copies.sqlite3");
        let kept = SqlStore::sqlite(&kept, SCHEMA, Epoch::new(1).unwrap()).unwrap();
        let records = Arc::new(SqlCopies::new(kept));
        let ports = CopyPorts {
            sign_ins: Arc::new(CopySignIns {
                signed_in: signed_in.clone(),
                calls: calls.clone(),
            }),
            service: Arc::new(CloudCopies),
            keys: Arc::new(AccountCopyKeys::new(keeper.clone())),
            source: copied.clone(),
            store: records.clone(),
            clock: Arc::new(CopyTime(time.clone())),
            entropy: Arc::new(OsEntropy),
        };
        let copies = Arc::new(CopyKeeper::new(ports, devices.clone(), signed_in.clone()));
        locks.bind(&copies.copies);
        let departure: Arc<dyn CloudDeparture> = copies.clone();
        connections.add_departure(Arc::downgrade(&departure));
        let watcher: Arc<dyn CloudConnectionWatcher> = copies.clone();
        connections.add_watcher(Arc::downgrade(&watcher));

        if codes.lend(window.lease()) {
            keeper.looks_soon();
        }
        let account_key = Arc::new(AccountKeyParts {
            keeper: keeper.clone(),
            codes,
            devices,
            remover: Arc::new(DeviceRemover::new(
                names.clone(),
                cloud_audit.clone(),
                time.clone(),
            )),
        });
        let front = Front {
            account_key: Some(account_key),
            copies: Ok(copies.clone()),
            ..Front::default()
        };
        let session = the_person("person");
        Self {
            time: time.clone(),
            root,
            device,
            devices: cloud.devices.clone(),
            callbacks,
            vault,
            window,
            connections,
            cloud_audit,
            service,
            names,
            keeper,
            copies,
            things,
            records,
            artifacts,
            copied,
            signed_in,
            front,
            session,
        }
    }

    fn is_used_by_a_colleague(&mut self) {
        self.session = the_person("colleague");
        assert_eq!(self.session.context().principal_id().as_str(), "colleague");
    }

    async fn signs_in(&self) {
        let by = CloudCaller {
            principal_id: self.session.context().principal_id().as_str().to_owned(),
            ..cloud_caller()
        };
        let started = self.connections.start_sign_in(by).await.unwrap();
        let (CloudStatusView::Disconnected { sign_in }
        | CloudStatusView::Connected { sign_in, .. }) = started
        else {
            panic!("the vault is open");
        };
        let Some(CloudSignInView::Waiting { url, .. }) = sign_in else {
            panic!("the sign-in waits");
        };
        let page = url.parse().unwrap();
        let (state, answer) = self.devices.answer_page(USER, &page, &SystemEntropy);
        let answered = self.callbacks.hears(CloudCallbackQuery {
            state: Some(state),
            answer: Some(answer),
            error: None,
        });
        assert_eq!(answered.await, Some(CloudCallbackPage::Connected));
    }

    async fn token(&self) -> Option<DeviceToken> {
        let generation = self.vault.unlocked_generation().unwrap();
        let kept = VaultSignIns(self.vault.clone()).load(generation).await;
        kept.unwrap().current().map(|now| now.token.clone())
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
        self.front.answers(&self.session, method, params).await
    }

    async fn answers_step_by_step(&self, method: &str, params: Value) -> Value {
        let answers = self
            .front
            .answers_step_by_step(&self.session, method, params);
        answers.await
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
        self.asks("accountKey.getStatus", json!({})).await
    }

    fn device(&self) -> String {
        self.device.clone()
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
    let first = on.asks("accountKey.listApprovals", json!({})).await;
    assert_eq!(first, json!({"items": [], "numberPending": true}));
    new.state().await;
    for _ in 0..3 {
        on.asks("accountKey.listApprovals", json!({})).await;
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
