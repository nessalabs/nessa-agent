use super::slot::{fresh, step, Effect, Event, Generation, Slot};
use async_trait::async_trait;
use nessa_deployment::application::{
    OrgTenancy, Revision, TenancyError, TenancyState, TenancyStore,
};
use nessa_deployment::{DeploymentId, Epoch};
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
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

#[derive(Default)]
struct Outcome(AtomicBool);

impl Outcome {
    fn fail(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    fn failed(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

struct Entry<R> {
    slot: Slot,
    seen: Option<Revision>,
    runtime: Option<Arc<R>>,
    start: Option<(Generation, Arc<Outcome>)>,
    turn: watch::Sender<u64>,
}

struct Table<R> {
    entries: HashMap<DeploymentId, Entry<R>>,
    next: Generation,
    draining: bool,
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
    Start(Generation, Waiting, OrgTenancy),
    Wait(Waiting),
}

struct Waiting {
    turn: watch::Receiver<u64>,
    outcome: Option<Arc<Outcome>>,
}

struct Leaving<R> {
    deployment: DeploymentId,
    generation: Generation,
    runtime: Arc<R>,
}

struct Stop<R: Runtime> {
    inner: Arc<Inner<R>>,
    deployment: DeploymentId,
    generation: Generation,
}

impl<R: Runtime> Drop for Stop<R> {
    fn drop(&mut self) {
        let mut table = self.inner.table();
        if let Some(entry) = table.entries.get_mut(&self.deployment) {
            entry.slot = step(entry.slot, Event::Stopped(self.generation)).0;
            entry.turn.send_modify(|turn| *turn += 1);
        }
    }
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

    fn close(self: &Arc<Self>, leaving: Leaving<R>) {
        let stop = Stop {
            inner: self.clone(),
            deployment: leaving.deployment,
            generation: leaving.generation,
        };
        let _ = catch_unwind(AssertUnwindSafe(|| leaving.runtime.close()));
        tokio::spawn(async move {
            leaving.runtime.stopped().await;
            drop(leaving.runtime);
            drop(stop);
        });
    }

    fn left(deployment: &DeploymentId, entry: &mut Entry<R>) -> Option<Leaving<R>> {
        let (slot, effect) = step(entry.slot, Event::NotServing);
        entry.slot = slot;
        entry.turn.send_modify(|turn| *turn += 1);
        match (effect, entry.runtime.take()) {
            (Effect::Close(generation), Some(runtime)) => Some(Leaving {
                deployment: deployment.clone(),
                generation,
                runtime,
            }),
            _ => None,
        }
    }

    fn fly(self: &Arc<Self>, deployment: &DeploymentId, generation: Generation, row: OrgTenancy) {
        let mut flight = Flight {
            inner: self.clone(),
            deployment: deployment.clone(),
            generation,
            landed: false,
        };
        tokio::spawn(async move {
            let started = flight.inner.factory.start(&row).await.ok();
            flight.landed = true;
            flight.inner.settle(&flight.deployment, generation, started);
        });
    }

    fn read(
        self: &Arc<Self>,
        deployment: &DeploymentId,
        row: Option<&OrgTenancy>,
        joined: Option<&Outcome>,
    ) -> Read<R> {
        let mut table = self.table();
        if table.draining {
            return Read::Refuse(Refusal::Unavailable);
        }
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
                start: None,
                turn: watch::channel(0).0,
            });
        let revision = row.map(|row| row.revision);
        if !fresh(entry.seen, revision) {
            return Read::Stale;
        }
        entry.seen = revision;
        let Some(row) = row.filter(|_| serving(row)) else {
            let leaving = Self::left(deployment, entry);
            drop(table);
            if let Some(leaving) = leaving {
                self.close(leaving);
            }
            return Read::Refuse(misdirected(row));
        };
        if joined.is_some_and(Outcome::failed) && !matches!(entry.slot, Slot::Running(_)) {
            return Read::Refuse(Refusal::Unavailable);
        }
        let (slot, effect) = step(entry.slot, Event::Serving { next });
        entry.slot = slot;
        match effect {
            Effect::Hand(_) => match &entry.runtime {
                Some(runtime) => Read::Hand(runtime.clone()),
                None => Read::Refuse(Refusal::Unavailable),
            },
            Effect::Start(generation) => {
                let outcome = Arc::new(Outcome::default());
                entry.start = Some((generation, outcome.clone()));
                let waiting = Waiting {
                    turn: entry.turn.subscribe(),
                    outcome: Some(outcome),
                };
                table.next = generation.next();
                Read::Start(generation, waiting, row.clone())
            }
            Effect::Wait(generation) => Read::Wait(Waiting {
                turn: entry.turn.subscribe(),
                outcome: entry
                    .start
                    .as_ref()
                    .filter(|(start, _)| *start == generation)
                    .map(|(_, outcome)| outcome.clone()),
            }),
            Effect::Nothing | Effect::Keep(_) | Effect::Close(_) | Effect::Failed(_) => {
                Read::Refuse(Refusal::Unavailable)
            }
        }
    }

    fn lost(self: &Arc<Self>, deployment: &DeploymentId, runtime: &Arc<R>) {
        let mut table = self.table();
        let Some(entry) = table.entries.get_mut(deployment) else {
            return;
        };
        let held = entry
            .runtime
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, runtime));
        let Slot::Running(generation) = entry.slot else {
            return;
        };
        if !held {
            return;
        }
        if let Some((_, outcome)) = entry.start.take_if(|(start, _)| *start == generation) {
            outcome.fail();
        }
        let (slot, effect) = step(entry.slot, Event::Lost(generation));
        entry.slot = slot;
        entry.turn.send_modify(|turn| *turn += 1);
        let leaving = match (effect, entry.runtime.take()) {
            (Effect::Close(generation), Some(runtime)) => Some(Leaving {
                deployment: deployment.clone(),
                generation,
                runtime,
            }),
            _ => None,
        };
        drop(table);
        if let Some(leaving) = leaving {
            self.close(leaving);
        }
    }

    fn drained(self: &Arc<Self>) {
        let mut table = self.table();
        table.draining = true;
        let leaving: Vec<_> = table
            .entries
            .iter_mut()
            .filter_map(|(deployment, entry)| Self::left(deployment, entry))
            .collect();
        drop(table);
        for leaving in leaving {
            self.close(leaving);
        }
    }

    fn busy(&self) -> Option<watch::Receiver<u64>> {
        self.table()
            .entries
            .values()
            .find(|entry| entry.slot != Slot::Idle)
            .map(|entry| entry.turn.subscribe())
    }

    fn settle(
        self: &Arc<Self>,
        deployment: &DeploymentId,
        generation: Generation,
        started: Option<Arc<R>>,
    ) {
        let leaving = |generation, runtime| Leaving {
            deployment: deployment.clone(),
            generation,
            runtime,
        };
        let mut kept = None;
        let mut table = self.table();
        let closing = match table.entries.get_mut(deployment) {
            None => started.map(|runtime| leaving(generation, runtime)),
            Some(entry) => {
                let event = match started {
                    Some(_) => Event::Started(generation),
                    None => Event::StartFailed(generation),
                };
                let (slot, effect) = step(entry.slot, event);
                entry.slot = slot;
                let outcome = entry
                    .start
                    .take_if(|(start, _)| *start == generation)
                    .map(|(_, outcome)| outcome);
                if let (None, Some(outcome)) = (&started, &outcome) {
                    outcome.fail();
                }
                entry.turn.send_modify(|turn| *turn += 1);
                match (effect, started) {
                    (Effect::Keep(_), Some(runtime)) => {
                        kept = Some(runtime.clone());
                        entry.start = outcome.map(|outcome| (generation, outcome));
                        entry.runtime = Some(runtime);
                        None
                    }
                    (Effect::Close(closing), Some(runtime)) => Some(leaving(closing, runtime)),
                    _ => None,
                }
            }
        };
        drop(table);
        if let Some(closing) = closing {
            self.close(closing);
        }
        if let Some(runtime) = kept {
            self.watch(deployment.clone(), runtime);
        }
    }

    fn watch(self: &Arc<Self>, deployment: DeploymentId, runtime: Arc<R>) {
        let inner = Arc::downgrade(self);
        tokio::spawn(async move {
            runtime.stopped().await;
            if let Some(inner) = inner.upgrade() {
                inner.lost(&deployment, &runtime);
            }
        });
    }

    fn observed(self: &Arc<Self>, rows: &HashMap<DeploymentId, OrgTenancy>) {
        let mut table = self.table();
        let mut leaving = Vec::new();
        for (deployment, entry) in table.entries.iter_mut() {
            let row = rows.get(deployment);
            let revision = row.map(|row| row.revision);
            if !fresh(entry.seen, revision) {
                continue;
            }
            entry.seen = revision;
            if !serving(row) {
                leaving.extend(Self::left(deployment, entry));
            }
        }
        drop(table);
        for leaving in leaving {
            self.close(leaving);
        }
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
                    draining: false,
                }),
            }),
        }
    }

    pub async fn admit(&self, deployment: &DeploymentId) -> Result<Arc<R>, Refusal> {
        let mut stale = 0;
        let mut joined: Option<Arc<Outcome>> = None;
        loop {
            let row = self
                .inner
                .tenancy
                .read(deployment)
                .await
                .map_err(|_| Refusal::Unavailable)?;
            let mut waiting = match self.inner.read(deployment, row.as_ref(), joined.as_deref()) {
                Read::Hand(runtime) => return Ok(runtime),
                Read::Refuse(refusal) => return Err(refusal),
                Read::Stale if stale < STALE_READS => {
                    stale += 1;
                    continue;
                }
                Read::Stale => return Err(Refusal::Unavailable),
                Read::Start(generation, waiting, row) => {
                    self.inner.fly(deployment, generation, row);
                    waiting
                }
                Read::Wait(waiting) => waiting,
            };
            joined = waiting.outcome.or(joined);
            if waiting.turn.changed().await.is_err() {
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

    pub async fn drain(&self) {
        self.inner.drained();
        while let Some(mut waiting) = self.inner.busy() {
            if waiting.changed().await.is_err() {
                return;
            }
        }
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
    use std::future::Future;
    use std::sync::atomic::AtomicUsize;
    use tokio::sync::Notify;

    struct Fake {
        number: usize,
        closed: AtomicBool,
        broken: AtomicBool,
        release: Release,
        counted: AtomicBool,
        live: Arc<AtomicUsize>,
    }

    struct Release(watch::Sender<bool>);

    impl Release {
        fn new(released: bool) -> Self {
            Self(watch::channel(released).0)
        }

        fn notify_one(&self) {
            self.0.send_replace(true);
        }

        async fn notified(&self) {
            let _ = self.0.subscribe().wait_for(|released| *released).await;
        }
    }

    #[async_trait]
    impl Runtime for Fake {
        fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
            if self.broken.load(Ordering::SeqCst) {
                panic!("closing");
            }
        }

        async fn stopped(&self) {
            self.release.notified().await;
            if !self.counted.swap(true, Ordering::SeqCst) {
                self.live.fetch_sub(1, Ordering::SeqCst);
            }
            if self.broken.load(Ordering::SeqCst) {
                panic!("stopping");
            }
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
        dead: AtomicBool,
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
                broken: AtomicBool::new(false),
                release: Release::new(self.dead.load(Ordering::SeqCst)),
                counted: AtomicBool::new(false),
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
        put_for(store, &acme(), state, epoch).await
    }

    async fn put_for(
        store: &MemoryTenancy,
        deployment: &DeploymentId,
        state: TenancyState,
        epoch: u64,
    ) -> OrgTenancy {
        let stored = store.read(deployment).await.unwrap();
        let next = OrgTenancy {
            deployment: deployment.clone(),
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
        store.read(deployment).await.unwrap().unwrap()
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

    async fn poll_once<T>(future: &mut std::pin::Pin<Box<impl std::future::Future<Output = T>>>) {
        std::future::poll_fn(|context| {
            let _ = future.as_mut().poll(context);
            std::task::Poll::Ready(())
        })
        .await;
    }

    #[tokio::test]
    async fn spec_cellhost_001_a_waiter_learns_its_own_start_failed_after_a_later_start_failed() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        factory.gated.store(true, Ordering::SeqCst);
        factory.fail.store(true, Ordering::SeqCst);
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        let acme = acme();
        let mut first = Box::pin(host.admit(&acme));
        poll_once(&mut first).await;
        settled().await;
        factory.gate.notify_one();
        settled().await;
        assert_eq!(host.slot(&acme), Some(Slot::Idle));
        let mut second = Box::pin(host.admit(&acme));
        poll_once(&mut second).await;
        settled().await;
        factory.gate.notify_one();
        settled().await;
        assert_eq!(host.slot(&acme), Some(Slot::Idle));
        factory.gated.store(false, Ordering::SeqCst);
        assert_eq!(first.await.err(), Some(Refusal::Unavailable));
        assert_eq!(second.await.err(), Some(Refusal::Unavailable));
        assert_eq!(factory.starts.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn spec_cellhost_001_a_waiter_learns_its_start_failed_after_the_row_left_and_came_back() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        factory.gated.store(true, Ordering::SeqCst);
        factory.fail.store(true, Ordering::SeqCst);
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        let acme = acme();
        let mut first = Box::pin(host.admit(&acme));
        poll_once(&mut first).await;
        settled().await;
        put(&store, TenancyState::Suspended, 1).await;
        host.observe().await.unwrap();
        put(&store, TenancyState::Serving, 1).await;
        factory.gate.notify_one();
        settled().await;
        assert_eq!(host.slot(&acme), Some(Slot::Idle));
        factory.gated.store(false, Ordering::SeqCst);
        factory.fail.store(false, Ordering::SeqCst);
        assert_eq!(first.await.err(), Some(Refusal::Unavailable));
        assert_eq!(factory.starts.load(Ordering::SeqCst), 1);
    }

    struct Stepped(MemoryTenancy);

    #[async_trait]
    impl TenancyStore for Stepped {
        async fn read(
            &self,
            deployment: &DeploymentId,
        ) -> Result<Option<OrgTenancy>, TenancyError> {
            tokio::task::yield_now().await;
            let row = self.0.read(deployment).await;
            tokio::task::yield_now().await;
            row
        }

        async fn list(&self) -> Result<Vec<OrgTenancy>, TenancyError> {
            self.0.list().await
        }

        async fn put(
            &self,
            expected: Option<Revision>,
            next: OrgTenancy,
        ) -> Result<TenancyApplied, TenancyError> {
            self.0.put(expected, next).await
        }
    }

    const POLL: u8 = 0;
    const LEAVE: u8 = 1;
    const RETURN: u8 = 2;
    const OBSERVE: u8 = 3;
    const LAND_FAILED: u8 = 4;
    const LAND_STARTED: u8 = 5;

    async fn after_a_failed_start_the_request_starts_nothing(schedule: &[u8]) -> Option<bool> {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        factory.gated.store(true, Ordering::SeqCst);
        put(&store, TenancyState::Serving, 1).await;
        let host = DeploymentHost::new(Arc::new(Stepped(store.clone())), factory.clone());
        let acme = acme();
        let mut request = Box::pin(host.admit(&acme));
        let mut answer = None;
        let mut serving = true;
        let mut landed = 0;
        let mut failed_at = None;
        for action in schedule {
            let flying = factory.starts.load(Ordering::SeqCst) > landed;
            match *action {
                POLL if answer.is_none() => {
                    answer = std::future::poll_fn(|context| {
                        std::task::Poll::Ready(match request.as_mut().poll(context) {
                            std::task::Poll::Ready(answer) => Some(answer),
                            std::task::Poll::Pending => None,
                        })
                    })
                    .await;
                }
                LEAVE if serving => {
                    put(&store, TenancyState::Suspended, 1).await;
                    serving = false;
                }
                RETURN if !serving => {
                    put(&store, TenancyState::Serving, 1).await;
                    serving = true;
                }
                OBSERVE => host.observe().await.unwrap(),
                LAND_FAILED | LAND_STARTED if flying => {
                    let fail = *action == LAND_FAILED;
                    factory.fail.store(fail, Ordering::SeqCst);
                    landed += 1;
                    if fail && failed_at.is_none() {
                        failed_at = Some(landed);
                    }
                    factory.gate.notify_one();
                }
                _ => return None,
            }
            settled().await;
        }
        factory.fail.store(false, Ordering::SeqCst);
        for _ in 0..64 {
            if answer.is_some() {
                break;
            }
            if factory.starts.load(Ordering::SeqCst) > landed {
                landed += 1;
                factory.gate.notify_one();
            }
            for made in factory.made.lock().unwrap().iter() {
                made.release.notify_one();
            }
            settled().await;
            answer = std::future::poll_fn(|context| {
                std::task::Poll::Ready(match request.as_mut().poll(context) {
                    std::task::Poll::Ready(answer) => Some(answer),
                    std::task::Poll::Pending => None,
                })
            })
            .await;
        }
        let answer = answer.unwrap_or_else(|| panic!("{schedule:?} never answered"));
        if let Some(failed_at) = failed_at {
            assert!(answer.is_err(), "{schedule:?} was handed a runtime");
            assert_eq!(
                factory.starts.load(Ordering::SeqCst),
                failed_at,
                "{schedule:?} started again"
            );
        }
        for made in factory.made.lock().unwrap().iter() {
            made.release.notify_one();
        }
        Some(failed_at.is_some())
    }

    #[test]
    fn spec_cellhost_001_in_every_order_a_request_whose_start_failed_starts_nothing_more() {
        const DEPTH: usize = 10;
        let without_io = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let mut schedules: Vec<Vec<u8>> = vec![vec![POLL, POLL, POLL]];
        let mut failed = 0;
        let mut walked = 0;
        while let Some(schedule) = schedules.pop() {
            let one = after_a_failed_start_the_request_starts_nothing(&schedule);
            let Some(failure) = without_io.block_on(one) else {
                continue;
            };
            walked += 1;
            failed += usize::from(failure);
            if schedule.len() < DEPTH {
                for action in POLL..=LAND_STARTED {
                    let mut next = schedule.clone();
                    next.push(action);
                    schedules.push(next);
                }
            }
        }
        assert!(walked > 10_000, "{walked}");
        assert!(failed > 1_000, "{failed}");
    }

    #[tokio::test]
    async fn spec_cellhost_004_a_lost_runtime_is_waited_for_and_the_next_request_starts_another() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        let first = host.admit(&acme()).await.unwrap();
        settled().await;
        assert!(matches!(host.slot(&acme()), Some(Slot::Running(_))));
        first.release.notify_one();
        settled().await;
        assert!(first.closed.load(Ordering::SeqCst));
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
        let second = host.admit(&acme()).await.unwrap();
        assert_eq!(second.number, 2);
        assert_eq!(factory.most.load(Ordering::SeqCst), 1);
        settled().await;
        assert!(!second.closed.load(Ordering::SeqCst));
        assert!(matches!(host.slot(&acme()), Some(Slot::Running(_))));
    }

    #[tokio::test]
    async fn spec_cellhost_004_a_runtime_that_ended_before_it_was_kept_is_replaced() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        factory.dead.store(true, Ordering::SeqCst);
        let _ = host.admit(&acme()).await;
        settled().await;
        assert_eq!(factory.starts.load(Ordering::SeqCst), 1);
        assert!(factory.made(0).closed.load(Ordering::SeqCst));
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
        factory.dead.store(false, Ordering::SeqCst);
        let second = host.admit(&acme()).await.unwrap();
        assert_eq!(second.number, 2);
        settled().await;
        assert!(matches!(host.slot(&acme()), Some(Slot::Running(_))));
    }

    #[tokio::test]
    async fn spec_cellhost_005_a_draining_host_closes_every_runtime_and_starts_no_other() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        let host = host(&store, &factory);
        let bolt = DeploymentId::new("bolt").unwrap();
        put(&store, TenancyState::Serving, 1).await;
        put_for(&store, &bolt, TenancyState::Serving, 1).await;
        let first = host.admit(&acme()).await.unwrap();
        factory.gated.store(true, Ordering::SeqCst);
        let flying = {
            let host = host.clone();
            let bolt = bolt.clone();
            tokio::spawn(async move { host.admit(&bolt).await })
        };
        settled().await;
        let draining = {
            let host = host.clone();
            tokio::spawn(async move { host.drain().await })
        };
        settled().await;
        assert!(first.closed.load(Ordering::SeqCst));
        assert!(!draining.is_finished());
        assert_eq!(host.admit(&acme()).await.err(), Some(Refusal::Unavailable));
        first.release.notify_one();
        settled().await;
        assert!(!draining.is_finished());
        factory.gate.notify_one();
        settled().await;
        let cut = factory.made(1);
        assert!(cut.closed.load(Ordering::SeqCst));
        assert!(flying.await.unwrap().is_err());
        cut.release.notify_one();
        draining.await.unwrap();
        assert_eq!(host.slot(&acme()), Some(Slot::Idle));
        assert_eq!(host.slot(&bolt), Some(Slot::Idle));
        assert_eq!(factory.starts.load(Ordering::SeqCst), 2);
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

    #[tokio::test]
    async fn spec_cellhost_001_a_runtime_that_panics_on_close_does_not_keep_others_open() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        let names = ["acme", "bolt", "core", "dune"];
        let host = host(&store, &factory);
        let mut runtimes = Vec::new();
        for name in names {
            let deployment = DeploymentId::new(name).unwrap();
            put_for(&store, &deployment, TenancyState::Serving, 1).await;
            runtimes.push(host.admit(&deployment).await.unwrap());
        }
        for runtime in &runtimes {
            runtime.broken.store(true, Ordering::SeqCst);
        }
        for name in names {
            let deployment = DeploymentId::new(name).unwrap();
            put_for(&store, &deployment, TenancyState::Suspended, 1).await;
        }
        host.observe().await.unwrap();
        for runtime in &runtimes {
            assert!(runtime.closed.load(Ordering::SeqCst));
            runtime.broken.store(false, Ordering::SeqCst);
            runtime.release.notify_one();
        }
        settled().await;
        for name in names {
            let deployment = DeploymentId::new(name).unwrap();
            assert_eq!(host.slot(&deployment), Some(Slot::Idle));
        }
    }

    #[tokio::test]
    async fn spec_cellhost_001_a_runtime_that_panics_while_stopping_frees_its_slot() {
        let store = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        put(&store, TenancyState::Serving, 1).await;
        let host = host(&store, &factory);
        let first = host.admit(&acme()).await.unwrap();
        first.broken.store(true, Ordering::SeqCst);
        put(&store, TenancyState::Suspended, 1).await;
        host.observe().await.unwrap();
        put(&store, TenancyState::Serving, 1).await;
        first.release.notify_one();
        assert_eq!(host.admit(&acme()).await.unwrap().number, 2);
    }

    struct Slow(MemoryTenancy, Arc<Notify>);

    #[async_trait]
    impl TenancyStore for Slow {
        async fn read(
            &self,
            deployment: &DeploymentId,
        ) -> Result<Option<OrgTenancy>, TenancyError> {
            let row = self.0.read(deployment).await;
            self.1.notify_one();
            std::thread::sleep(std::time::Duration::from_millis(300));
            row
        }

        async fn list(&self) -> Result<Vec<OrgTenancy>, TenancyError> {
            self.0.list().await
        }

        async fn put(
            &self,
            expected: Option<Revision>,
            next: OrgTenancy,
        ) -> Result<TenancyApplied, TenancyError> {
            self.0.put(expected, next).await
        }
    }

    #[test]
    fn spec_cellhost_001_a_request_caught_by_shutdown_does_not_hold_the_host() {
        let reading = Arc::new(Notify::new());
        let memory = MemoryTenancy::new();
        let factory = Arc::new(Factory::default());
        let host = DeploymentHost::new(Arc::new(Slow(memory.clone(), reading.clone())), factory);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .build()
            .unwrap();
        runtime.block_on(put(&memory, TenancyState::Serving, 1));
        let asking = host.clone();
        runtime.spawn(async move { asking.admit(&acme()).await });
        runtime.block_on(reading.notified());
        runtime.shutdown_background();
        let freed = (0..1_000).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            host.inner.table.try_lock().is_ok_and(|table| {
                table
                    .entries
                    .get(&acme())
                    .is_some_and(|entry| entry.slot == Slot::Idle)
            })
        });
        assert!(freed, "the cancelled request still holds the host");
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
