use super::host::{Runtime, RuntimeFactory, StartError};
use async_trait::async_trait;
use nessa_deployment::application::OrgTenancy;
use nessa_deployment::DeploymentId;
use nessa_timer::clock;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::{oneshot, watch};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Phase {
    Starting,
    Ready,
    Stopping,
    Abandoning,
    Killing,
    Exited,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Signal {
    Healthy,
    Close,
    Deadline,
    Exited,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Act {
    Nothing,
    Started,
    Terminate,
    Kill,
    Failed,
    Lost,
    Stopped,
}

pub fn step(phase: Phase, signal: Signal) -> (Phase, Act) {
    match (phase, signal) {
        (Phase::Starting, Signal::Healthy) => (Phase::Ready, Act::Started),
        (Phase::Starting, Signal::Close | Signal::Deadline) => (Phase::Abandoning, Act::Kill),
        (Phase::Starting | Phase::Abandoning, Signal::Exited) => (Phase::Exited, Act::Failed),
        (Phase::Ready, Signal::Close) => (Phase::Stopping, Act::Terminate),
        (Phase::Ready, Signal::Exited) => (Phase::Exited, Act::Lost),
        (Phase::Stopping, Signal::Deadline) => (Phase::Killing, Act::Kill),
        (Phase::Stopping | Phase::Killing, Signal::Exited) => (Phase::Exited, Act::Stopped),
        _ => (phase, Act::Nothing),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Launch {
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub environment: Vec<(String, String)>,
    pub address: SocketAddr,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Timing {
    pub start: Duration,
    pub probe_every: Duration,
    pub grace: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            start: Duration::from_secs(120),
            probe_every: Duration::from_millis(250),
            grace: Duration::from_secs(30),
        }
    }
}

#[async_trait]
pub trait Process: Send + 'static {
    async fn exited(&mut self);

    fn terminate(&mut self);

    fn kill(&mut self);
}

#[async_trait]
pub trait Spawner: Send + Sync + 'static {
    async fn spawn(&self, launch: &Launch) -> Result<Box<dyn Process>, String>;
}

#[async_trait]
pub trait Probe: Send + Sync + 'static {
    async fn healthy(&self, address: SocketAddr) -> bool;
}

pub trait Launches: Send + Sync + 'static {
    fn launch(&self, tenancy: &OrgTenancy) -> Result<Launch, String>;
}

pub type Lost = Arc<dyn Fn(&DeploymentId, &Arc<ChildGateway>) + Send + Sync>;

pub struct ChildGateway {
    deployment: DeploymentId,
    address: SocketAddr,
    close: watch::Sender<bool>,
    ended: watch::Receiver<bool>,
}

impl ChildGateway {
    pub fn deployment(&self) -> &DeploymentId {
        &self.deployment
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn closing(&self) -> bool {
        *self.close.borrow() || *self.ended.borrow()
    }

    pub async fn gone(&self) {
        self.ended().await;
    }

    async fn ended(&self) {
        let mut ended = self.ended.clone();
        let _ = ended.wait_for(|ended| *ended).await;
    }
}

#[async_trait]
impl Runtime for ChildGateway {
    fn close(&self) {
        self.close.send_replace(true);
    }

    async fn stopped(&self) {
        self.ended().await;
    }
}

pub struct ChildFactory {
    spawner: Arc<dyn Spawner>,
    probe: Arc<dyn Probe>,
    launches: Arc<dyn Launches>,
    timing: Timing,
    lost: Arc<OnceLock<Lost>>,
    addresses: Arc<Mutex<HashSet<SocketAddr>>>,
}

const ADDRESS_TRIES: usize = 8;

struct Held {
    addresses: Arc<Mutex<HashSet<SocketAddr>>>,
    address: SocketAddr,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.addresses
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.address);
    }
}

impl ChildFactory {
    pub fn new(
        spawner: Arc<dyn Spawner>,
        probe: Arc<dyn Probe>,
        launches: Arc<dyn Launches>,
        timing: Timing,
    ) -> Self {
        Self {
            spawner,
            probe,
            launches,
            timing,
            lost: Arc::new(OnceLock::new()),
            addresses: Arc::default(),
        }
    }

