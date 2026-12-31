use super::front::{signed_in as the_person, Front};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_sign_in::application::{Holding, SignedIn};
use nessa_account_sign_in::infrastructure::cloud::CloudCalls;
use nessa_account_sign_in::infrastructure::os::OsEntropy;
use nessa_artifacts::application::ArtifactStore;
use nessa_artifacts::infrastructure::{MemoryBytes, MemoryRecords};
use nessa_copies::application::{CopyPorts, Turn};
use nessa_copies::infrastructure::{CloudCopies, SqlCopies, SCHEMA};
use nessa_copies::stand_ins::StandInCloud;
use nessa_data::{Epoch, SqlStore};
use nessa_timer::{OsEntropy as VaultEntropy, WallClock};
use nessa_vault::application::{
    Caller as VaultCaller, Clock as VaultClock, ObservationClock, Session as VaultSession, Vault,
};
use nessa_vault::domain::{Failure, Passphrase};
use nessa_vault::infrastructure::{EncryptedFileVault, FileAudit};
use nessa_vault::test_support::StandInDeviceKeys;

use nessa_cloud_client::stand_in::StandInCloud as StandInDevices;
use nessa_cloud_client::{CallError, CloudClient, DeviceToken, ServiceAddress, SystemEntropy};
use nessa_cloud_contract::{Device, DeviceKind, DeviceList};

use crate::nessa_cloud::application::{
    AuditUnavailable, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCallbackPage,
    CloudCallbackQuery, CloudCaller, CloudConnectionWatcher, CloudDeparture, CloudSignInStore,
    CloudSignInView, CloudSignIns, CloudStatusView, ConnectionParts, DeviceIdentities,
    HeldConnections, NessaCloudConnections,
};
use crate::nessa_cloud::copies::application::CopyKeeper;
use crate::nessa_cloud::copies::infrastructure::{CopySignIns, StoredArtifacts};
use crate::nessa_cloud::directory::application::{
    AccountDevices, DeviceRemover, KnownDevices, NewDescription,
};
use crate::nessa_cloud::infrastructure::{
    NessaCloudVaultAccess, VaultDeviceIdentities, VaultSignIns,
};
use crate::nessa_cloud::seat::{knows_accounts, Callbacks, Named, Time, NOW_MS};
use crate::DevicesParts;
use nessa_auth_ports::application::session::AuthenticatedSession;
use serde_json::{json, Value};

const USER: &str = "maya";

mod copies;
mod devices;

#[path = "../../../../nessa-copies/tests/copies/served.rs"]
mod served;

mod world {
    use std::sync::Arc;

    use nessa_cloud_client::{CallError, CloudRequest, SignedCalls};
    use nessa_copies::application::{SignedIn, Span};

    pub const ME: &str = super::USER;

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
        self.lists(device, name, NOW_MS);
    }

    fn lists(&self, device: &str, name: &str, signed_in_at_ms: u64) {
        let mut listed = self.listed.lock().unwrap();
        listed.retain(|one| one.device != device);
        listed.push(Device {
            device: device.into(),
            sign_in: format!("sign_in_of_{device}"),
            revision: 1,
            kind: DeviceKind::Computer,
            name: name.into(),
            signing: String::new(),
            sealing: String::new(),
            reach: None,
            signed_in_at_ms,
            seen_at_ms: NOW_MS,
        });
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
    copies: Arc<StandInCloud>,
}

impl Clouds {
    fn new() -> Self {
        let copies = Arc::new(StandInCloud::new(USER));
        let address = ServiceAddress::read("https://service.example").unwrap();
        Self {
            devices: StandInDevices::routed(
                address,
                knows_accounts().merge(served::router(copies.clone())),
            ),
            copies,
        }
    }
}

struct CopyTime(Arc<Time>);

impl WallClock for CopyTime {
    fn now_ms(&self) -> u64 {
        self.0 .0.load(Ordering::SeqCst)
    }
}

struct Computer {
    time: Arc<Time>,
    _root: tempfile::TempDir,
    device: String,
    devices: StandInDevices,
    callbacks: Arc<Callbacks>,
    vault: Arc<Vault>,
    window: VaultSession,
    connections: Arc<NessaCloudConnections>,
    cloud_audit: Arc<CloudHistory>,
    names: Arc<Names>,
    copies: Arc<CopyKeeper>,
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
            source: copied.clone(),
            store: records.clone(),
            clock: Arc::new(CopyTime(time.clone())),
            entropy: Arc::new(OsEntropy),
        };
        let copies = Arc::new(CopyKeeper::new(ports, devices.clone(), signed_in.clone()));
        copied.wake_on_bind(Arc::downgrade(&copies.copies));
        let departure: Arc<dyn CloudDeparture> = copies.clone();
        connections.add_departure(Arc::downgrade(&departure));
        let watcher: Arc<dyn CloudConnectionWatcher> = copies.clone();
        connections.add_watcher(Arc::downgrade(&watcher));

        let devices = Arc::new(DevicesParts {
            signed_in: signed_in.clone(),
            devices,
            remover: Arc::new(DeviceRemover::new(
                names.clone(),
                cloud_audit.clone(),
                time.clone(),
            )),
        });
        let front = Front {
            devices: Some(devices),
            copies: Ok(copies.clone()),
            ..Front::default()
        };
        let session = the_person("person");
        Self {
            time: time.clone(),
            _root: root,
            device,
            devices: cloud.devices.clone(),
            callbacks,
            vault,
            window,
            connections,
            cloud_audit,
            names,
            copies,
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

    fn device(&self) -> String {
        self.device.clone()
    }
}

async fn two_computers() -> (Clouds, Computer, Computer) {
    let time = Time::at(NOW_MS);
    let cloud = Clouds::new();
    let first = Computer::new(&cloud, &time, 1).await;
    first.signs_in().await;
    let second = Computer::new(&cloud, &time, 2).await;
    second.signs_in().await;
    (cloud, first, second)
}

async fn has_code(on: &Computer, method: &str, params: Value, code: &str) {
    assert_eq!(on.refuses(method, params).await, code, "{method}");
}
