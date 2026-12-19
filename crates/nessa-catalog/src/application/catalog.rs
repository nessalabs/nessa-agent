use super::{CatalogMembers, CatalogSnapshot};
use crate::domain::{CatalogSource, OverrideState};
use nessa_catalog_core::snapshot::{decide_publish, PublishRefusal, SnapshotNumber};
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};
use nessa_types::agents::{AgentRegistry, ListedAgents};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;

pub trait CatalogReader: Send + Sync {
    fn current(&self) -> Arc<CatalogSnapshot>;
    fn changes(&self) -> watch::Receiver<SnapshotId>;
    fn admission(&self) -> CatalogAdmission;
}

#[derive(Default)]
struct Gate {
    readers: usize,
    writers_waiting: usize,
}

struct Shared {
    gate: Mutex<Gate>,
    turn: Condvar,
    current: Mutex<Arc<CatalogSnapshot>>,
    changes: watch::Sender<SnapshotId>,
}

impl Shared {
    fn gate(&self) -> MutexGuard<'_, Gate> {
        self.gate.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn snapshot(&self) -> Arc<CatalogSnapshot> {
        self.current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub struct CatalogAdmission {
    shared: Arc<Shared>,
    snapshot: Arc<CatalogSnapshot>,
}

impl CatalogAdmission {
    pub fn snapshot(&self) -> &CatalogSnapshot {
        &self.snapshot
    }
}

impl Drop for CatalogAdmission {
    fn drop(&mut self) {
        let mut gate = self.shared.gate();
        gate.readers -= 1;
        if gate.readers == 0 {
            self.shared.turn.notify_all();
        }
    }
}

#[derive(Clone)]
pub struct Catalog {
    shared: Arc<Shared>,
}

impl Catalog {
    pub fn start(
        revision: CatalogRevision,
        source: CatalogSource,
        members: CatalogMembers,
        override_state: OverrideState,
    ) -> Self {
        let first = Arc::new(CatalogSnapshot::new(
            SnapshotId::FIRST,
            revision,
            source,
            members,
            override_state,
        ));
        let (changes, _) = watch::channel(SnapshotId::FIRST);
        Self {
            shared: Arc::new(Shared {
                gate: Mutex::new(Gate::default()),
                turn: Condvar::new(),
                current: Mutex::new(first),
                changes,
            }),
        }
    }

    pub fn publish(
        &self,
        expected: SnapshotId,
        revision: CatalogRevision,
        source: CatalogSource,
        members: CatalogMembers,
        override_state: OverrideState,
    ) -> Result<SnapshotId, StalePublish> {
        let mut gate = self.shared.gate();
        gate.writers_waiting += 1;
        while gate.readers > 0 {
            gate = self
                .shared
                .turn
                .wait(gate)
                .unwrap_or_else(PoisonError::into_inner);
        }
        let current_id = self.shared.snapshot().id();
        let current_seq = SnapshotNumber::new(current_id.get()).expect("SnapshotId is >= 1");
        let expected_seq = SnapshotNumber::new(expected.get()).expect("SnapshotId is >= 1");
        let id = match decide_publish(current_seq, expected_seq) {
            Ok(_) => current_id.next(),
            Err(PublishRefusal::Stale { .. }) => {
                gate.writers_waiting -= 1;
                self.shared.turn.notify_all();
                return Err(StalePublish {
                    current: current_id.next(),
                });
            }
            Err(PublishRefusal::Exhausted { .. }) => {
                gate.writers_waiting -= 1;
                self.shared.turn.notify_all();
                return Err(StalePublish {
                    current: current_id,
                });
            }
        };
        *self
            .shared
            .current
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Arc::new(CatalogSnapshot::new(
            id,
            revision,
            source,
            members,
            override_state,
        ));
        self.shared.changes.send_replace(id);
        gate.writers_waiting -= 1;
        self.shared.turn.notify_all();
        drop(gate);
        Ok(id)
    }
}

impl CatalogReader for Catalog {
    fn current(&self) -> Arc<CatalogSnapshot> {
        self.shared.snapshot()
    }

    fn changes(&self) -> watch::Receiver<SnapshotId> {
        self.shared.changes.subscribe()
    }

    fn admission(&self) -> CatalogAdmission {
        let mut gate = self.shared.gate();
        while gate.writers_waiting > 0 {
            gate = self
                .shared
                .turn
                .wait(gate)
                .unwrap_or_else(PoisonError::into_inner);
        }
        gate.readers += 1;
        let snapshot = self.shared.snapshot();
        drop(gate);
        CatalogAdmission {
            shared: self.shared.clone(),
            snapshot,
        }
    }
}

pub struct CatalogAgents(pub Arc<dyn CatalogReader>);

impl ListedAgents for CatalogAgents {
    fn listed(&self) -> Arc<AgentRegistry> {
        self.0.current().members().agents().clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StalePublish {
    pub current: SnapshotId,
}
