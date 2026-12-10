use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;

use crate::agents::application::ports::AgentProbe;
use crate::agents::application::readiness::ReadAgentReadiness;
use crate::agents::domain::Readiness;
use nessa_protocol::agents::AgentId;

pub const READINESS_DEADLINE: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingFailure {
    Undetermined,
}

type Answers = Arc<Vec<(AgentId, Readiness)>>;

#[derive(Default)]
struct Kept {
    latest: Option<Answers>,
    running: bool,
    owed: bool,
}

impl Kept {
    fn settled(&self) -> bool {
        !self.running && !self.owed
    }
}

pub struct AgentReadinessCache {
    probe: Arc<dyn AgentProbe>,
    deadline: Duration,
    kept: Arc<Mutex<Kept>>,
    landed: watch::Sender<u64>,
}

impl AgentReadinessCache {
    pub fn new(probe: Arc<dyn AgentProbe>) -> Self {
        Self::with_deadline(probe, READINESS_DEADLINE)
    }

    pub fn with_deadline(probe: Arc<dyn AgentProbe>, deadline: Duration) -> Self {
        Self {
            probe,
            deadline,
            kept: Arc::new(Mutex::new(Kept::default())),
            landed: watch::channel(0).0,
        }
    }

    pub fn refresh(&self) {
        let mut kept = lock(&self.kept);
        if kept.running {
            kept.owed = true;
            return;
        }
        kept.running = true;
        drop(kept);
        let probe = self.probe.clone();
        let slot = self.kept.clone();
        let landed = self.landed.clone();
        tokio::spawn(async move {
            loop {
                let reading = probe.clone();
                let answers = tokio::task::spawn_blocking(move || {
                    ReadAgentReadiness {
                        probe: reading.as_ref(),
                    }
                    .all()
                })
                .await;
                let again = {
                    let mut kept = lock(&slot);
                    kept.latest = answers.ok().map(Arc::new);
                    let again = kept.owed;
                    kept.owed = false;
                    kept.running = again;
                    again
                };
                landed.send_modify(|count| *count = count.wrapping_add(1));
                if !again {
                    break;
                }
            }
        });
    }

    pub fn follow(self: &Arc<Self>, mut changes: watch::Receiver<()>) {
        self.refresh();
        let cache = Arc::downgrade(self);
        tokio::spawn(async move {
            while changes.changed().await.is_ok() {
                let Some(cache) = cache.upgrade() else { break };
                cache.refresh();
            }
        });
    }

    pub async fn kept(&self) -> Result<Vec<(AgentId, Readiness)>, ReadingFailure> {
        let mut landed = self.landed.subscribe();
        let settled = nessa_timer::clock::timeout(self.deadline, async {
            loop {
                {
                    let kept = lock(&self.kept);
                    if kept.settled() {
                        return kept.latest.clone();
                    }
                }
                if landed.changed().await.is_err() {
                    return None;
                }
            }
        })
        .await;
        match settled {
            Ok(Some(answers)) => Ok(answers.as_ref().clone()),
            Ok(None) | Err(_) => Err(ReadingFailure::Undetermined),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
#[path = "../../../tests/agents/readiness_cache.rs"]
mod tests;
