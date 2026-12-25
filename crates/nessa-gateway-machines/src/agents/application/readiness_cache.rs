use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use tokio::sync::watch;

use crate::agents::application::ports::AgentProbe;
use crate::agents::application::readiness::ReadAgentReadiness;
use crate::agents::application::GatewayCatalog;
use crate::agents::domain::Readiness;
use nessa_types::agents::{AgentId, AgentRegistry};

pub const READINESS_DEADLINE: Duration = Duration::from_secs(5);
pub const UNSETTLED_RECHECK_FIRST: Duration = Duration::from_secs(10);
pub const UNSETTLED_RECHECK_MOST: Duration = Duration::from_secs(60);
pub const SETUP_OPEN_FOR: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingFailure {
    Undetermined,
    Lost,
}

type Answers = Arc<Vec<(AgentId, Readiness)>>;

#[derive(Clone)]
enum Reading {
    Answered(Answers),
    Lost,
}

#[derive(Default)]
struct Kept {
    latest: Option<Reading>,
    running: bool,
    owed: bool,
    asked_at: Option<nessa_timer::clock::Instant>,
}

impl Kept {
    fn settled(&self) -> bool {
        !self.running && !self.owed
    }
}

pub struct AgentReadinessCache {
    probe: Arc<dyn AgentProbe>,
    listing: Arc<OnceLock<GatewayCatalog>>,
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
            listing: Arc::default(),
            deadline,
            kept: Arc::new(Mutex::new(Kept::default())),
            landed: watch::channel(0).0,
        }
    }

    pub fn refresh(&self) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            tracing::warn!("agent readiness refresh asked for outside a runtime");
            return;
        };
        let mut kept = lock(&self.kept);
        if kept.running {
            kept.owed = true;
            return;
        }
        kept.running = true;
        drop(kept);
        runtime.spawn(probe_until_settled(
            self.probe.clone(),
            self.listing.clone(),
            self.kept.clone(),
            self.landed.clone(),
        ));
    }

    pub fn follow(
        self: &Arc<Self>,
        listing: Option<GatewayCatalog>,
        owners: impl IntoIterator<Item = watch::Receiver<()>>,
    ) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            tracing::warn!("agent readiness followed outside a runtime");
            return;
        };
        if let Some(listing) = listing {
            let _ = self.listing.set(listing);
        }
        self.refresh();
        for changes in owners.into_iter().chain(self.probe.changes()) {
            runtime.spawn(refresh_on_change(Arc::downgrade(self), changes));
        }
        runtime.spawn(recheck_while_unsettled(Arc::downgrade(self)));
    }

    pub async fn kept(&self) -> Result<Vec<(AgentId, Readiness)>, ReadingFailure> {
        lock(&self.kept).asked_at = Some(nessa_timer::clock::now());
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
            Ok(Some(Reading::Answered(answers))) => Ok(answers.as_ref().clone()),
            Ok(Some(Reading::Lost)) => Err(ReadingFailure::Lost),
            Ok(None) | Err(_) => Err(ReadingFailure::Undetermined),
        }
    }

    /// The last answer, without waiting for a probe or starting one: `None`
    /// before the first, and when it came apart.
    pub fn last(&self) -> Option<Vec<(AgentId, Readiness)>> {
        match &lock(&self.kept).latest {
            Some(Reading::Answered(answers)) => Some(answers.as_ref().clone()),
            Some(Reading::Lost) | None => None,
        }
    }

    fn setup_open(&self) -> bool {
        lock(&self.kept)
            .asked_at
            .is_some_and(|asked| nessa_timer::clock::now().duration_since(asked) < SETUP_OPEN_FOR)
    }

    fn unsettled(&self) -> bool {
        match &lock(&self.kept).latest {
            Some(Reading::Answered(answers)) => answers.iter().any(|(_, readiness)| {
                !matches!(readiness, Readiness::Ready | Readiness::NotConfigured)
            }),
            Some(Reading::Lost) | None => true,
        }
    }
}

async fn probe_until_settled(
    probe: Arc<dyn AgentProbe>,
    listing: Arc<OnceLock<GatewayCatalog>>,
    slot: Arc<Mutex<Kept>>,
    landed: watch::Sender<u64>,
) {
    loop {
        let reading = probe.clone();
        let agents = listing
            .get()
            .map_or_else(AgentRegistry::compiled, |catalog| {
                catalog.current().agents().clone()
            });
        let answers = nessa_telemetry::blocking(move || {
            ReadAgentReadiness {
                probe: reading.as_ref(),
            }
            .all(&agents)
        })
        .await;
        let reading = match answers {
            Ok(answers) => Reading::Answered(Arc::new(answers)),
            Err(failure) => {
                tracing::warn!(%failure, "agent readiness probe came apart");
                Reading::Lost
            }
        };
        let again = {
            let mut kept = lock(&slot);
            kept.latest = Some(reading);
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
}

async fn refresh_on_change(cache: Weak<AgentReadinessCache>, mut changes: watch::Receiver<()>) {
    while changes.changed().await.is_ok() {
        let Some(cache) = cache.upgrade() else { break };
        cache.refresh();
    }
}

async fn recheck_while_unsettled(cache: Weak<AgentReadinessCache>) {
    let mut wait = UNSETTLED_RECHECK_FIRST;
    loop {
        nessa_timer::clock::sleep(wait).await;
        let Some(cache) = cache.upgrade() else { break };
        if cache.setup_open() && cache.unsettled() {
            cache.refresh();
            wait = (wait * 2).min(UNSETTLED_RECHECK_MOST);
        } else {
            wait = UNSETTLED_RECHECK_FIRST;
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
