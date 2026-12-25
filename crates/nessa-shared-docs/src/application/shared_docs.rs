use super::app_mover::{AppMover, SharedApp};
use super::carrier::{until, wait_ms, Carried, Carrier, SharedDoc};
use super::ports::SharedDocPorts;
use super::rooms::Rooms;
use super::told::{Asker, Status};
use crate::domain::{Rest, Then};
use nessa_cloud_contract::Mode;
use nessa_cloud_sealing::Entropy;
use nessa_telemetry::Run;
use nessa_timer::clock;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

const STEADY: Duration = Duration::from_secs(30);
const SIGN_IN_WAIT: Duration = Duration::from_secs(300);
const REST_WAIT: Duration = Duration::from_secs(3_600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettleProblem {
    Later,
    SignedOut,
    Stopped(Rest),
    NotShared,
}

enum Ask {
    LookAgain,
    JoinAgain,
    Settle(Asker),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shared {
    Doc(SharedDoc),
    App(SharedApp),
}

impl From<SharedDoc> for Shared {
    fn from(doc: SharedDoc) -> Self {
        Self::Doc(doc)
    }
}

impl From<SharedApp> for Shared {
    fn from(app: SharedApp) -> Self {
        Self::App(app)
    }
}

impl Shared {
    pub fn page(&self) -> &str {
        match self {
            Self::Doc(doc) => &doc.page,
            Self::App(app) => &app.page,
        }
    }

    pub const fn mode(&self) -> Mode {
        match self {
            Self::Doc(doc) => doc.lock.mode(),
            Self::App(app) => app.lock.mode(),
        }
    }
}

enum Worker {
    Doc(Box<Carrier>),
    App(Box<AppMover>),
}

impl Worker {
    async fn turn(&mut self, settled: &mut Vec<Asker>, status: &Status) -> Then {
        match self {
            Self::Doc(carrier) => carrier.turn(settled, status).await,
            Self::App(mover) => mover.turn(settled, status).await,
        }
    }

    fn left(&mut self) {
        if let Self::Doc(carrier) = self {
            carrier.left();
        }
    }
}

struct Running {
    shared: Shared,
    settled_at: u64,
    asks: mpsc::Sender<Ask>,
    status: watch::Receiver<Carried>,
    task: JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub struct SharedDocs {
    ports: SharedDocPorts,
    running: Mutex<HashMap<String, Running>>,
    rooms: Arc<Rooms>,
    settles: AtomicU64,
}

impl SharedDocs {
    pub fn new(ports: SharedDocPorts) -> Self {
        Self {
            ports,
            running: Mutex::default(),
            rooms: Arc::default(),
            settles: AtomicU64::new(0),
        }
    }

    fn running(&self) -> MutexGuard<'_, HashMap<String, Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, shared: Shared) -> Running {
        let (asks, asked) = mpsc::channel(8);
        let (told, status) = Status::new(shared.page());
        let (ports, rooms) = (self.ports.clone(), self.rooms.clone());
        let entropy = self.ports.entropy.clone();
        let worker = match shared.clone() {
            Shared::Doc(doc) => Worker::Doc(Box::new(Carrier::new(ports, doc, rooms))),
            Shared::App(app) => Worker::App(Box::new(AppMover::new(ports, app, rooms))),
        };
        Running {
            shared,
            settled_at: 0,
            asks,
            status,
            task: tokio::spawn(run(worker, entropy, asked, told)),
        }
    }

    pub fn settles(&self) -> u64 {
        self.settles.load(Ordering::Acquire)
    }

    pub fn moved(&self) -> watch::Receiver<u64> {
        self.rooms.moved()
    }

    fn place(&self, running: &mut HashMap<String, Running>, shared: Shared) {
        if running
            .get(shared.page())
            .is_none_or(|one| one.shared != shared)
        {
            running.insert(shared.page().to_owned(), self.start(shared));
        }
    }

    pub fn follow(&self, shared: impl Into<Shared>, as_of: u64) {
        let shared = shared.into();
        let mut running = self.running();
        if !settled_after(&running, shared.page(), as_of) {
            self.place(&mut running, shared);
        }
    }

    pub fn leave_others(&self, kept: &HashSet<String>, as_of: u64) -> Vec<String> {
        let mut running = self.running();
        let gone = running
            .extract_if(|page, one| !kept.contains(page) && one.settled_at <= as_of)
            .map(|(page, _)| page);
        let gone: Vec<String> = gone.collect();
        gone.iter().for_each(|page| self.rooms.left(page));
        gone
    }

    pub fn status(&self, page: &str) -> Option<watch::Receiver<Carried>> {
        self.running().get(page).map(|one| one.status.clone())
    }

    fn ask(&self, page: Option<&str>, ask: impl Fn() -> Ask) {
        for (id, one) in &*self.running() {
            if page.is_none_or(|page| page == id) {
                let _asked_already = one.asks.try_send(ask());
            }
        }
    }

    pub fn look_again(&self, page: Option<&str>) {
        self.ask(page, || Ask::LookAgain);
    }

    pub fn keys_replaced(&self) {
        self.ask(None, || Ask::JoinAgain);
    }

    pub async fn settle(&self, shared: impl Into<Shared>) -> Result<(), SettleProblem> {
        let shared = shared.into();
        let page = shared.page().to_owned();
        let asks = {
            let mut running = self.running();
            self.place(&mut running, shared);
            running.get_mut(&page).map(|one| {
                one.settled_at = self.settles.fetch_add(1, Ordering::AcqRel) + 1;
                one.asks.clone()
            })
        };
        let (settled, answer) = oneshot::channel();
        asks.ok_or(SettleProblem::NotShared)?
            .send(Ask::Settle(Asker::here(settled)))
            .await
            .map_err(|_| SettleProblem::NotShared)?;
        let answer = answer.await.map_err(|_| SettleProblem::NotShared)?;
        answer.map_err(|then| match then {
            Then::JoinAgain { .. } | Then::ReadPage => SettleProblem::Later,
            Then::SignIn => SettleProblem::SignedOut,
            Then::Rest(rest) => SettleProblem::Stopped(rest),
        })
    }
}

fn settled_after(running: &HashMap<String, Running>, page: &str, as_of: u64) -> bool {
    running.get(page).is_some_and(|one| one.settled_at > as_of)
}

async fn run(
    mut worker: Worker,
    entropy: Arc<dyn Entropy>,
    mut asks: mpsc::Receiver<Ask>,
    status: Status,
) {
    let mut settle: Vec<Asker> = Vec::new();
    let mut failures = 0;
    let mut looks_again = false;
    loop {
        let started = clock::now();
        let connection = Run::of_work("shared_page");
        let ended = {
            let turn = connection.carry(worker.turn(&mut settle, &status));
            tokio::pin!(turn);
            loop {
                tokio::select! {
                    then = &mut turn => break Ok(then),
                    ask = asks.recv() => match ask {
                        None => return,
                        Some(Ask::LookAgain) => looks_again = true,
                        Some(Ask::JoinAgain) => break Err(None),
                        Some(Ask::Settle(asker)) => break Err(Some(asker)),
                    },
                }
            }
        };
        worker.left();
        let then = match ended {
            Ok(then) => then,
            Err(asker) => {
                settle.extend(asker);
                looks_again = false;
                continue;
            }
        };
        failures = if clock::now() - started >= STEADY {
            0
        } else {
            failures + 1
        };
        let then = match then {
            Then::SignIn if failures <= 1 => Then::AGAIN,
            Then::SignIn | Then::Rest(_) if std::mem::take(&mut looks_again) => Then::AGAIN,
            then => then,
        };
        let now = match then {
            Then::JoinAgain { .. } | Then::ReadPage => Carried::Away,
            Then::SignIn => Carried::SignedOut,
            Then::Rest(rest) => Carried::Resting(rest),
        };
        connection.within(|| status.is_now(now));
        let wait = match then {
            Then::JoinAgain {
                after_seconds: Some(seconds),
            } => Duration::from_secs(u64::from(seconds)),
            Then::JoinAgain {
                after_seconds: None,
            }
            | Then::ReadPage => Duration::from_millis(wait_ms(&*entropy, failures.max(1) - 1)),
            Then::SignIn => SIGN_IN_WAIT,
            Then::Rest(_) => REST_WAIT,
        };
        tokio::select! {
            () = until(Some(clock::now() + wait)) => {}
            ask = asks.recv() => match ask {
                None => return,
                Some(Ask::LookAgain | Ask::JoinAgain) => {}
                Some(Ask::Settle(asker)) => settle.push(asker),
            },
        }
    }
}