    fn held(&self, tenancy: &OrgTenancy) -> Result<(Launch, Held), StartError> {
        for _ in 0..ADDRESS_TRIES {
            let launch = self.launches.launch(tenancy).map_err(StartError)?;
            let fresh = self
                .addresses
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(launch.address);
            if fresh {
                let held = Held {
                    addresses: self.addresses.clone(),
                    address: launch.address,
                };
                return Ok((launch, held));
            }
        }
        Err(StartError(format!(
            "no address for the gateway of {} that no other gateway of this cell holds",
            tenancy.deployment.as_str()
        )))
    }

    pub fn on_lost(&self, lost: Lost) {
        let _ = self.lost.set(lost);
    }
}

struct Drive {
    process: Box<dyn Process>,
    probe: Arc<dyn Probe>,
    address: SocketAddr,
    timing: Timing,
    close: watch::Receiver<bool>,
    started: Option<oneshot::Sender<bool>>,
    ended: watch::Sender<bool>,
    held: Held,
}

impl Drive {
    async fn signal(
        &mut self,
        phase: Phase,
        deadline: Option<tokio::time::Instant>,
        closed: bool,
    ) -> Signal {
        let probe = self.probe.clone();
        let address = self.address;
        let every = self.timing.probe_every;
        loop {
            tokio::select! {
                () = self.process.exited() => return Signal::Exited,
                () = async { clock::sleep_until(deadline.unwrap_or_else(clock::now)).await },
                    if deadline.is_some() => return Signal::Deadline,
                _ = self.close.wait_for(|close| *close), if !closed => return Signal::Close,
                healthy = async { clock::sleep(every).await; probe.healthy(address).await },
                    if phase == Phase::Starting => if healthy { return Signal::Healthy },
            }
        }
    }

    async fn run(mut self) {
        let mut phase = Phase::Starting;
        let mut deadline = Some(clock::now() + self.timing.start);
        let mut closed = false;
        while phase != Phase::Exited {
            let signal = self.signal(phase, deadline, closed).await;
            closed |= signal == Signal::Close;
            if signal == Signal::Deadline {
                deadline = None;
            }
            let (next, act) = step(phase, signal);
            phase = next;
            match act {
                Act::Started => {
                    deadline = None;
                    if let Some(started) = self.started.take() {
                        let _ = started.send(true);
                    }
                }
                Act::Terminate => {
                    deadline = Some(clock::now() + self.timing.grace);
                    self.process.terminate();
                }
                Act::Kill => {
                    deadline = None;
                    self.process.kill();
                }
                Act::Failed => {
                    if let Some(started) = self.started.take() {
                        let _ = started.send(false);
                    }
                }
                Act::Nothing | Act::Lost | Act::Stopped => {}
            }
        }
        drop(self.process);
        drop(self.held);
        self.ended.send_replace(true);
    }
}

