use super::slot::{fresh, step, Effect, Event, Generation, Slot};
use async_trait::async_trait;
use nessa_deployment::application::{
    OrgTenancy, Revision, TenancyError, TenancyState, TenancyStore,
};
use nessa_deployment::{DeploymentId, Epoch};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::watch;

const STALE_READS: usize = 3;

#[async_trait]
pub trait Runtime: Send + Sync + 'static {
    fn close(&self);

    async fn stopped(&self);
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StartError(pub String);

#[async_trait]
pub trait RuntimeFactory<R: Runtime>: Send + Sync + 'static {
    async fn start(&self, tenancy: &OrgTenancy) -> Result<Arc<R>, StartError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Misdirected { placement_epoch: Epoch },
    Unavailable,
}

struct Entry<R> {
    slot: Slot,
    seen: Option<Revision>,
    runtime: Option<Arc<R>>,
    failed: Option<Generation>,
    turn: watch::Sender<u64>,
}

struct Table<R> {
    entries: HashMap<DeploymentId, Entry<R>>,
    next: Generation,
}

struct Inner<R: Runtime> {
    tenancy: Arc<dyn TenancyStore>,
    factory: Arc<dyn RuntimeFactory<R>>,
    table: Mutex<Table<R>>,
}

pub struct DeploymentHost<R: Runtime> {
    inner: Arc<Inner<R>>,
}

impl<R: Runtime> Clone for DeploymentHost<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

enum Read<R> {
    Hand(Arc<R>),
    Refuse(Refusal),
    Stale,
    Wait(Generation, watch::Receiver<u64>),
}

struct Flight<R: Runtime> {
    inner: Arc<Inner<R>>,
    deployment: DeploymentId,
    generation: Generation,
    landed: bool,
}

impl<R: Runtime> Drop for Flight<R> {
    fn drop(&mut self) {
        if !self.landed {
            self.inner.settle(&self.deployment, self.generation, None);
        }
    }
}

fn misdirected(row: Option<&OrgTenancy>) -> Refusal {
    Refusal::Misdirected {
        placement_epoch: row.map_or(Epoch::FIRST, |row| row.placement_epoch),
    }
}

fn serving(row: Option<&OrgTenancy>) -> bool {
    row.is_some_and(|row| row.state == TenancyState::Serving)
}

impl<R: Runtime> Inner<R> {
    fn table(&self) -> MutexGuard<'_, Table<R>> {
        self.table
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn close(self: &Arc<Self>, deployment: &DeploymentId, generation: Generation, runtime: Arc<R>) {
        runtime.close();
        let inner = self.clone();
        let deployment = deployment.clone();
        tokio::spawn(async move {
            runtime.stopped().await;
            drop(runtime);
            let mut table = inner.table();
            if let Some(entry) = table.entries.get_mut(&deployment) {
                entry.slot = step(entry.slot, Event::Stopped(generation)).0;
                entry.turn.send_modify(|turn| *turn += 1);
            }
        });
    }

    fn left(self: &Arc<Self>, deployment: &DeploymentId, entry: &mut Entry<R>) {
        let (slot, effect) = step(entry.slot, Event::NotServing);
        entry.slot = slot;
        if let (Effect::Close(generation), Some(runtime)) = (effect, entry.runtime.take()) {
            self.close(deployment, generation, runtime);
        }
        entry.turn.send_modify(|turn| *turn += 1);
    }

