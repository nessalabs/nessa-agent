use crate::workspaces::{
    application::{
        BoxCloud, BoxFuture, BoxHomes, BoxSetup, BoxTiming, CloudBoxAudit, CloudBoxAuditEvent,
        CloudBoxBackend, CloudBoxStore, CloudBoxes, GatewayProbe, SetUp, Settings,
    },
    domain::{
        BoatConnection, BoatGrant, Cloud, CloudBoxEnrollment, CloudBoxError, CloudBoxId,
        CloudBoxName, CloudBoxRecord, CloudBoxState, CloudBoxUrl, CloudConnection, Failure,
        MadeFor, MadeFrom, PublicOrigin,
    },
};
use async_trait::async_trait;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use workspace_sdk::{
    domain::machines::{
        Lifetime, Limits, MachineError, MachineKey, MachineRequest, MachineState, Made, Proven,
        StopReason,
    },
    ports::{IConnection, IMachineCloud, IMachines, Seen, SocketForward, Submitted},
    providers::CloudMachines,
    testing::{IContractCloud, MemoryRetiredKeys, StandInCloud, Step, Trouble},
};
use zeroize::Zeroizing;

pub(crate) const WHO: &str = "owner";
pub(crate) const TUNNEL: &str = "wss://box.trycloudflare.com/";

#[derive(Default)]
pub(crate) struct Store {
    pub(crate) records: Mutex<BTreeMap<String, CloudBoxRecord>>,
    pub(crate) history: Mutex<Vec<CloudBoxRecord>>,
    pub(crate) fails_after: Mutex<Option<usize>>,
}

