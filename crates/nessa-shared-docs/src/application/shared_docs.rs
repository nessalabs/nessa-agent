use super::carrier::{until, Carried, Carrier, SharedDoc};
use super::ports::SharedDocPorts;
use super::rooms::Rooms;
use crate::domain::{Rest, Then};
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

type Settled = oneshot::Sender<Result<(), Then>>;

enum Ask {
    LookAgain,
    JoinAgain,
    Settle(Settled),
}

struct Running {
    shared: SharedDoc,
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

    fn start(&self, shared: SharedDoc) -> Running {
        let (asks, asked) = mpsc::channel(8);
        let (told, status) = watch::channel(Carried::Away);
        let carrier = Carrier::new(self.ports.clone(), shared.clone(), self.rooms.clone());
        Running {
            shared,
            settled_at: 0,
            asks,
            status,
            task: tokio::spawn(run(carrier, asked, told)),
        }
    }

    pub fn settles(&self) -> u64 {
        self.settles.load(Ordering::Acquire)
    }

    pub fn moved(&self) -> watch::Receiver<u64> {
        self.rooms.moved()
    }

    fn place(&self, running: &mut HashMap<String, Running>, shared: SharedDoc) {
        if running
            .get(&shared.page)
            .is_none_or(|one| one.shared != shared)
        {
            running.insert(shared.page.clone(), self.start(shared));
        }
    }

    pub fn follow(&self, shared: SharedDoc, as_of: u64) {
        let mut running = self.running();
        if !settled_after(&running, &shared.page, as_of) {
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

    pub async fn settle(&self, shared: SharedDoc) -> Result<(), SettleProblem> {
        let page = shared.page.clone();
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
            .send(Ask::Settle(settled))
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

async fn run(mut carrier: Carrier, mut asks: mpsc::Receiver<Ask>, status: watch::Sender<Carried>) {
    let mut settle: Vec<Settled> = Vec::new();
    let mut failures = 0;
    let mut looks_again = false;
    loop {
        let started = clock::now();
        let ended = {
            let turn = carrier.turn(&mut settle, &status);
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
        carrier.left();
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
        status.send_replace(match then {
            Then::JoinAgain { .. } | Then::ReadPage => Carried::Away,
            Then::SignIn => Carried::SignedOut,
            Then::Rest(rest) => Carried::Resting(rest),
        });
        let wait = match then {
            Then::JoinAgain {
                after_seconds: Some(seconds),
            } => Duration::from_secs(u64::from(seconds)),
            Then::JoinAgain {
                after_seconds: None,
            }
            | Then::ReadPage => Duration::from_millis(carrier.wait_ms(failures.max(1) - 1)),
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
