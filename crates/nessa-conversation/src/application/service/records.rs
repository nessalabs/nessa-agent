use super::{
    moving::handoffs::ForkSeed, sending::mutation::SubmissionPermit, sending::resumption::Retry,
    sharing::team_profiles::ChangedBy, AppReviews, ConversationError, ConversationService,
};
use nessa_agent_ports::agent_execution::sessions::HandoffIntent;
use nessa_conversation_core::ConversationId;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError, Weak},
};
use tokio::sync::{Mutex, OwnedMutexGuard, RwLockReadGuard};

const FIRST_SWEEP: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gate {
    SummaryWrites,
    Deletions,
    ModeChanges,
    Creations,
    Creation,
    ThreadFamilies,
    Forks,
    SteerSends,
}

const GATES: usize = 8;

impl Gate {
    fn index(self) -> usize {
        match self {
            Self::SummaryWrites => 0,
            Self::Deletions => 1,
            Self::ModeChanges => 2,
            Self::Creations => 3,
            Self::Creation => 4,
            Self::ThreadFamilies => 5,
            Self::Forks => 6,
            Self::SteerSends => 7,
        }
    }
}

#[derive(Default)]
pub(super) struct ConversationRecord {
    gates: [Weak<Mutex<()>>; GATES],
    pub(super) model_reconcile_owed: Option<String>,
    pub(super) unfinished: Option<Retry>,
    pub(super) fork: Option<ForkSeed>,
    pub(super) restart: Option<HandoffIntent>,
    pub(super) apps: Option<Arc<AppReviews>>,
    pub(super) leaves: bool,
}

impl ConversationRecord {
    fn is_empty(&self) -> bool {
        self.gates.iter().all(|gate| gate.strong_count() == 0)
            && self.model_reconcile_owed.is_none()
            && self.unfinished.is_none()
            && self.fork.is_none()
            && self.restart.is_none()
            && self.apps.is_none()
            && !self.leaves
    }
}

pub(super) struct ConversationRecords {
    table: StdMutex<Table>,
}

struct Table {
    records: HashMap<ConversationId, ConversationRecord>,
    unfinished: HashSet<ConversationId>,
    sweep_at: usize,
}

impl Default for ConversationRecords {
    fn default() -> Self {
        Self {
            table: StdMutex::new(Table {
                records: HashMap::new(),
                unfinished: HashSet::new(),
                sweep_at: FIRST_SWEEP,
            }),
        }
    }
}

impl Table {
    fn record(&mut self, id: &ConversationId) -> &mut ConversationRecord {
        if !self.records.contains_key(id) {
            if self.records.len() >= self.sweep_at {
                self.records.retain(|_, record| !record.is_empty());
                self.sweep_at = FIRST_SWEEP.max(self.records.len().saturating_mul(2));
            }
            self.records
                .insert(id.clone(), ConversationRecord::default());
        }
        self.records.get_mut(id).expect("the record was made above")
    }

    fn settle(&mut self, id: &ConversationId) {
        match self.records.get(id) {
            Some(record) if record.unfinished.is_some() => {
                if !self.unfinished.contains(id) {
                    self.unfinished.insert(id.clone());
                }
                return;
            }
            Some(record) if record.is_empty() => {
                self.records.remove(id);
            }
            _ => {}
        }
        self.unfinished.remove(id);
    }
}