    fn read(self: &Arc<Self>, deployment: &DeploymentId, row: Option<&OrgTenancy>) -> Read<R> {
        let mut table = self.table();
        let next = table.next;
        if !serving(row) && !table.entries.contains_key(deployment) {
            return Read::Refuse(misdirected(row));
        }
        let entry = table
            .entries
            .entry(deployment.clone())
            .or_insert_with(|| Entry {
                slot: Slot::Idle,
                seen: None,
                runtime: None,
                failed: None,
                turn: watch::channel(0).0,
            });
        let revision = row.map(|row| row.revision);
        if !fresh(entry.seen, revision) {
            return Read::Stale;
        }
        entry.seen = revision;
        let Some(row) = row.filter(|_| serving(row)) else {
            self.left(deployment, entry);
            return Read::Refuse(misdirected(row));
        };
        let (slot, effect) = step(entry.slot, Event::Serving { next });
        entry.slot = slot;
        match effect {
            Effect::Hand(_) => match &entry.runtime {
                Some(runtime) => Read::Hand(runtime.clone()),
                None => Read::Refuse(Refusal::Unavailable),
            },
            Effect::Start(generation) => {
                let waiting = entry.turn.subscribe();
                table.next = generation.next();
                let mut flight = Flight {
                    inner: self.clone(),
                    deployment: deployment.clone(),
                    generation,
                    landed: false,
                };
                let row = row.clone();
                tokio::spawn(async move {
                    let started = flight.inner.factory.start(&row).await.ok();
                    flight.landed = true;
                    flight.inner.settle(&flight.deployment, generation, started);
                });
                Read::Wait(generation, waiting)
            }
            Effect::Wait(generation) => Read::Wait(generation, entry.turn.subscribe()),
            Effect::Nothing | Effect::Keep(_) | Effect::Close(_) | Effect::Failed(_) => {
                Read::Refuse(Refusal::Unavailable)
            }
        }
    }

    fn settle(
        self: &Arc<Self>,
        deployment: &DeploymentId,
        generation: Generation,
        started: Option<Arc<R>>,
    ) {
        let mut table = self.table();
        let Some(entry) = table.entries.get_mut(deployment) else {
            if let Some(runtime) = started {
                self.close(deployment, generation, runtime);
            }
            return;
        };
        let event = match started {
            Some(_) => Event::Started(generation),
            None => Event::StartFailed(generation),
        };
        let (slot, effect) = step(entry.slot, event);
        entry.slot = slot;
        match (effect, started) {
            (Effect::Keep(_), Some(runtime)) => entry.runtime = Some(runtime),
            (Effect::Close(closing), Some(runtime)) => self.close(deployment, closing, runtime),
            (Effect::Failed(failed), _) => entry.failed = Some(failed),
            _ => {}
        }
        entry.turn.send_modify(|turn| *turn += 1);
    }

    fn observed(self: &Arc<Self>, rows: &HashMap<DeploymentId, OrgTenancy>) {
        let mut table = self.table();
        for (deployment, entry) in table.entries.iter_mut() {
            let row = rows.get(deployment);
            let revision = row.map(|row| row.revision);
            if !fresh(entry.seen, revision) {
                continue;
            }
            entry.seen = revision;
            if !serving(row) {
                self.left(deployment, entry);
            }
        }
    }

    fn failed(&self, deployment: &DeploymentId, generation: Generation) -> bool {
        self.table()
            .entries
            .get(deployment)
            .is_some_and(|entry| entry.failed == Some(generation))
    }
}

impl<R: Runtime> DeploymentHost<R> {
    pub fn new(tenancy: Arc<dyn TenancyStore>, factory: Arc<dyn RuntimeFactory<R>>) -> Self {
        Self {
            inner: Arc::new(Inner {
                tenancy,
                factory,
                table: Mutex::new(Table {
                    entries: HashMap::new(),
                    next: Generation::FIRST,
                }),
            }),
        }
    }

    pub async fn admit(&self, deployment: &DeploymentId) -> Result<Arc<R>, Refusal> {
        let mut stale = 0;
        loop {
            let row = self
                .inner
                .tenancy
                .read(deployment)
                .await
                .map_err(|_| Refusal::Unavailable)?;
            let (generation, mut waiting) = match self.inner.read(deployment, row.as_ref()) {
                Read::Hand(runtime) => return Ok(runtime),
                Read::Refuse(refusal) => return Err(refusal),
                Read::Stale if stale < STALE_READS => {
                    stale += 1;
                    continue;
                }
                Read::Stale => return Err(Refusal::Unavailable),
                Read::Wait(generation, waiting) => (generation, waiting),
            };
            if waiting.changed().await.is_err() || self.inner.failed(deployment, generation) {
                return Err(Refusal::Unavailable);
            }
        }
    }