impl CloudBoxStore for Store {
    fn list(&self) -> Result<Vec<CloudBoxRecord>, CloudBoxError> {
        Ok(self.records.lock().unwrap().values().cloned().collect())
    }
    fn read(&self, box_id: &CloudBoxId) -> Result<Option<CloudBoxRecord>, CloudBoxError> {
        Ok(self.records.lock().unwrap().get(box_id.as_str()).cloned())
    }
    fn save(&self, record: &CloudBoxRecord) -> Result<(), CloudBoxError> {
        let mut left = self.fails_after.lock().unwrap();
        match left.as_mut() {
            Some(0) => return Err(CloudBoxError::RecordUnavailable("disk full".into())),
            Some(left) => *left -= 1,
            None => {}
        }
        self.records
            .lock()
            .unwrap()
            .insert(record.box_id.as_str().to_owned(), record.clone());
        self.history.lock().unwrap().push(record.clone());
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Audit {
    pub(crate) events: Mutex<Vec<CloudBoxAuditEvent>>,
    pub(crate) refuses: Mutex<Option<&'static str>>,
}

impl CloudBoxAudit for Audit {
    fn record(&self, event: &CloudBoxAuditEvent) -> Result<(), CloudBoxError> {
        if *self.refuses.lock().unwrap() == Some(event.action.as_str()) {
            return Err(CloudBoxError::RecordUnavailable("audit full".into()));
        }
        self.events.lock().unwrap().push(event.clone());
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Helper {
    pub(crate) no_release: AtomicBool,
    pub(crate) install_fails: AtomicBool,
    pub(crate) start_fails: AtomicBool,
    pub(crate) busy: AtomicBool,
    pub(crate) installed: AtomicUsize,
    pub(crate) enrolled: AtomicUsize,
    pub(crate) started: AtomicUsize,
    pub(crate) reopened: AtomicUsize,
}

#[async_trait]
impl BoxSetup for Helper {
    async fn check(&self) -> Result<(), CloudBoxError> {
        match self.no_release.load(Ordering::SeqCst) {
            true => Err(CloudBoxError::SetupFailed("no release".into())),
            false => Ok(()),
        }
    }
    async fn install(&self, _machine: &dyn IConnection, _: MadeFor) -> Result<(), CloudBoxError> {
        if self.install_fails.load(Ordering::SeqCst) {
            return Err(CloudBoxError::SetupFailed("no room".into()));
        }
        self.installed.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    async fn enroll(&self, _machine: &dyn IConnection) -> Result<SetUp, CloudBoxError> {
        let turn = self.enrolled.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(SetUp {
            url: CloudBoxUrl::new(TUNNEL)?,
            credential: Zeroizing::new(format!("credential-{turn}")),
        })
    }
    async fn start(&self, _machine: &dyn IConnection) -> Result<CloudBoxUrl, CloudBoxError> {
        if self.start_fails.load(Ordering::SeqCst) {
            return Err(CloudBoxError::SetupFailed("no answer".into()));
        }
        self.started.fetch_add(1, Ordering::SeqCst);
        CloudBoxUrl::new(TUNNEL)
    }
    async fn drain(&self, _machine: &dyn IConnection) -> Result<bool, CloudBoxError> {
        Ok(!self.busy.load(Ordering::SeqCst))
    }
    async fn reopen(&self, _machine: &dyn IConnection) -> Result<(), CloudBoxError> {
        self.reopened.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn port(&self) -> Option<u16> {
        Some(7420)
    }
}

pub(crate) struct Opens(pub(crate) AtomicBool);
impl GatewayProbe for Opens {
    fn opens<'a>(&'a self, _url: &'a CloudBoxUrl) -> BoxFuture<'a, bool> {
        Box::pin(async { self.0.load(Ordering::SeqCst) })
    }
}

pub(crate) struct Home(pub(crate) CloudBoxId);
impl BoxHomes for Home {
    fn is_home<'a>(&'a self, box_id: &'a CloudBoxId) -> BoxFuture<'a, Result<bool, CloudBoxError>> {
        Box::pin(async move { Ok(*box_id == self.0) })
    }
}

#[derive(Clone)]
pub(crate) struct Boat {
    pub(crate) inner: StandInCloud,
    pub(crate) reads_as: Arc<Mutex<VecDeque<MachineState>>>,
    pub(crate) stops: Arc<AtomicUsize>,
    pub(crate) limits: Arc<Mutex<Option<Limits>>>,
    pub(crate) unlabelled: Arc<Mutex<BTreeSet<String>>>,
    pub(crate) deletes_later: Arc<AtomicBool>,
    pub(crate) ends: Arc<Mutex<Vec<Lifetime>>>,
}

impl Boat {
    fn as_labelled(&self, mut seen: Seen) -> Seen {
        if self.unlabelled.lock().unwrap().contains(&seen.id) {
            seen.key = None;
        }
        seen
    }
}

#[async_trait]
impl IMachineCloud for Boat {
    fn limits(&self) -> Limits {
        let set = self.limits.lock().unwrap().clone();
        set.unwrap_or_else(|| self.inner.limits())
    }
    async fn prepare(&self, request: &MachineRequest) -> Result<(), MachineError> {
        self.inner.prepare(request).await
    }
    async fn find(&self, key: &MachineKey) -> Result<Vec<Seen>, MachineError> {
        let seen = self.inner.find(key).await?.into_iter();
        Ok(seen
            .map(|seen| self.as_labelled(seen))
            .filter(|seen| seen.key.is_some())
            .collect())
    }
    async fn read(&self, id: &str) -> Result<Option<Seen>, MachineError> {
        let mut seen = self.inner.read(id).await?;
        if let (Some(seen), Some(state)) = (&mut seen, self.reads_as.lock().unwrap().pop_front()) {
            seen.state = state;
        }
        Ok(seen.map(|seen| self.as_labelled(seen)))
    }
    async fn list(&self) -> Result<Vec<Seen>, MachineError> {
        let seen = self.inner.list().await?.into_iter();
        Ok(seen.map(|seen| self.as_labelled(seen)).collect())
    }
    async fn submit(
        &self,
        request: &MachineRequest,
        key: &MachineKey,
    ) -> Result<Submitted<Made>, MachineError> {
        self.ends.lock().unwrap().push(request.lifetime());
        self.inner.submit(request, key).await
    }
    async fn adopt(
        &self,
        request: &MachineRequest,
        key: &MachineKey,
        id: &str,
    ) -> Result<Made, MachineError> {
        self.inner.adopt(request, key, id).await
    }
    async fn ready(
        &self,
        request: &MachineRequest,
        id: &str,
        proven: &Proven,
    ) -> Result<(), MachineError> {
        self.ends.lock().unwrap().push(request.lifetime());
        self.inner.ready(request, id, proven).await
    }
    async fn stop(&self, id: &str, reason: StopReason) -> Result<(), MachineError> {
        self.stops.fetch_add(1, Ordering::SeqCst);
        self.inner.stop(id, reason).await
    }
    async fn delete(&self, id: &str) -> Result<(), MachineError> {
        if self.deletes_later.load(Ordering::SeqCst) {
            return Ok(());
        }
        self.inner.delete(id).await
    }
    async fn connect(
        &self,
        id: &str,
        forward: Option<SocketForward>,
    ) -> Result<Arc<dyn IConnection>, MachineError> {
        self.inner.connect(id, forward).await
    }
}

pub(crate) struct Clouds {
    pub(crate) boat: Boat,
    pub(crate) retired: Arc<MemoryRetiredKeys>,
    pub(crate) address: Mutex<Option<&'static str>>,
}

#[async_trait]
impl BoxCloud for Clouds {
    async fn validate(&self, _connection: &CloudConnection) -> Result<(), Failure> {
        Ok(())
    }
    fn machines(
        &self,
        _connection: &CloudConnection,
        _made_from: &MadeFrom,
    ) -> Result<Arc<dyn IMachines>, MachineError> {
        let machines = CloudMachines::builder(self.boat.clone(), self.retired.clone()).build()?;
        Ok(Arc::new(machines))
    }
    fn new_box(&self, connection: &CloudConnection) -> MadeFrom {
        connection.new_box(Some("stand-in@1"))
    }
    async fn publish(
        &self,
        _connection: &CloudConnection,
        _id: &str,
        _port: u16,
    ) -> Result<Option<PublicOrigin>, MachineError> {
        match *self.address.lock().unwrap() {
            Some(address) => PublicOrigin::secure(address)
                .map(Some)
                .map_err(|_| MachineError::Provider),
            None => Ok(None),
        }
    }
}

pub(crate) struct Vault(pub(crate) Mutex<Result<CloudConnection, Failure>>);

#[async_trait]
impl Settings for Vault {
    async fn read(&self) -> Result<CloudConnection, Failure> {
        self.0.lock().unwrap().clone()
    }
    fn generation(&self) -> Result<u64, Failure> {
        Ok(0)
    }
    async fn save(&self, _generation: u64, _connection: CloudConnection) -> Result<(), Failure> {
        Ok(())
    }
    async fn clear(&self) -> Result<(), Failure> {
        Ok(())
    }
}

pub(crate) fn with_key(token: &str) -> CloudConnection {
    let connection = BoatConnection::new(token.into(), "nessa".into(), "image".into()).unwrap();
    CloudConnection::Boat(connection)
}

pub(crate) fn signed_in(login: &str) -> CloudConnection {
    let connection = BoatConnection::new("token".into(), "nessa".into(), "image".into()).unwrap();
    let grant = BoatGrant::new("refresh".into(), 1, login.into()).unwrap();
    CloudConnection::Boat(connection.with_grant(grant))
}

pub(crate) struct World {
    pub(crate) boxes: Arc<CloudBoxes>,
    pub(crate) store: Arc<Store>,
    pub(crate) audit: Arc<Audit>,
    pub(crate) helper: Arc<Helper>,
    pub(crate) probe: Arc<Opens>,
    pub(crate) clouds: Arc<Clouds>,
    pub(crate) vault: Arc<Vault>,
    pub(crate) machine_stops_after: Lifetime,
}

impl World {
    pub(crate) fn new() -> Self {
        let clouds = Arc::new(Clouds {
            boat: Boat {
                inner: StandInCloud::new(),
                reads_as: Arc::default(),
                stops: Arc::default(),
                limits: Arc::default(),
                unlabelled: Arc::default(),
                deletes_later: Arc::default(),
                ends: Arc::default(),
            },
            retired: Arc::default(),
            address: Mutex::default(),
        });
        let vault = Arc::new(Vault(Mutex::new(Ok(signed_in("saurav")))));
        let (store, audit, helper) = (Arc::default(), Arc::default(), Arc::default());
        let probe = Arc::new(Opens(AtomicBool::new(true)));
        let mut world = Self {
            boxes: Arc::new(CloudBoxes::new(
                Vec::new(),
                Arc::new(Store::default()),
                Arc::new(Helper::default()),
                probe.clone(),
                Arc::new(Audit::default()),
            )),
            store,
            audit,
            helper,
            probe,
            clouds,
            vault,
            machine_stops_after: Lifetime::Unlimited,
        };
        world.restart();
        world
    }

    pub(crate) fn restart(&mut self) {
        self.restart_with(Duration::from_millis(80));
    }

    pub(crate) fn restart_with(&mut self, between_sweeps: Duration) {
        let backend = CloudBoxBackend {
            cloud: Cloud::Boat,
            settings: self.vault.clone(),
            machines: self.clouds.clone(),
        };
        self.boxes = Arc::new(
            CloudBoxes::new(
                vec![backend],
                self.store.clone(),
                self.helper.clone(),
                self.probe.clone(),
                self.audit.clone(),
            )
            .with_timing(BoxTiming {
                stop_deadline: Duration::from_millis(500),
                settle_poll: Duration::from_millis(1),
                ask_again: Duration::from_millis(1),
                after_removal: Duration::from_millis(20),
                between_sweeps,
                machine_stops_after: self.machine_stops_after,
            }),
        );
    }

    pub(crate) fn connect(&self, connection: CloudConnection) {
        *self.vault.0.lock().unwrap() = Ok(connection);
    }

    pub(crate) async fn create(
        &self,
        id: &CloudBoxId,
    ) -> Result<CloudBoxEnrollment, CloudBoxError> {
        let name = CloudBoxName::new("Cloud Box").unwrap();
        self.boxes.create(id.clone(), name, Cloud::Boat, WHO).await
    }

    pub(crate) async fn made() -> (Self, CloudBoxId) {
        let world = Self::new();
        let id = box_id(1);
        world.create(&id).await.unwrap();
        (world, id)
    }

    pub(crate) fn trouble(&self, step: Step, trouble: Trouble) {
        self.clouds.boat.inner.trouble(step, trouble);
    }

    pub(crate) fn trouble_times(&self, times: usize, step: Step, trouble: Trouble) {
        for _ in 0..times {
            self.trouble(step, trouble);
        }
    }

    pub(crate) fn billed(&self) -> Vec<(String, Option<MachineKey>)> {
        self.clouds.boat.inner.billed()
    }

    pub(crate) fn record(&self, id: &CloudBoxId) -> CloudBoxRecord {
        self.store.read(id).unwrap().unwrap()
    }

    pub(crate) fn own(&self, id: &CloudBoxId) -> String {
        self.record(id).life.machine().unwrap().id.clone()
    }

    pub(crate) fn past_the_deadline(&self, id: &CloudBoxId) {
        let mut record = self.record(id);
        record.updated_at_ms = 0;
        self.store.save(&record).unwrap();
    }

    pub(crate) fn lose_label(&self, machine: &str) {
        let unlabelled = &self.clouds.boat.unlabelled;
        unlabelled.lock().unwrap().insert(machine.to_owned());
    }

    pub(crate) fn state(&self, id: &CloudBoxId) -> CloudBoxState {
        self.record(id).state()
    }

    pub(crate) fn states(&self) -> Vec<CloudBoxState> {
        let history = self.store.history.lock().unwrap();
        let mut states: Vec<_> = history.iter().map(CloudBoxRecord::state).collect();
        states.dedup();
        states
    }

    pub(crate) fn actions(&self) -> Vec<&'static str> {
        let events = self.audit.events.lock().unwrap();
        events.iter().map(|event| event.action.as_str()).collect()
    }

    pub(crate) fn event(&self, action: &str) -> CloudBoxAuditEvent {
        let events = self.audit.events.lock().unwrap();
        events
            .iter()
            .rfind(|event| event.action.as_str() == action)
            .cloned()
            .unwrap_or_else(|| panic!("nothing said {action}"))
    }
}

pub(crate) fn box_id(number: u8) -> CloudBoxId {
    CloudBoxId::parse(format!("11111111-2222-3333-4444-5555555555{number:02}")).unwrap()
}
