use super::{DeletionFailures, StopFailure};
use nessa_conversation_core::ConversationId;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex as StdMutex, MutexGuard, PoisonError,
    },
};
use tokio::sync::Notify;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Waiting {
    ForSlot,
    ForRelease,
}

impl Waiting {
    pub(super) fn after(failures: &DeletionFailures) -> Option<Self> {
        if failures.no_agent_slot {
            return Some(Self::ForSlot);
        }
        let still_stopping = matches!(failures.stop, Some(StopFailure::OverBudget));
        let still_runs = failures.services.is_some();
        (still_stopping || still_runs || failures.history_leased_elsewhere)
            .then_some(Self::ForRelease)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Claim {
    pub(super) id: ConversationId,
    pub(super) waiting: Waiting,
    pub(super) release_tries: u32,
    pub(super) generation: u64,
    pub(super) slots_freed: u64,
}

struct Entry {
    waiting: Waiting,
    release_tries: u32,
    generation: u64,
    due: bool,
}
#[derive(Default)]
struct Table {
    entries: HashMap<ConversationId, Entry>,
    generations: u64,
    slots_freed: u64,
}

#[derive(Default)]
pub(super) struct DeletionRetries {
    table: StdMutex<Table>,
    wake: Notify,
    running: AtomicBool,
}
impl DeletionRetries {
    pub(super) fn wait(&self, id: &ConversationId, waiting: Waiting) -> u64 {
        let mut table = self.table();
        table.generations += 1;
        let generation = table.generations;
        table.entries.insert(
            id.clone(),
            Entry {
                waiting,
                release_tries: 0,
                generation,
                due: waiting == Waiting::ForSlot,
            },
        );
        drop(table);
        self.wake.notify_one();
        generation
    }
    pub(super) fn slot_freed(&self) {
        let mut table = self.table();
        table.slots_freed += 1;
        for entry in table.entries.values_mut() {
            if entry.waiting == Waiting::ForSlot {
                entry.due = true;
            }
        }
        drop(table);
        self.wake.notify_one();
    }
    pub(super) fn due_again(&self, id: &ConversationId, generation: u64) {
        if let Some(entry) = self.table().entries.get_mut(id) {
            if entry.generation == generation {
                entry.due = true;
            }
        }
        self.wake.notify_one();
    }
    pub(super) async fn woken(&self) {
        self.wake.notified().await;
    }
    pub(super) fn claim_due(&self) -> Vec<Claim> {
        let mut table = self.table();
        let slots_freed = table.slots_freed;
        table
            .entries
            .iter_mut()
            .filter(|(_, entry)| entry.due)
            .map(|(id, entry)| {
                entry.due = false;
                Claim {
                    id: id.clone(),
                    waiting: entry.waiting,
                    release_tries: entry.release_tries,
                    generation: entry.generation,
                    slots_freed,
                }
            })
            .collect()
    }
    pub(super) fn requeue(&self, claim: &Claim, waiting: Waiting, release_tries: u32) {
        let mut table = self.table();
        let freed_during_the_try = table.slots_freed != claim.slots_freed;
        let Some(entry) = table.entries.get_mut(&claim.id) else {
            return;
        };
        if entry.generation != claim.generation {
            return;
        }
        entry.waiting = waiting;
        entry.release_tries = release_tries;
        entry.due = match waiting {
            Waiting::ForSlot => freed_during_the_try,
            Waiting::ForRelease => false,
        };
        let due = entry.due;
        drop(table);
        if due {
            self.wake.notify_one();
        }
    }
    pub(super) fn done(&self, claim: &Claim) {
        let mut table = self.table();
        if table
            .entries
            .get(&claim.id)
            .is_some_and(|entry| entry.generation == claim.generation)
        {
            table.entries.remove(&claim.id);
        }
    }
    pub(super) fn finished(&self, id: &ConversationId) {
        self.table().entries.remove(id);
    }
    pub(super) fn all_due(&self) {
        for entry in self.table().entries.values_mut() {
            entry.due = true;
        }
        self.wake.notify_one();
    }
    #[cfg(test)]
    pub(super) fn waiting_for(&self, id: &ConversationId) -> Option<(Waiting, u32)> {
        self.table()
            .entries
            .get(id)
            .map(|entry| (entry.waiting, entry.release_tries))
    }
    pub(super) fn start(&self) -> bool {
        !self.running.swap(true, Ordering::SeqCst)
    }
    pub(super) fn stopped(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
    #[cfg(test)]
    pub(super) fn running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
    fn table(&self) -> MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