    pub async fn observe(&self) -> Result<(), TenancyError> {
        let rows = self
            .inner
            .tenancy
            .list()
            .await?
            .into_iter()
            .map(|row| (row.deployment.clone(), row))
            .collect();
        self.inner.observed(&rows);
        Ok(())
    }

    pub fn slot(&self, deployment: &DeploymentId) -> Option<Slot> {
        self.inner
            .table()
            .entries
            .get(deployment)
            .map(|entry| entry.slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_deployment::application::TenancyApplied;
    use nessa_deployment::infrastructure::MemoryTenancy;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use tokio::sync::Notify;

    struct Fake {
        number: usize,
        closed: AtomicBool,
        release: Notify,
        live: Arc<AtomicUsize>,
    }

    #[async_trait]
    impl Runtime for Fake {
        fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
        }

        async fn stopped(&self) {
            self.release.notified().await;
            self.live.fetch_sub(1, Ordering::SeqCst);
        }
    }

    #[derive(Default)]
    struct Factory {
        starts: AtomicUsize,
        live: Arc<AtomicUsize>,
        most: AtomicUsize,
        gate: Notify,
        gated: AtomicBool,
        fail: AtomicBool,
        panic: AtomicBool,
        made: Mutex<Vec<Arc<Fake>>>,
    }

    #[async_trait]
    impl RuntimeFactory<Fake> for Factory {
        async fn start(&self, _tenancy: &OrgTenancy) -> Result<Arc<Fake>, StartError> {
            let number = self.starts.fetch_add(1, Ordering::SeqCst) + 1;
            if self.gated.load(Ordering::SeqCst) {
                self.gate.notified().await;
            }
            if self.panic.load(Ordering::SeqCst) {
                panic!("factory");
            }
            if self.fail.load(Ordering::SeqCst) {
                return Err(StartError("no".into()));
            }
            let live = self.live.fetch_add(1, Ordering::SeqCst) + 1;
            self.most.fetch_max(live, Ordering::SeqCst);
            let fake = Arc::new(Fake {
                number,
                closed: AtomicBool::new(false),
                release: Notify::new(),
                live: self.live.clone(),
            });
            self.made.lock().unwrap().push(fake.clone());
            Ok(fake)
        }
    }

    impl Factory {
        fn made(&self, index: usize) -> Arc<Fake> {
            self.made.lock().unwrap()[index].clone()
        }
    }

    fn acme() -> DeploymentId {
        DeploymentId::new("acme").unwrap()
    }

    async fn put(store: &MemoryTenancy, state: TenancyState, epoch: u64) -> OrgTenancy {
        let stored = store.read(&acme()).await.unwrap();
        let next = OrgTenancy {
            deployment: acme(),
            organization: "o1".into(),
            state,
            placement_epoch: Epoch::new(epoch).unwrap(),
            revision: Revision::new(1),
        };
        let applied = store
            .put(stored.map(|row| row.revision), next)
            .await
            .unwrap();
        assert!(
            matches!(applied, TenancyApplied::Committed(_)),
            "{applied:?}"
        );
        store.read(&acme()).await.unwrap().unwrap()
    }

    async fn settled() {
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
    }

    fn host(store: &MemoryTenancy, factory: &Arc<Factory>) -> DeploymentHost<Fake> {
        DeploymentHost::new(Arc::new(store.clone()), factory.clone())
    }

    #[tokio::test]
    async fn spec_cellhost_001_many_requests_share_one_start() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        factory.gated.store(true, Ordering::SeqCst);
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        let asks: Vec<_> = (0..8)
            .map(|_| {
                let host = host.clone();
                tokio::spawn(async move { host.admit(&acme()).await })
            })
            .collect();
        settled().await;
        assert_eq!(factory.starts.load(Ordering::SeqCst), 1);
        assert!(matches!(host.slot(&acme()), Some(Slot::Starting(_))));
        factory.gate.notify_one();
        for ask in asks {
            assert_eq!(ask.await.unwrap().unwrap().number, 1);
        }
        assert_eq!(factory.starts.load(Ordering::SeqCst), 1);
        assert_eq!(host.admit(&acme()).await.unwrap().number, 1);
        assert!(matches!(host.slot(&acme()), Some(Slot::Running(_))));
    }

