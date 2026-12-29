use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    Arc, Mutex as StdMutex,
};

use async_trait::async_trait;
use axum::{http::HeaderMap, routing::get, Json, Router};
use nessa_account_sign_in::{
    application::SignedIn, domain::DeviceKeys, infrastructure::cloud::CloudCalls,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_cloud_client::{
    stand_in::{StandInCloud, ACCOUNT_HEADER},
    CloudClient, DeviceToken, ServiceAddress, SystemEntropy,
};
use nessa_cloud_contract::Account;
use serde_json::Value;
use tokio::sync::{mpsc, oneshot, Notify};
use url::Url;

use crate::nessa_cloud::{
    application::{
        AuditUnavailable, CloudAccess, CloudAudit, CloudAuditEvent, CloudAuditRecord,
        CloudCallbackListener, CloudCallbackPage, CloudCallbackQuery, CloudCaller,
        CloudConnectionWatcher, CloudSignInStore, CloudSignInView, CloudSignIns, CloudStatusView,
        ConnectionParts, DeviceIdentities, DeviceIdentity, HeldConnections, NessaCloudConnections,
        PendingCloudCallback, StoreError,
    },
    domain::KeptSignIns,
    publish::SignedInAccounts,
    usage::infrastructure::CloudAccountRecord,
};

pub const NOW_MS: u64 = 1_765_400_000_000;
pub const DEVICE: &str = "device_0123456789abcdef0123456789abcdef";
pub const GENERATION: u64 = 7;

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

pub struct Access(AtomicU64);

impl Access {
    pub fn unlocks(&self, generation: u64) {
        self.0.store(generation, Ordering::SeqCst);
    }

    pub fn locks(&self) {
        self.unlocks(0);
    }
}

impl CloudAccess for Access {
    fn generation(&self) -> Option<u64> {
        let generation = self.0.load(Ordering::SeqCst);
        (generation != 0).then_some(generation)
    }
}

#[derive(Default)]
pub struct Kept {
    pub entries: StdMutex<HashMap<u64, KeptSignIns>>,
    pub fails_to_save: StdMutex<Option<StoreError>>,
    pub saves_and_says_no: AtomicBool,
    pub stops_at_load: AtomicUsize,
    pub reached: Notify,
    pub goes_on: Notify,
}

impl Kept {
    pub fn now(&self) -> KeptSignIns {
        let entries = self.entries.lock().unwrap();
        entries.get(&GENERATION).cloned().unwrap_or_default()
    }

    pub fn person(&self) -> Option<String> {
        self.now()
            .current()
            .map(|current| current.token.account().to_owned())
    }

    pub fn saves_no_more(&self, problem: StoreError) {
        *self.fails_to_save.lock().unwrap() = Some(problem);
    }
}

#[async_trait]
impl CloudSignInStore for Kept {
    async fn load(&self, generation: u64) -> Result<KeptSignIns, StoreError> {
        let load = self.stops_at_load.load(Ordering::SeqCst);
        self.stops_at_load
            .store(load.saturating_sub(1), Ordering::SeqCst);
        if load == 1 {
            self.reached.notify_one();
            self.goes_on.notified().await;
        }
        let entries = self.entries.lock().unwrap();
        Ok(entries.get(&generation).cloned().unwrap_or_default())
    }

    async fn save(&self, generation: u64, kept: &KeptSignIns) -> Result<(), StoreError> {
        if let Some(problem) = *self.fails_to_save.lock().unwrap() {
            return Err(problem);
        }
        let mut entries = self.entries.lock().unwrap();
        entries.insert(generation, kept.clone());
        if self.saves_and_says_no.load(Ordering::SeqCst) {
            return Err(StoreError::Unavailable);
        }
        Ok(())
    }
}

pub struct OneDevice(DeviceKeys);

#[async_trait]
impl DeviceIdentities for OneDevice {
    async fn own(&self, _: u64) -> Result<DeviceIdentity, StoreError> {
        Ok(DeviceIdentity {
            device: DEVICE.to_owned(),
            keys: self.0.clone(),
        })
    }
}

#[derive(Default)]
pub struct Audit {
    pub records: StdMutex<Vec<CloudAuditRecord>>,
    pub fail: AtomicBool,
    pub fail_connected: AtomicBool,
    pub fail_removed: AtomicBool,
}

impl Audit {
    pub fn events(&self) -> Vec<CloudAuditEvent> {
        let records = self.records.lock().unwrap();
        records.iter().map(|record| record.event.clone()).collect()
    }
}

#[async_trait]
impl CloudAudit for Audit {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        let is_connected = matches!(record.event, CloudAuditEvent::Connected { .. });
        let is_removed = matches!(record.event, CloudAuditEvent::DeviceRemoved { .. });
        if self.fail.load(Ordering::SeqCst)
            || (is_connected && self.fail_connected.load(Ordering::SeqCst))
            || (is_removed && self.fail_removed.load(Ordering::SeqCst))
        {
            return Err(AuditUnavailable);
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

type Arrival = (CloudCallbackQuery, oneshot::Sender<CloudCallbackPage>);

#[derive(Default)]
pub struct Callbacks(StdMutex<Vec<mpsc::Sender<Arrival>>>);

impl Callbacks {
    pub async fn hears(&self, query: CloudCallbackQuery) -> Option<CloudCallbackPage> {
        let sender = self.0.lock().unwrap().last().cloned()?;
        let (reply, page) = oneshot::channel();
        sender.send((query, reply)).await.ok()?;
        page.await.ok()
    }
}

struct Waiting(mpsc::Receiver<Arrival>);

#[async_trait]
impl CloudCallbackListener for Callbacks {
    async fn open(&self) -> std::io::Result<Box<dyn PendingCloudCallback>> {
        let (sender, arrivals) = mpsc::channel(4);
        self.0.lock().unwrap().push(sender);
        Ok(Box::new(Waiting(arrivals)))
    }
}

#[async_trait]
impl PendingCloudCallback for Waiting {
    fn return_to(&self) -> Url {
        "http://localhost:45123/nessa-cloud/callback"
            .parse()
            .unwrap()
    }

    async fn arrived(&mut self) -> Option<Arrival> {
        self.0.recv().await
    }
}

pub struct Named(pub StdMutex<Option<String>>);

impl nessa_device_pairing::application::MachineName for Named {
    fn machine_name(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
}

pub fn account_record(account: &str) -> Account {
    let examples: Value = serde_json::from_str(include_str!(
        "../../../nessa-cloud-contract/generated/examples.json"
    ))
    .unwrap();
    let mut answers = examples["accounts"].as_array().unwrap().iter();
    let mut record: Account = answers
        .find_map(|each| serde_json::from_value(each["answer"]["body"].clone()).ok())
        .expect("the contract shows an account");
    record.account = account.to_owned();
    record.name = Some(format!("Name of {account}"));
    record.email = Some(format!("{account}@example.com"));
    record.username = Some(account.to_owned());
    record.needs_username = false;
    record
}

pub fn knows_accounts() -> Router {
    let me = |headers: HeaderMap| async move {
        Json(account_record(headers[ACCOUNT_HEADER].to_str().unwrap()))
    };
    Router::new().route("/_api/v1/accounts/me", get(me))
}

pub struct Seat {
    pub service: StandInCloud,
    pub cloud: CloudClient,
    pub calls: CloudCalls,
    pub access: Arc<Access>,
    pub kept: Arc<Kept>,
    pub audit: Arc<Audit>,
    pub callbacks: Arc<Callbacks>,
    pub machine: Arc<Named>,
    pub clock: Arc<Time>,
    pub connections: Arc<NessaCloudConnections>,
    pub signed_in: Arc<SignedIn>,
}

pub fn caller(id: &str) -> CloudCaller {
    CloudCaller {
        organization_id: "org_main".into(),
        principal_id: format!("principal_{id}"),
        credential_id: format!("credential_{id}"),
    }
}

impl Seat {
    pub fn new() -> Self {
        Self::at(knows_accounts())
    }

    pub fn at(router: Router) -> Self {
        let address = ServiceAddress::read("https://service.example").unwrap();
        let service = StandInCloud::routed(address.clone(), router);
        let cloud = CloudClient::builder(address, service.clone()).tries(1);
        let cloud = cloud.build().unwrap();
        let access = Arc::new(Access(AtomicU64::new(GENERATION)));
        let kept = Arc::new(Kept::default());
        let audit = Arc::new(Audit::default());
        let callbacks = Arc::new(Callbacks::default());
        let machine = Arc::new(Named(StdMutex::new(Some("Ada’s MacBook Pro".into()))));
        let connections = Arc::new(NessaCloudConnections::new(ConnectionParts {
            access: access.clone(),
            store: kept.clone(),
            identities: Arc::new(OneDevice(DeviceKeys::random(&SystemEntropy).unwrap())),
            cloud: cloud.clone(),
            sign_in_page: "https://web.example/device".parse().unwrap(),
            machine: machine.clone(),
            callbacks: callbacks.clone(),
            audit: audit.clone(),
        }));
        let signed_in = Arc::new(SignedIn::new(Arc::new(CloudSignIns {
            access: access.clone(),
            connections: connections.clone(),
        })));
        let watcher: Arc<dyn CloudConnectionWatcher> = signed_in.clone();
        connections.add_watcher(Arc::downgrade(&watcher));
        Self {
            calls: CloudCalls::new(cloud.clone()),
            service,
            cloud,
            access,
            kept,
            audit,
            callbacks,
            machine,
            clock: Time::at(NOW_MS),
            connections,
            signed_in,
        }
    }

    pub async fn of(person: &str) -> Self {
        let seat = Self::new();
        seat.signs_in(person).await;
        seat.audit.records.lock().unwrap().clear();
        seat
    }

    pub fn held(&self) -> HeldConnections {
        HeldConnections {
            signed_in: self.signed_in.clone(),
        }
    }

    pub fn accounts(&self) -> Arc<SignedInAccounts> {
        let records = Arc::new(CloudAccountRecord(self.calls.clone()));
        Arc::new(SignedInAccounts::new(
            self.held(),
            self.calls.clone(),
            records,
        ))
    }

    pub async fn asks(&self, by: &str) -> Url {
        let started = self.connections.start_sign_in(caller(by)).await.unwrap();
        let (CloudStatusView::Disconnected { sign_in }
        | CloudStatusView::Connected { sign_in, .. }) = started
        else {
            panic!("the vault is open");
        };
        match sign_in {
            Some(CloudSignInView::Waiting { url, .. }) => url.parse().unwrap(),
            other => panic!("expected a sign-in that waits, not {other:?}"),
        }
    }

    pub fn answer(&self, person: &str, page: &Url) -> CloudCallbackQuery {
        let (state, answer) = self.service.answer_page(person, page, &SystemEntropy);
        CloudCallbackQuery {
            state: Some(state),
            answer: Some(answer),
            error: None,
        }
    }

    pub async fn finishes(&self, person: &str, page: &Url) -> CloudCallbackPage {
        let answer = self.answer(person, page);
        self.callbacks
            .hears(answer)
            .await
            .expect("it is waited for")
    }

    pub async fn signs_in(&self, person: &str) -> DeviceToken {
        let page = self.asks("owner").await;
        assert_eq!(
            self.finishes(person, &page).await,
            CloudCallbackPage::Connected
        );
        self.token().expect("signed in")
    }

    pub fn token(&self) -> Option<DeviceToken> {
        self.kept.now().current().map(|now| now.token.clone())
    }

    pub async fn works_with(&self) -> Option<DeviceToken> {
        let holding = self.held().holds().await.unwrap()?;
        Some(holding.pass().token())
    }

    pub fn people_at_the_service(&self, people: &[&str]) -> Vec<usize> {
        let devices = people.iter().map(|person| self.service.devices_of(person));
        devices.map(|rows| rows.len()).collect()
    }
}
