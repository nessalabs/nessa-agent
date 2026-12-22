use super::halt::Halt;
use std::future::Future;
use tokio::sync::{watch, Mutex, MutexGuard};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sign {
    is_shut: bool,
    shuts: u64,
    interruptions: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum For {
    Work,
    Leaving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pass(u64);

pub(super) struct Turn<'a> {
    _held: MutexGuard<'a, ()>,
}

pub(super) struct Door {
    turn: Mutex<()>,
    deciding: Mutex<()>,
    sign: watch::Sender<Sign>,
}

impl Door {
    pub(super) fn new() -> Self {
        Self {
            turn: Mutex::new(()),
            deciding: Mutex::new(()),
            sign: watch::Sender::new(Sign::default()),
        }
    }

    pub(super) fn shut(&self) {
        self.sign.send_modify(|sign| {
            sign.is_shut = true;
            sign.shuts += 1;
        });
    }

    pub(super) fn open(&self) {
        self.sign.send_modify(|sign| {
            sign.is_shut = false;
            sign.interruptions += 1;
        });
    }

    pub(super) fn interrupt(&self) {
        self.sign.send_modify(|sign| sign.interruptions += 1);
    }

    pub(super) fn pass(&self) -> Pass {
        Pass(self.sign.borrow().shuts)
    }

    pub(super) async fn turn(&self, wanted: For) -> Result<Turn<'_>, Halt> {
        let held = self.turn.lock().await;
        if wanted == For::Work && self.sign.borrow().is_shut {
            return Err(Halt::Leaving);
        }
        Ok(Turn { _held: held })
    }

    pub(super) async fn decide(&self, pass: Pass) -> Result<Turn<'_>, Halt> {
        let held = self.deciding.lock().await;
        let sign = *self.sign.borrow();
        if sign.is_shut || sign.shuts != pass.0 {
            return Err(Halt::Leaving);
        }
        Ok(Turn { _held: held })
    }

    pub(super) async fn last_decision(&self) {
        drop(self.deciding.lock().await);
    }

    pub(super) async fn until_interrupted<T>(
        &self,
        work: impl Future<Output = Result<T, Halt>>,
    ) -> Result<T, Halt> {
        self.until(|_| true, work).await
    }

    pub(super) async fn until_shut<T>(
        &self,
        work: impl Future<Output = Result<T, Halt>>,
    ) -> Result<T, Halt> {
        self.until(|sign| sign.is_shut, work).await
    }

    async fn until<T>(
        &self,
        is_over: impl Fn(&Sign) -> bool + Send,
        work: impl Future<Output = Result<T, Halt>>,
    ) -> Result<T, Halt> {
        let mut sign = self.sign.subscribe();
        if sign.borrow_and_update().is_shut {
            return Err(Halt::Leaving);
        }
        let over = async {
            loop {
                if sign.changed().await.is_err() {
                    return Halt::Interrupted;
                }
                let now = *sign.borrow_and_update();
                if now.is_shut {
                    return Halt::Leaving;
                }
                if is_over(&now) {
                    return Halt::Interrupted;
                }
            }
        };
        tokio::select! {
            biased;
            halt = over => Err(halt),
            done = work => done,
        }
    }
}