impl ConversationRecords {
    fn table(&self) -> MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn gate(&self, gate: Gate) -> Gates<'_> {
        Gates {
            records: self,
            gate,
        }
    }

    pub(super) fn summary_writes(&self) -> Gates<'_> {
        self.gate(Gate::SummaryWrites)
    }

    pub(super) fn deletions(&self) -> Gates<'_> {
        self.gate(Gate::Deletions)
    }

    pub(super) fn mode_changes(&self) -> Gates<'_> {
        self.gate(Gate::ModeChanges)
    }

    pub(super) fn creations(&self) -> Gates<'_> {
        self.gate(Gate::Creations)
    }

    pub(super) fn creation(&self) -> Gates<'_> {
        self.gate(Gate::Creation)
    }

    pub(super) fn thread_families(&self) -> Gates<'_> {
        self.gate(Gate::ThreadFamilies)
    }

    pub(super) fn forks(&self) -> Gates<'_> {
        self.gate(Gate::Forks)
    }

    pub(super) fn steer_sends(&self) -> Gates<'_> {
        self.gate(Gate::SteerSends)
    }

    pub(super) fn with<R>(
        &self,
        id: &ConversationId,
        change: impl FnOnce(&mut ConversationRecord) -> R,
    ) -> R {
        let mut table = self.table();
        let answer = change(table.record(id));
        table.settle(id);
        answer
    }

    pub(super) fn read<R>(
        &self,
        id: &ConversationId,
        read: impl FnOnce(Option<&ConversationRecord>) -> R,
    ) -> R {
        read(self.table().records.get(id))
    }

    pub(super) fn each_unfinished(&self, mut change: impl FnMut(&ConversationId, &mut Retry)) {
        let mut table = self.table();
        let Table {
            records,
            unfinished,
            ..
        } = &mut *table;
        for id in unfinished.iter() {
            if let Some(retry) = records
                .get_mut(id)
                .and_then(|record| record.unfinished.as_mut())
            {
                change(id, retry);
            }
        }
    }

    fn gate_lock(&self, id: &ConversationId, gate: Gate) -> Arc<Mutex<()>> {
        let mut table = self.table();
        let slot = &mut table.record(id).gates[gate.index()];
        match slot.upgrade() {
            Some(lock) => lock,
            None => {
                let lock = Arc::new(Mutex::new(()));
                *slot = Arc::downgrade(&lock);
                lock
            }
        }
    }

    #[cfg(test)]
    pub(super) fn in_use(&self) -> usize {
        self.table()
            .records
            .values()
            .filter(|record| record.gates.iter().any(|gate| gate.strong_count() > 0))
            .count()
    }

    #[cfg(test)]
    pub(super) fn forks_waiting(&self) -> usize {
        self.table()
            .records
            .values()
            .filter(|record| record.fork.is_some())
            .count()
    }

    #[cfg(test)]
    pub(super) fn kept(&self) -> usize {
        self.table().records.len()
    }
}

pub(super) struct Gates<'a> {
    records: &'a ConversationRecords,
    gate: Gate,
}

impl Gates<'_> {
    pub(super) async fn lock(&self, id: &ConversationId) -> OwnedMutexGuard<()> {
        self.entry(id).lock_owned().await
    }

    pub(super) fn try_lock(&self, id: &ConversationId) -> Option<OwnedMutexGuard<()>> {
        self.entry(id).try_lock_owned().ok()
    }

    fn entry(&self, id: &ConversationId) -> Arc<Mutex<()>> {
        self.records.gate_lock(id, self.gate)
    }

    pub(super) fn hold(&self, id: &ConversationId) -> Arc<Mutex<()>> {
        self.entry(id)
    }

    pub(super) fn is_taken(&self, id: &ConversationId) -> bool {
        self.holders_and_waiters(id) > 0
    }

    pub(super) fn holders_and_waiters(&self, id: &ConversationId) -> usize {
        self.records.read(id, |record| {
            record.map_or(0, |record| record.gates[self.gate.index()].strong_count())
        })
    }
}

pub(super) struct SelectionHold<'a> {
    _admission: Option<RwLockReadGuard<'a, ()>>,
    guard: OwnedMutexGuard<()>,
}

#[derive(Clone, Copy)]
pub(super) struct SelectionHeld<'g> {
    _guard: &'g OwnedMutexGuard<()>,
}

impl<'g> SelectionHeld<'g> {
    pub(super) fn of_guard(guard: &'g OwnedMutexGuard<()>) -> Self {
        Self { _guard: guard }
    }
    pub(super) fn of_permit(permit: &'g SubmissionPermit) -> Self {
        Self::of_guard(&permit._selection)
    }
}

impl SelectionHold<'_> {
    pub(super) fn held(&self) -> SelectionHeld<'_> {
        SelectionHeld::of_guard(&self.guard)
    }
}

