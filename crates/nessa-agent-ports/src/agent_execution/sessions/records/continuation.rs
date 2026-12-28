//! Canonical owned semantic continuation and derived validated authorities.
use super::ProviderEvidence;
use crate::agent_execution::sessions::{
    queue_validation::QueueReplay,
    retained,
    validation::{self, InvocationContinuation},
    InvocationRecord, SessionChange, SessionSnapshot, StorageError,
};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, InvocationHistory};
use std::{collections::HashMap, mem::size_of};

#[doc(hidden)]
pub struct Continuation {
    #[doc(hidden)]
    pub snapshot: Option<SessionSnapshot>,
    pub(crate) positions: HashMap<ExecutionId, usize>,
    pub(crate) histories: HashMap<ExecutionId, InvocationHistory>,
    pub(in crate::agent_execution::sessions) invocations: Vec<InvocationContinuation>,
    pub(in crate::agent_execution::sessions) queue: QueueReplay,
    pub(in crate::agent_execution::sessions) evidence: ProviderEvidence,
    #[doc(hidden)]
    pub snapshot_bytes: usize,
    pub(crate) derived_bytes: usize,
    pub(crate) identity_bytes: usize,
}
impl Continuation {
    /// Validate one complete caller-selected checkpoint without rebuilding prior history.
    #[doc(hidden)]
    pub fn apply_unit(&mut self, changes: &[SessionChange]) -> Result<(), StorageError> {
        let mut undo = Vec::new();
        if let Err(refusal) = self.stage(changes, &mut undo) {
            self.rollback(undo);
            return Err(refusal.error);
        }
        Ok(())
    }
    #[doc(hidden)]
    pub fn empty() -> Self {
        let mut value = Self {
            snapshot: None,
            positions: HashMap::new(),
            histories: HashMap::new(),
            invocations: Vec::new(),
            queue: QueueReplay::empty(),
            evidence: ProviderEvidence::default(),
            snapshot_bytes: 0,
            derived_bytes: 0,
            identity_bytes: 0,
        };
        value.derived_bytes = value.derived_global();
        value
    }
    #[doc(hidden)]
    pub fn restore(snapshot: Option<SessionSnapshot>) -> Result<Self, StorageError> {
        let Some(snapshot) = snapshot else {
            return Ok(Self::empty());
        };
        let validated = validation::continuation(&snapshot)?;
        Ok(Self::from_validated(snapshot, validated))
    }
    pub(in crate::agent_execution::sessions) fn from_validated(
        snapshot: SessionSnapshot,
        validated: validation::ValidatedContinuation,
    ) -> Self {
        let validation::ValidatedContinuation {
            mut invocations,
            queue,
            evidence,
        } = validated;
        let mut positions = HashMap::with_capacity(snapshot.invocations.len());
        let mut histories = HashMap::with_capacity(snapshot.invocations.len());
        for (index, (record, state)) in snapshot
            .invocations
            .iter()
            .zip(&mut invocations)
            .enumerate()
        {
            positions.insert(record.request.execution_id.clone(), index);
            histories.insert(
                record.request.execution_id.clone(),
                state.history.take().expect("rebuilt history"),
            );
        }
        let snapshot_bytes = retained::snapshot(&snapshot);
        let identity_bytes = snapshot
            .invocations
            .iter()
            .map(|record| 2 * record.request.execution_id.as_str().len())
            .sum();
        let derived_bytes = 0;
        let mut continuation = Self {
            snapshot: Some(snapshot),
            positions,
            histories,
            invocations,
            queue,
            evidence,
            snapshot_bytes,
            derived_bytes,
            identity_bytes,
        };
        continuation.derived_bytes = continuation
            .derived_global()
            .saturating_add(
                continuation
                    .invocations
                    .iter()
                    .map(InvocationContinuation::retained_bytes)
                    .fold(0usize, usize::saturating_add),
            )
            .saturating_add(
                continuation
                    .histories
                    .values()
                    .map(InvocationHistory::allocation_bytes)
                    .fold(0usize, usize::saturating_add),
            );
        continuation
    }
    #[doc(hidden)]
    pub fn queue_is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

impl Continuation {
    /// The invocation saved as `id` and its index in admission order, found
    /// through [`Self::positions`] rather than a walk of the history.
    pub fn invocation(&self, id: &ExecutionId) -> Option<(usize, &InvocationRecord)> {
        let index = *self.positions.get(id)?;
        Some((index, self.snapshot.as_ref()?.invocations.get(index)?))
    }
}

impl Default for Continuation {
    fn default() -> Self {
        Self::empty()
    }
}

impl Continuation {
    pub(crate) fn derived_global(&self) -> usize {
        0usize
            .saturating_add(
                self.positions
                    .capacity()
                    .saturating_mul(size_of::<(ExecutionId, usize)>() + size_of::<usize>()),
            )
            .saturating_add(
                self.histories.capacity().saturating_mul(
                    size_of::<(ExecutionId, InvocationHistory)>() + size_of::<usize>(),
                ),
            )
            .saturating_add(
                self.invocations
                    .capacity()
                    .saturating_mul(size_of::<InvocationContinuation>()),
            )
            .saturating_add(self.identity_bytes)
            .saturating_add(self.queue.retained_bytes())
    }
    pub(super) fn derived_touched(&self, id: Option<&ExecutionId>) -> usize {
        self.derived_global().saturating_add(self.derived_owner(id))
    }
    pub(super) fn derived_owner(&self, id: Option<&ExecutionId>) -> usize {
        0usize
            .saturating_add(
                id.and_then(|id| self.positions.get(id))
                    .and_then(|index| self.invocations.get(*index))
                    .map_or(0, InvocationContinuation::retained_bytes),
            )
            .saturating_add(
                id.and_then(|id| self.histories.get(id))
                    .map_or(0, InvocationHistory::allocation_bytes),
            )
    }
}
