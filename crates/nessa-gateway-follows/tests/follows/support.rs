use async_trait::async_trait;
use nessa_gateway_follows::{
    contract_tests::{LogHarness, SourceHarness},
    Access, Ended, Followed, NotRead, Outlet, Place, Read, Refusal, Row, Then, Told, Woken, Writer,
    Written,
};
use nessa_product_values::SharedRefusal;
use nessa_timer::clock::Instant;
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::sync::{watch, Semaphore};

pub struct Reader;

pub struct Shelf {
    pub store: String,
    pub reach: u32,
    pub changes: Vec<u32>,
    pub untold: Vec<u32>,
    pub running: Option<Vec<u32>>,
    pub shared: Option<u32>,
    pub long_places: bool,
    pub hides_its_start: bool,
    pub places_end_with_the_follow: bool,
    pub follows: usize,
    pub per_read: usize,
    pub closed: bool,
    pub panics: bool,
    pub hangs: bool,
    pub look_again: Option<Duration>,
    pub fails: Option<NotRead>,
    pub reads: usize,
    pub reading: usize,
    pub most_reading: usize,
}

pub struct Shared {
    shelf: Mutex<Shelf>,
    wake: watch::Sender<u64>,
    pub reads: Semaphore,
}

#[derive(Clone)]
pub struct FakeLog(pub Arc<Shared>);

const UNLIMITED: usize = 1 << 20;

impl FakeLog {
    pub fn new(changes: u32) -> Self {
        Self::gated(changes, UNLIMITED)
    }

    pub fn gated(changes: u32, reads: usize) -> Self {
        Self(Arc::new(Shared {
            shelf: Mutex::new(Shelf {
                store: "s0".into(),
                reach: 0,
                changes: (1..=changes).collect(),
                untold: Vec::new(),
                running: None,
                shared: None,
                long_places: false,
                hides_its_start: false,
                places_end_with_the_follow: false,
                follows: 0,
                per_read: 2,
                closed: false,
                panics: false,
                hangs: false,
                look_again: None,
                fails: None,
                reads: 0,
                reading: 0,
                most_reading: 0,
            }),
            wake: watch::channel(0).0,
            reads: Semaphore::new(reads),
        }))
    }

    pub fn shelf(&self) -> MutexGuard<'_, Shelf> {
        self.0.shelf.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn wake(&self) {
        self.0.wake.send_modify(|count| *count += 1);
    }

    pub fn add(&self) -> u32 {
        let mut shelf = self.shelf();
        let next = shelf.changes.last().copied().unwrap_or(0) + 1;
        shelf.changes.push(next);
        drop(shelf);
        self.wake();
        next
    }

    pub fn source(&self) -> LogSource {
        let own = {
            let mut shelf = self.shelf();
            shelf.follows += usize::from(shelf.places_end_with_the_follow);
            shelf.follows
        };
        LogSource {
            own,
            log: self.clone(),
            wake: self.0.wake.subscribe(),
            gathers: Duration::ZERO,
        }
    }
}

pub struct LogSource {
    own: usize,
    log: FakeLog,
    wake: watch::Receiver<u64>,
    pub gathers: Duration,
}

struct Reading(FakeLog);

impl Drop for Reading {
    fn drop(&mut self) {
        self.0.shelf().reading -= 1;
    }
}