impl ConversationService {
    pub(super) async fn hold_selection(
        &self,
        id: &ConversationId,
        by: ChangedBy,
    ) -> Result<SelectionHold<'_>, ConversationError> {
        let admission = match by {
            ChangedBy::Profile { admitted: true } => None,
            _ => Some(self.admit().await?),
        };
        let guard = self.inner.records.mode_changes().lock(id).await;
        self.inner.environment.has_not_moved(id).await?;
        Ok(SelectionHold {
            _admission: admission,
            guard,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::{poll_fn, Future},
        task::Poll,
    };

    fn id(n: u32) -> ConversationId {
        ConversationId::new(&format!("00000000-0000-0000-0000-{n:012}")).unwrap()
    }

    #[tokio::test]
    async fn an_unpolled_lock_future_does_not_establish_waiter_order() {
        let records = ConversationRecords::default();
        let locks = records.summary_writes();
        let id = id(651);
        let held = locks.lock(&id).await;
        let mut unpolled = Box::pin(locks.entry(&id).lock_owned());
        assert_eq!(locks.holders_and_waiters(&id), 2);

        let mut first = Box::pin(locks.lock(&id));
        assert!(
            poll_fn(|cx| Poll::Ready(
                std::pin::pin!(tokio::task::unconstrained(first.as_mut()))
                    .poll(cx)
                    .is_pending()
            ))
            .await
        );
        assert_eq!(locks.holders_and_waiters(&id), 3);
        drop(held);
        let acquired_first = tokio::time::timeout(std::time::Duration::from_secs(5), first)
            .await
            .expect("the polled waiter acquires before the unpolled future");
        assert!(
            poll_fn(|cx| Poll::Ready(
                std::pin::pin!(tokio::task::unconstrained(unpolled.as_mut()))
                    .poll(cx)
                    .is_pending()
            ))
            .await
        );
        drop(acquired_first);
        let acquired_second = unpolled.await;
        drop(acquired_second);
        assert_eq!(records.in_use(), 0);
    }

    #[tokio::test]
    async fn one_gate_of_a_conversation_does_not_wait_for_another() {
        let records = ConversationRecords::default();
        let id = id(1);
        let _deleting = records.deletions().lock(&id).await;
        assert!(records.mode_changes().try_lock(&id).is_some());
        assert!(records.summary_writes().try_lock(&id).is_some());
        assert!(records.deletions().try_lock(&id).is_none());
    }

    #[tokio::test]
    async fn a_sweep_keeps_records_that_are_held_or_owed() {
        let records = ConversationRecords::default();
        let (held_id, marked, owed) = (id(5), id(6), id(7));
        let held = records.mode_changes().lock(&held_id).await;
        records.with(&held_id, |_| ());
        records.with(&marked, |record| record.unfinished = Some(Retry::default()));
        records.with(&owed, |record| {
            record.model_reconcile_owed = Some("request".into())
        });
        for n in 1000..(1000 + FIRST_SWEEP as u32 * 4) {
            drop(records.creation().lock(&id(n)).await);
        }
        assert!(records.mode_changes().try_lock(&held_id).is_none());
        assert_eq!(records.mode_changes().holders_and_waiters(&held_id), 1);
        assert!(records.read(&marked, |record| record
            .is_some_and(|r| r.unfinished.is_some())));
        assert!(records.read(&owed, |record| record
            .is_some_and(|r| r.model_reconcile_owed.is_some())));
        let mut walked = Vec::new();
        records.each_unfinished(|id, _| walked.push(id.clone()));
        assert_eq!(walked, vec![marked]);
        drop(held);
    }

    #[tokio::test]
    async fn records_nobody_holds_are_swept() {
        let records = ConversationRecords::default();
        for n in 0..(FIRST_SWEEP as u32 * 4) {
            drop(records.creation().lock(&id(n)).await);
        }
        assert_eq!(records.in_use(), 0);
        assert!(records.kept() <= FIRST_SWEEP, "kept {}", records.kept());
    }

    #[test]
    fn only_marked_conversations_are_walked_for_retries() {
        let records = ConversationRecords::default();
        let (marked, other) = (id(3), id(4));
        records.with(&other, |record| {
            record.model_reconcile_owed = Some("request".into())
        });
        records.with(&marked, |record| record.unfinished = Some(Retry::default()));
        let mut walked = Vec::new();
        records.each_unfinished(|id, _| walked.push(id.clone()));
        assert_eq!(walked, vec![marked.clone()]);
        records.with(&marked, |record| record.unfinished = None);
        let mut walked = 0;
        records.each_unfinished(|_, _| walked += 1);
        assert_eq!(walked, 0);
        assert_eq!(records.kept(), 1);
    }

    #[test]
    fn owed_state_is_kept_until_it_is_cleared() {
        let records = ConversationRecords::default();
        let id = id(2);
        records.with(&id, |record| {
            record.model_reconcile_owed = Some("request".into())
        });
        assert!(records.read(&id, |record| record
            .is_some_and(|r| r.model_reconcile_owed.is_some())));
        records.with(&id, |record| record.model_reconcile_owed = None);
        assert_eq!(records.kept(), 0);
    }
}