    #[tokio::test]
    async fn spec_cellhost_001_a_row_that_is_not_serving_is_refused_with_its_epoch() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        let host = host(&store, &factory);
        assert_eq!(
            host.admit(&acme()).await.err(),
            Some(Refusal::Misdirected {
                placement_epoch: Epoch::FIRST
            })
        );
        assert_eq!(host.slot(&acme()), None);
        put(&store, TenancyState::Suspended, 4).await;
        assert_eq!(
            host.admit(&acme()).await.err(),
            Some(Refusal::Misdirected {
                placement_epoch: Epoch::new(4).unwrap()
            })
        );
        assert_eq!(host.slot(&acme()), None);
        assert_eq!(factory.starts.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn spec_cellhost_001_a_suspended_deployment_is_closed_and_resumes_after_it_stopped() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        let first = host.admit(&acme()).await.unwrap();
        put(&store, TenancyState::Suspended, 2).await;
        assert!(!first.closed.load(Ordering::SeqCst));
        host.observe().await.unwrap();
        assert!(first.closed.load(Ordering::SeqCst));
        assert!(matches!(
            host.slot(&acme()),
            Some(Slot::Closing {
                flight: false,
                runtime: true,
                ..
            })
        ));
        assert_eq!(
            host.admit(&acme()).await.err(),
            Some(Refusal::Misdirected {
                placement_epoch: Epoch::new(2).unwrap()
            })
        );
        put(&store, TenancyState::Serving, 2).await;
        let again = {
            let host = host.clone();
            tokio::spawn(async move { host.admit(&acme()).await })
        };
        settled().await;
        assert_eq!(factory.starts.load(Ordering::SeqCst), 1);
        assert!(!again.is_finished());
        first.release.notify_one();
        assert_eq!(again.await.unwrap().unwrap().number, 2);
        assert_eq!(factory.most.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn spec_cellhost_001_admit_itself_closes_a_runtime_whose_row_left_serving() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        let first = host.admit(&acme()).await.unwrap();
        put(&store, TenancyState::Gone, 1).await;
        assert!(host.admit(&acme()).await.is_err());
        assert!(first.closed.load(Ordering::SeqCst));
        first.release.notify_one();
        settled().await;
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
        assert!(host.admit(&acme()).await.is_err());
        assert_eq!(factory.starts.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn spec_cellhost_001_a_start_that_is_no_longer_wanted_is_closed_when_it_comes_back() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        factory.gated.store(true, Ordering::SeqCst);
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        let ask = {
            let host = host.clone();
            tokio::spawn(async move { host.admit(&acme()).await })
        };
        settled().await;
        put(&store, TenancyState::Suspended, 1).await;
        host.observe().await.unwrap();
        assert!(matches!(
            host.slot(&acme()),
            Some(Slot::Closing {
                flight: true,
                runtime: false,
                ..
            })
        ));
        assert!(ask.await.unwrap().is_err());
        put(&store, TenancyState::Serving, 1).await;
        factory.gated.store(false, Ordering::SeqCst);
        let again = {
            let host = host.clone();
            tokio::spawn(async move { host.admit(&acme()).await })
        };
        settled().await;
        assert_eq!(factory.starts.load(Ordering::SeqCst), 1);
        factory.gate.notify_one();
        settled().await;
        let cut = factory.made(0);
        assert!(cut.closed.load(Ordering::SeqCst));
        assert_eq!(factory.starts.load(Ordering::SeqCst), 1);
        cut.release.notify_one();
        assert_eq!(again.await.unwrap().unwrap().number, 2);
        assert_eq!(factory.most.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn spec_cellhost_001_a_failed_start_refuses_its_waiters_and_the_next_request_tries_again()
    {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        factory.gated.store(true, Ordering::SeqCst);
        factory.fail.store(true, Ordering::SeqCst);
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        let asks: Vec<_> = (0..3)
            .map(|_| {
                let host = host.clone();
                tokio::spawn(async move { host.admit(&acme()).await })
            })
            .collect();
        settled().await;
        factory.gate.notify_one();
        for ask in asks {
            assert_eq!(ask.await.unwrap().err(), Some(Refusal::Unavailable));
        }
        assert_eq!(factory.starts.load(Ordering::SeqCst), 1);
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
        factory.gated.store(false, Ordering::SeqCst);
        factory.fail.store(false, Ordering::SeqCst);
        assert_eq!(host.admit(&acme()).await.unwrap().number, 2);
    }

    #[tokio::test]
    async fn spec_cellhost_001_a_start_that_panics_counts_as_failed() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        factory.panic.store(true, Ordering::SeqCst);
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        assert_eq!(host.admit(&acme()).await.err(), Some(Refusal::Unavailable));
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
    }

    struct Scripted {
        reads: Mutex<VecDeque<Result<Option<OrgTenancy>, TenancyError>>>,
    }

    #[async_trait]
    impl TenancyStore for Scripted {
        async fn read(&self, _: &DeploymentId) -> Result<Option<OrgTenancy>, TenancyError> {
            self.reads.lock().unwrap().pop_front().unwrap()
        }

        async fn list(&self) -> Result<Vec<OrgTenancy>, TenancyError> {
            Err(TenancyError::Unavailable("down".into()))
        }

        async fn put(
            &self,
            _: Option<Revision>,
            _: OrgTenancy,
        ) -> Result<TenancyApplied, TenancyError> {
            Err(TenancyError::Unavailable("down".into()))
        }
    }

    #[tokio::test]
    async fn spec_cellhost_003_an_older_read_and_a_failed_read_change_nothing() {
        let memory = MemoryTenancy::new();
        let serving = put(&memory, TenancyState::Serving, 1).await;
        let suspended = put(&memory, TenancyState::Suspended, 1).await;
        let resumed = put(&memory, TenancyState::Serving, 1).await;
        let store = Arc::new(Scripted {
            reads: Mutex::new(VecDeque::from([
                Ok(Some(resumed.clone())),
                Ok(Some(suspended.clone())),
                Ok(Some(resumed.clone())),
                Err(TenancyError::Unavailable("down".into())),
                Ok(None),
                Ok(Some(serving.clone())),
                Ok(Some(suspended)),
                Ok(Some(serving)),
            ])),
        });
        let factory = Arc::new(Factory::default());
        let host = DeploymentHost::new(store.clone(), factory.clone());
        let first = host.admit(&acme()).await.unwrap();
        assert_eq!(first.number, 1);
        assert_eq!(host.admit(&acme()).await.err(), Some(Refusal::Unavailable));
        assert_eq!(host.admit(&acme()).await.err(), Some(Refusal::Unavailable));
        assert!(store.reads.lock().unwrap().is_empty());
        assert!(!first.closed.load(Ordering::SeqCst));
        assert!(matches!(host.slot(&acme()), Some(Slot::Running(_))));
        assert!(host.observe().await.is_err());
        assert!(matches!(host.slot(&acme()), Some(Slot::Running(_))));
    }
}