#[async_trait]
impl Followed for LogSource {
    type Caller = Reader;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        if self.log.shelf().closed || self.wake.changed().await.is_err() {
            return Woken::Closed;
        }
        if self.log.shelf().closed {
            return Woken::Closed;
        }
        Woken::Changed
    }

    async fn read(&mut self, _: &Reader, after: Option<&Place>) -> Result<Read<Value>, NotRead> {
        let _reading = {
            let mut shelf = self.log.shelf();
            shelf.reads += 1;
            shelf.reading += 1;
            shelf.most_reading = shelf.most_reading.max(shelf.reading);
            Reading(self.log.clone())
        };
        let hangs = self.log.shelf().hangs;
        if hangs {
            std::future::pending::<()>().await;
        }
        self.log.0.reads.acquire().await.unwrap().forget();
        let shelf = self.log.shelf();
        assert!(!shelf.panics, "the source broke");
        if let Some(fails) = &shelf.fails {
            return Err(fails.clone());
        }
        if shelf.hides_its_start {
            return Ok(Read {
                start: false,
                ..Read::whole(vec![Value::from(1)])
            });
        }
        let reach = shelf.reach as usize + self.own;
        let filler = "x".repeat(if shelf.long_places { 1_024 } else { 0 });
        let place = |count: usize| Place::new(format!("{}{filler}/{reach}/{count}", shelf.store));
        let from = after.and_then(|after| {
            let (history, count) = after.as_str().rsplit_once('/')?;
            let count: usize = count.parse().ok()?;
            let known = history == format!("{}/{reach}", shelf.store);
            (known && count <= shelf.changes.len()).then_some(count)
        });
        let first = from.unwrap_or(0);
        let last = shelf.changes.len().min(first + shelf.per_read);
        let changes = (first..last)
            .filter(|index| !shelf.untold.contains(&shelf.changes[*index]))
            .map(|index| Row {
                change: Value::from(shelf.changes[index]),
                place: Some(place(index + 1)),
            })
            .collect();
        let then = if last < shelf.changes.len() {
            Then::ReadOn(Some(place(last)))
        } else {
            let running = shelf
                .running
                .iter()
                .map(|chats| json!({ "running": chats }));
            let shared = shelf.shared.iter().map(|chats| json!({ "shared": chats }));
            Then::Rest {
                place: Some(place(last)),
                facts: running.chain(shared).collect(),
                look_again: shelf.look_again,
            }
        };
        Ok(Read {
            start: from.is_none(),
            changes,
            then,
        })
    }

    fn gathers(&self) -> Duration {
        self.gathers
    }
}

pub struct FakeLogHarness(pub FakeLog);

#[async_trait]
impl SourceHarness for FakeLogHarness {
    type Source = LogSource;

    async fn follow(&self) -> LogSource {
        self.0.source()
    }

    fn caller(&self) -> Reader {
        Reader
    }

    async fn change(&self) -> String {
        self.0.add().to_string()
    }
}

#[async_trait]
impl LogHarness for FakeLogHarness {
    async fn replace_the_store(&self) {
        let mut shelf = self.0.shelf();
        shelf.store.push('x');
    }

    async fn change_the_reach(&self) -> bool {
        self.0.shelf().reach += 1;
        true
    }

    fn places_outlive_a_follow(&self) -> bool {
        !self.0.shelf().places_end_with_the_follow
    }
}

#[derive(Clone)]
pub struct FakeList(pub watch::Sender<Vec<u32>>);

pub struct ListSource(watch::Receiver<Vec<u32>>);

#[async_trait]
impl Followed for ListSource {
    type Caller = Reader;
    type Change = u32;

    async fn changed(&mut self) -> Woken {
        match self.0.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(&mut self, _: &Reader, _: Option<&Place>) -> Result<Read<u32>, NotRead> {
        Ok(Read::whole(self.0.borrow().clone()))
    }
}

#[async_trait]
impl SourceHarness for FakeList {
    type Source = ListSource;

    async fn follow(&self) -> ListSource {
        ListSource(self.0.subscribe())
    }

    fn caller(&self) -> Reader {
        Reader
    }

    async fn change(&self) -> String {
        let next = self.0.borrow().last().map_or(1, |last| last + 1);
        self.0.send_modify(|list| list.push(next));
        next.to_string()
    }
}

#[derive(Clone)]
pub struct FakeAccess {
    pub allowed: Arc<Mutex<Result<(), NotRead>>>,
    pub asked: Arc<Mutex<usize>>,
    pub asks: Arc<Semaphore>,
}

impl FakeAccess {
    pub fn new() -> Self {
        Self::gated(UNLIMITED)
    }

