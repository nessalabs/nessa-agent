use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tokio::sync::Notify;
use zeroize::Zeroizing;

use super::{keys::hold, Session, Sessions, StoreProblem};

const MOST_READS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignIn {
    pub session: Session,
    pub token: Zeroizing<String>,
}

#[async_trait]
pub trait SignIns: Send + Sync {
    fn generation(&self) -> Option<u64>;

    async fn read(&self) -> Result<Option<(u64, SignIn)>, StoreProblem>;
}

struct Held {
    generation: u64,
    sign_in: Option<SignIn>,
}

#[derive(Default)]
struct State {
    changes: u64,
    held: Option<Held>,
}

pub struct SignedIn {
    sign_ins: Arc<dyn SignIns>,
    state: Mutex<State>,
    changed: Notify,
}

impl SignedIn {
    #[must_use]
    pub fn new(sign_ins: Arc<dyn SignIns>) -> Self {
        Self {
            sign_ins,
            state: Mutex::default(),
            changed: Notify::new(),
        }
    }

    #[must_use]
    pub fn generation(&self) -> Option<u64> {
        self.sign_ins.generation()
    }

    pub fn changes(&self) {
        {
            let mut state = hold(&self.state);
            state.changes += 1;
            state.held = None;
        }
        self.changed.notify_one();
    }

    pub(super) async fn changed(&self) {
        self.changed.notified().await;
    }

    pub async fn look(&self) -> Result<Option<Session>, StoreProblem> {
        for _ in 0..MOST_READS {
            let generation = self.generation().ok_or(StoreProblem::Locked)?;
            let changes = {
                let state = hold(&self.state);
                if let Some(held) = &state.held {
                    if held.generation == generation {
                        return Ok(held.sign_in.as_ref().map(|one| one.session.clone()));
                    }
                }
                state.changes
            };
            let read = self.sign_ins.read().await?;
            let held = match read {
                Some((generation, sign_in)) => Held {
                    generation,
                    sign_in: Some(sign_in),
                },
                None => Held {
                    generation,
                    sign_in: None,
                },
            };
            let mut state = hold(&self.state);
            if state.changes == changes {
                state.held = Some(held);
            }
        }
        Err(StoreProblem::Unavailable)
    }

    #[must_use]
    pub fn sign_in(&self) -> Option<SignIn> {
        let generation = self.generation()?;
        let state = hold(&self.state);
        let held = state.held.as_ref()?;
        (held.generation == generation)
            .then(|| held.sign_in.clone())
            .flatten()
    }
}

impl Sessions for SignedIn {
    fn current(&self) -> Option<Session> {
        self.sign_in().map(|one| one.session)
    }
}