#[async_trait]
impl RuntimeFactory<ChildGateway> for ChildFactory {
    async fn start(&self, tenancy: &OrgTenancy) -> Result<Arc<ChildGateway>, StartError> {
        let (launch, held) = self.held(tenancy)?;
        let process = self.spawner.spawn(&launch).await.map_err(StartError)?;
        let (close, closing) = watch::channel(false);
        let (ended, ending) = watch::channel(false);
        let (started, starting) = oneshot::channel();
        tokio::spawn(
            Drive {
                process,
                probe: self.probe.clone(),
                address: launch.address,
                timing: self.timing,
                close: closing,
                started: Some(started),
                ended,
                held,
            }
            .run(),
        );
        if !starting.await.unwrap_or(false) {
            return Err(StartError(format!(
                "the gateway of {} did not become healthy",
                tenancy.deployment.as_str()
            )));
        }
        let runtime = Arc::new(ChildGateway {
            deployment: tenancy.deployment.clone(),
            address: launch.address,
            close,
            ended: ending,
        });
        let lost = self.lost.clone();
        let watched = runtime.clone();
        tokio::spawn(async move {
            watched.ended().await;
            if let Some(lost) = lost.get() {
                lost(&watched.deployment, &watched);
            }
        });
        Ok(runtime)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::{DeploymentHost, Refusal, Slot};
    use nessa_deployment::application::{Revision, TenancyState, TenancyStore};
    use nessa_deployment::infrastructure::MemoryTenancy;
    use nessa_deployment::Epoch;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Mutex;
    use tokio::sync::Notify;

    const SIGNALS: [Signal; 4] = [
        Signal::Healthy,
        Signal::Close,
        Signal::Deadline,
        Signal::Exited,
    ];

    fn walk(phase: Phase, acts: &mut Vec<Act>, depth: usize, seen: &mut usize) {
        *seen += 1;
        let ends = acts
            .iter()
            .filter(|act| matches!(act, Act::Failed | Act::Lost | Act::Stopped))
            .count();
        let started = acts.iter().position(|act| *act == Act::Started);
        let signalled = acts
            .iter()
            .position(|act| matches!(act, Act::Terminate | Act::Kill));
        assert_eq!(ends, usize::from(phase == Phase::Exited), "{acts:?}");
        assert!(
            acts.iter().filter(|act| **act == Act::Started).count() <= 1,
            "{acts:?}"
        );
        if let (Some(started), Some(signalled)) = (started, signalled) {
            assert!(started < signalled, "{acts:?}");
        }
        assert!(
            acts.iter().filter(|act| **act == Act::Terminate).count() <= 1
                && acts.iter().filter(|act| **act == Act::Kill).count() <= 1,
            "{acts:?}"
        );
        if acts.contains(&Act::Lost) {
            assert!(started.is_some() && signalled.is_none(), "{acts:?}");
        }
        if acts.contains(&Act::Failed) {
            assert!(started.is_none(), "{acts:?}");
        }
        if acts.contains(&Act::Stopped) {
            assert!(
                started.is_some() && acts.contains(&Act::Terminate),
                "{acts:?}"
            );
        }
        if depth == 0 {
            return;
        }
        for signal in SIGNALS {
            let (next, act) = step(phase, signal);
            if phase == Phase::Exited {
                assert_eq!((next, act), (Phase::Exited, Act::Nothing));
            }
            if act != Act::Nothing {
                acts.push(act);
            }
            walk(next, acts, depth - 1, seen);
            if act != Act::Nothing {
                acts.pop();
            }
        }
    }

    #[test]
    fn spec_cellchild_001_every_order_of_signals_keeps_the_process_rules() {
        let mut seen = 0;
        walk(Phase::Starting, &mut Vec::new(), 7, &mut seen);
        assert!(seen > 10_000, "{seen}");
    }

    #[derive(Default)]
    struct World {
        spawned: AtomicUsize,
        healthy: AtomicBool,
        refuse: AtomicBool,
        ignore_terminate: AtomicBool,
        made: Mutex<Vec<Arc<Fake>>>,
    }

    #[derive(Default)]
    struct Fake {
        exit: Notify,
        gone: AtomicBool,
        terminated: AtomicBool,
        killed: AtomicBool,
        stubborn: AtomicBool,
    }

    struct Handle(Arc<Fake>);

    #[async_trait]
    impl Process for Handle {
        async fn exited(&mut self) {
            if !self.0.gone.load(Ordering::SeqCst) {
                self.0.exit.notified().await;
                self.0.gone.store(true, Ordering::SeqCst);
            }
        }

        fn terminate(&mut self) {
            assert!(!self.0.gone.load(Ordering::SeqCst), "signal after exit");
            self.0.terminated.store(true, Ordering::SeqCst);
            if !self.0.stubborn.load(Ordering::SeqCst) {
                self.0.exit.notify_one();
            }
        }

        fn kill(&mut self) {
            assert!(!self.0.gone.load(Ordering::SeqCst), "signal after exit");
            self.0.killed.store(true, Ordering::SeqCst);
            self.0.exit.notify_one();
        }
    }

    #[async_trait]
    impl Spawner for World {
        async fn spawn(&self, _launch: &Launch) -> Result<Box<dyn Process>, String> {
            if self.refuse.load(Ordering::SeqCst) {
                return Err("no such program".into());
            }
            self.spawned.fetch_add(1, Ordering::SeqCst);
            let fake = Arc::new(Fake::default());
            fake.stubborn.store(
                self.ignore_terminate.load(Ordering::SeqCst),
                Ordering::SeqCst,
            );
            self.made.lock().unwrap().push(fake.clone());
            Ok(Box::new(Handle(fake)))
        }
    }

    #[async_trait]
    impl Probe for World {
        async fn healthy(&self, _address: SocketAddr) -> bool {
            self.healthy.load(Ordering::SeqCst)
        }
    }

    impl Launches for World {
        fn launch(&self, tenancy: &OrgTenancy) -> Result<Launch, String> {
            Ok(Launch {
                program: "nessa".into(),
                arguments: vec!["server".into()],
                environment: vec![(
                    "NESSA_DEPLOYMENT_ID".into(),
                    tenancy.deployment.as_str().into(),
                )],
                address: "127.0.0.1:1".parse().unwrap(),
            })
        }
    }

    impl World {
        fn made(&self, index: usize) -> Arc<Fake> {
            self.made.lock().unwrap()[index].clone()
        }
    }

    fn acme() -> DeploymentId {
        DeploymentId::new("acme").unwrap()
    }

    async fn put(store: &MemoryTenancy, state: TenancyState) {
        let stored = store.read(&acme()).await.unwrap();
        store
            .put(
                stored.map(|row| row.revision),
                OrgTenancy {
                    deployment: acme(),
                    organization: "o1".into(),
                    state,
                    placement_epoch: Epoch::new(1).unwrap(),
                    revision: Revision::new(1),
                },
            )
            .await
            .unwrap();
    }

    fn cell(
        world: &Arc<World>,
        store: &MemoryTenancy,
    ) -> (DeploymentHost<ChildGateway>, Arc<ChildFactory>) {
        let factory = Arc::new(ChildFactory::new(
            world.clone(),
            world.clone(),
            world.clone(),
            Timing {
                start: Duration::from_secs(10),
                probe_every: Duration::from_millis(100),
                grace: Duration::from_secs(5),
            },
        ));
        let host = DeploymentHost::new(Arc::new(store.clone()), factory.clone());
        let losing = host.clone();
        factory.on_lost(Arc::new(move |deployment, runtime| {
            losing.lost(deployment, runtime);
        }));
        (host, factory)
    }

    async fn settled() {
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
    }

    fn row(name: &str) -> OrgTenancy {
        OrgTenancy {
            deployment: DeploymentId::new(name).unwrap(),
            organization: name.into(),
            state: TenancyState::Serving,
            placement_epoch: Epoch::new(1).unwrap(),
            revision: Revision::new(1),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn spec_cellchild_006_two_live_gateways_never_hold_one_address() {
        let world = Arc::new(World::default());
        world.healthy.store(true, Ordering::SeqCst);
        let (_host, factory) = cell(&world, &MemoryTenancy::new());
        let first = factory.start(&row("acme")).await.ok().unwrap();
        let refused = factory.start(&row("bolt")).await.err().unwrap();
        assert!(refused.0.contains("no address"), "{}", refused.0);
        assert_eq!(world.spawned.load(Ordering::SeqCst), 1);
        world.made(0).exit.notify_one();
        first.gone().await;
        let second = factory.start(&row("bolt")).await.ok().unwrap();
        assert_eq!(second.address(), first.address());
        assert_eq!(world.spawned.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_cellchild_002_a_gateway_is_handed_out_once_it_is_healthy() {
        let world = Arc::new(World::default());
        let store = MemoryTenancy::new();
        put(&store, TenancyState::Serving).await;
        let (host, _factory) = cell(&world, &store);
        let asking = {
            let host = host.clone();
            tokio::spawn(async move { host.admit(&acme()).await })
        };
        tokio::time::advance(Duration::from_secs(2)).await;
        settled().await;
        assert!(!asking.is_finished());
        world.healthy.store(true, Ordering::SeqCst);
        let runtime = asking.await.unwrap().unwrap();
        assert_eq!(runtime.deployment(), &acme());
        assert!(!runtime.closing());
        assert_eq!(world.spawned.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_cellchild_002_a_gateway_that_never_gets_healthy_is_killed_and_refused() {
        let world = Arc::new(World::default());
        let store = MemoryTenancy::new();
        put(&store, TenancyState::Serving).await;
        let (host, _factory) = cell(&world, &store);
        assert_eq!(host.admit(&acme()).await.err(), Some(Refusal::Unavailable));
        let fake = world.made(0);
        assert!(fake.killed.load(Ordering::SeqCst));
        assert!(!fake.terminated.load(Ordering::SeqCst));
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_cellchild_002_a_gateway_that_exits_before_it_is_healthy_is_refused() {
        let world = Arc::new(World::default());
        let store = MemoryTenancy::new();
        put(&store, TenancyState::Serving).await;
        let (host, _factory) = cell(&world, &store);
        let asking = {
            let host = host.clone();
            tokio::spawn(async move { host.admit(&acme()).await })
        };
        settled().await;
        world.made(0).exit.notify_one();
        assert_eq!(asking.await.unwrap().err(), Some(Refusal::Unavailable));
        assert!(!world.made(0).killed.load(Ordering::SeqCst));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_cellchild_002_a_program_that_cannot_be_started_is_refused() {
        let world = Arc::new(World::default());
        world.refuse.store(true, Ordering::SeqCst);
        let store = MemoryTenancy::new();
        put(&store, TenancyState::Serving).await;
        let (host, _factory) = cell(&world, &store);
        assert_eq!(host.admit(&acme()).await.err(), Some(Refusal::Unavailable));
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_cellchild_003_a_suspended_gateway_is_asked_to_stop_and_the_slot_waits_for_exit() {
        let world = Arc::new(World::default());
        world.healthy.store(true, Ordering::SeqCst);
        world.ignore_terminate.store(true, Ordering::SeqCst);
        let store = MemoryTenancy::new();
        put(&store, TenancyState::Serving).await;
        let (host, _factory) = cell(&world, &store);
        let runtime = host.admit(&acme()).await.unwrap();
        put(&store, TenancyState::Suspended).await;
        host.observe().await.unwrap();
        settled().await;
        let fake = world.made(0);
        assert!(runtime.closing());
        assert!(fake.terminated.load(Ordering::SeqCst));
        assert!(!fake.killed.load(Ordering::SeqCst));
        assert!(matches!(host.slot(&acme()), Some(Slot::Closing { .. })));
        tokio::time::advance(Duration::from_secs(4)).await;
        settled().await;
        assert!(!fake.killed.load(Ordering::SeqCst));
        tokio::time::advance(Duration::from_secs(2)).await;
        settled().await;
        assert!(fake.killed.load(Ordering::SeqCst));
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_cellchild_004_a_gateway_that_exits_by_itself_is_replaced_on_the_next_request() {
        let world = Arc::new(World::default());
        world.healthy.store(true, Ordering::SeqCst);
        let store = MemoryTenancy::new();
        put(&store, TenancyState::Serving).await;
        let (host, _factory) = cell(&world, &store);
        let first = host.admit(&acme()).await.unwrap();
        world.made(0).exit.notify_one();
        settled().await;
        assert!(first.closing());
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
        assert!(!world.made(0).terminated.load(Ordering::SeqCst));
        assert!(!world.made(0).killed.load(Ordering::SeqCst));
        let second = host.admit(&acme()).await.unwrap();
        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(world.spawned.load(Ordering::SeqCst), 2);
    }
}