    pub fn gated(asks: usize) -> Self {
        Self {
            allowed: Arc::new(Mutex::new(Ok(()))),
            asked: Arc::default(),
            asks: Arc::new(Semaphore::new(asks)),
        }
    }

    pub fn revoke(&self) {
        *self.allowed.lock().unwrap() =
            Err(NotRead::Refused(Refusal::from(SharedRefusal::NotAllowed)));
    }
}

#[async_trait]
impl Access for FakeAccess {
    type Caller = Reader;

    async fn admit(&self) -> Result<Reader, NotRead> {
        self.asks.acquire().await.unwrap().forget();
        *self.asked.lock().unwrap() += 1;
        self.allowed.lock().unwrap().clone().map(|()| Reader)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Told(Value),
    Ended(String, Ended),
    TakenBack(String),
}

#[derive(Clone)]
pub struct FakeWriter {
    pub said: Arc<Mutex<Vec<Said>>>,
    pub writes: Arc<Semaphore>,
    pub next: Arc<Mutex<Written>>,
    pub closed: bool,
}

impl FakeWriter {
    pub fn new() -> Self {
        Self::gated(UNLIMITED)
    }

    pub fn gated(writes: usize) -> Self {
        Self {
            said: Arc::default(),
            writes: Arc::new(Semaphore::new(writes)),
            next: Arc::new(Mutex::new(Written::Yes)),
            closed: false,
        }
    }

    pub fn said(&self) -> Vec<Said> {
        self.said.lock().unwrap().clone()
    }

    pub fn told(&self) -> Vec<Value> {
        self.said()
            .into_iter()
            .filter_map(|said| match said {
                Said::Told(told) => Some(told),
                Said::Ended(..) | Said::TakenBack(_) => None,
            })
            .collect()
    }

    pub fn ended(&self) -> Option<Ended> {
        self.said().into_iter().find_map(|said| match said {
            Said::Ended(_, ended) => Some(ended),
            Said::Told(_) | Said::TakenBack(_) => None,
        })
    }
}

pub struct FakeOutlet {
    follow_id: String,
    writer: FakeWriter,
    ended: bool,
}

impl Writer for FakeWriter {
    type Outlet = FakeOutlet;

    fn outlet(&self, follow_id: &str) -> Option<FakeOutlet> {
        (!self.closed).then(|| FakeOutlet {
            follow_id: follow_id.to_owned(),
            writer: self.clone(),
            ended: false,
        })
    }
}

#[async_trait]
impl Outlet for FakeOutlet {
    async fn write(&mut self, told: Told, by: Instant) -> Written {
        let permit = nessa_timer::clock::timeout_at(by, self.writer.writes.acquire()).await;
        let Ok(permit) = permit else {
            return Written::No;
        };
        permit.unwrap().forget();
        let written = *self.writer.next.lock().unwrap();
        if written == Written::Yes {
            let told = on_the_wire(told);
            self.writer.said.lock().unwrap().push(Said::Told(told));
        }
        written
    }

    fn end(mut self, ended: Ended) {
        self.ended = true;
        let said = Said::Ended(self.follow_id.clone(), ended);
        self.writer.said.lock().unwrap().push(said);
    }
}

impl Drop for FakeOutlet {
    fn drop(&mut self) {
        if !self.ended {
            let said = Said::TakenBack(self.follow_id.clone());
            self.writer.said.lock().unwrap().push(said);
        }
    }
}

fn on_the_wire(told: Told) -> Value {
    let mut wire = serde_json::Map::from_iter([("followId".into(), told.follow_id.into())]);
    if let Some(place) = told.place {
        wire.insert("place".into(), place.as_str().into());
    }
    for (name, said) in [("whole", told.whole), ("more", told.more)] {
        if said {
            wire.insert(name.into(), true.into());
        }
    }
    if let Some(change) = told.change {
        wire.insert("change".into(), serde_json::from_str(&change).unwrap());
    }
    wire.into()
}

pub async fn quiet() {
    for _ in 0..40 {
        tokio::task::yield_now().await;
    }
}
