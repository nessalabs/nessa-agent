use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
};

use nessa_deployment_core::{Epoch, Fenced};

use crate::{
    application::{SealedReads, SealedRow, SealedRows, SecretError},
    domain::{SecretApplied, SecretRef, SecretRevision},
};

#[derive(Default)]
struct State {
    fence: u64,
    last: u64,
    rows: BTreeMap<SecretRef, (SecretRevision, SealedRow)>,
}

#[derive(Clone, Default)]
pub struct MemorySealedRows {
    state: Arc<Mutex<State>>,
}

impl MemorySealedRows {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn raise(&self, epoch: Epoch) -> Fenced {
        let mut state = self.state();
        let answer = epoch.against(state.fence);
        if answer == Fenced::Holds {
            state.fence = epoch.get();
        }
        answer
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl SealedReads for MemorySealedRows {
    fn load(&self, at: &SecretRef) -> Result<Option<(SecretRevision, SealedRow)>, SecretError> {
        Ok(self.state().rows.get(at).cloned())
    }
}

impl SealedRows for MemorySealedRows {
    fn apply(
        &self,
        epoch: Epoch,
        at: &SecretRef,
        expected: SecretRevision,
        row: Option<&SealedRow>,
    ) -> Result<SecretApplied, SecretError> {
        let mut state = self.state();
        if epoch.against(state.fence) == Fenced::Deposed {
            return Ok(SecretApplied::Deposed);
        }
        let current = state
            .rows
            .get(at)
            .map_or(SecretRevision::ABSENT, |(revision, _)| *revision);
        if current != expected {
            return Ok(SecretApplied::Stale(current));
        }
        match row {
            Some(row) => {
                state.last += 1;
                let revision = SecretRevision::new(state.last);
                state.rows.insert(at.clone(), (revision, row.clone()));
                Ok(SecretApplied::Applied(revision))
            }
            None => {
                state.rows.remove(at);
                Ok(SecretApplied::Applied(SecretRevision::ABSENT))
            }
        }
    }

    fn reads(self: Arc<Self>) -> Arc<dyn SealedReads> {
        self
    }
}
