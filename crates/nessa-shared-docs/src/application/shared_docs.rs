use super::carrier::{until, Carried, Carrier, SharedDoc};
use super::ports::SharedDocPorts;
use crate::domain::{Rest, Then};
use nessa_timer::clock;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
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
}

impl SharedDocs {
    pub fn new(ports: SharedDocPorts) -> Self {
        Self {
            ports,
            running: Mutex::default(),
        }
    }

    fn running(&self) -> MutexGuard<'_, HashMap<String, Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, shared: SharedDoc) -> Running {
        let (asks, asked) = mpsc::channel(8);
        let (told, status) = watch::channel(Carried::Away);
        let carrier = Carrier::new(self.ports.clone(), shared.clone());
        Running {
            shared,
            asks,
            status,
            task: tokio::spawn(run(carrier, asked, told)),
        }
    }

    pub fn follow(&self, shared: SharedDoc) {
        let mut running = self.running();
        let page = shared.page.clone();
        if running.get(&page).is_none_or(|one| one.shared != shared) {
            let started = self.start(shared);
            running.insert(page, started);
        }
    }

    pub fn leave(&self, page: &str) {
        self.running().remove(page);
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
        self.follow(shared);
        let asks = self.running().get(&page).map(|one| one.asks.clone());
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

async fn run(mut carrier: Carrier, mut asks: mpsc::Receiver<Ask>, status: watch::Sender<Carried>) {
    let mut settle: Option<Settled> = None;
    let mut failures = 0;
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
                        Some(Ask::LookAgain) => {}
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
                settle = asker.or(settle);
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
                Some(Ask::Settle(asker)) => settle = Some(asker),
            },
        }
    }
}
