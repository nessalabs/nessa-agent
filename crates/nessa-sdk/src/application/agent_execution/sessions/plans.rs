//! The agent's plans, as the conversation keeps them: each turn's last plan.
//! The newest is [`SessionSnapshot::plan`]; when a plan from another turn
//! replaces it, it moves to [`SessionSnapshot::earlier_plans`], so each turn
//! that planned keeps the plan it ended with, in one place. The host decides
//! what a valid plan is and records only plans it accepted; a record keeps
//! the steps as the host gave them, as JSON text within [`PlanSteps::MAX_BYTES`].
//! There is one record at most for each turn the snapshot holds, so the plans
//! grow with the history as its turns do, and are kept as long as they are.
//!
//! ```text
//! host accepts a plan ──record_plan──▶ SessionChange::Plan ──fold──▶ SessionSnapshot::plan
//!                                                          └─ the turn it replaced ──▶ earlier_plans
//! ```
use super::{SessionSnapshot, StorageError};
use crate::domain::agent_execution::executions::ExecutionId;
use std::fmt;

/// A plan's steps as the host encoded them: one JSON array, at most
/// [`Self::MAX_BYTES`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanSteps(Box<str>);

impl PlanSteps {
    /// Most bytes a plan's encoded steps take.
    pub const MAX_BYTES: usize = 16_384;

    /// Own `json` when it is one JSON array within [`Self::MAX_BYTES`].
    ///
    /// # Errors
    /// [`PlanValueError`] past the bound or when `json` is not an array.
    pub fn new(json: impl Into<String>) -> Result<Self, PlanValueError> {
        let json = json.into();
        if json.len() > Self::MAX_BYTES {
            return Err(PlanValueError);
        }
        match serde_json::from_str::<serde_json::Value>(&json) {
            Ok(serde_json::Value::Array(_)) => Ok(Self(json.into_boxed_str())),
            _ => Err(PlanValueError),
        }
    }

    /// The steps as encoded.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Steps that are not one JSON array within [`PlanSteps::MAX_BYTES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanValueError;

impl fmt::Display for PlanValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a plan's steps are one JSON array within its bound")
    }
}

impl std::error::Error for PlanValueError {}

/// The conversation's plan, as a turn's agent last recorded it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanRecord {
    /// The turn whose agent recorded it: one the conversation accepted.
    pub turn: ExecutionId,
    /// How many plans the conversation has recorded, this one included:
    /// the first is 1, and each next one is one more.
    pub sequence: u64,
    /// The steps, as the host accepted them.
    pub steps: PlanSteps,
}

/// Why a plan was not recorded.
#[derive(Debug)]
pub enum PlanRecordError {
    /// The conversation is not loaded here.
    NotLoaded,
    /// The turn is not one the conversation accepted.
    UnknownTurn,
    /// Recorded here, not yet saved: the next save carries it.
    Storage(StorageError),
}

impl fmt::Display for PlanRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLoaded => f.write_str("the conversation is not loaded"),
            Self::UnknownTurn => {
                f.write_str("the plan names a turn the conversation does not hold")
            }
            Self::Storage(error) => write!(f, "the plan was not saved: {error}"),
        }
    }
}

impl std::error::Error for PlanRecordError {}

/// The record that follows `snapshot`'s plan for `turn` with `steps`, or
/// [`PlanRecordError::UnknownTurn`] when `holds` says `snapshot` has no such
/// turn.
pub(crate) fn next(
    snapshot: &SessionSnapshot,
    holds: impl FnOnce(&ExecutionId) -> bool,
    turn: ExecutionId,
    steps: PlanSteps,
) -> Result<PlanRecord, PlanRecordError> {
    if !holds(&turn) {
        return Err(PlanRecordError::UnknownTurn);
    }
    Ok(PlanRecord {
        turn,
        sequence: snapshot
            .plan
            .as_ref()
            .map_or(1, |plan| plan.sequence.saturating_add(1)),
        steps,
    })
}

/// Checks a saved plan against the snapshot it follows: its turn is held,
/// as `holds` finds the snapshot's turns, and it is the next one recorded.
pub(crate) fn admit_saved(
    snapshot: &SessionSnapshot,
    holds: impl FnOnce(&ExecutionId) -> bool,
    record: &PlanRecord,
) -> Result<(), StorageError> {
    if !holds(&record.turn) {
        return Err(corrupt(
            "a plan names a turn the conversation does not hold",
        ));
    }
    let expected = snapshot
        .plan
        .as_ref()
        .map_or(1, |plan| plan.sequence.saturating_add(1));
    if record.sequence != expected {
        return Err(corrupt("a plan is not the next one recorded"));
    }
    Ok(())
}

/// What folding one plan record changed, so it can be undone exactly.
#[derive(Debug)]
pub(crate) struct PlanFold {
    previous: Option<PlanRecord>,
    moved: bool,
    dropped: Option<(usize, PlanRecord)>,
}

/// Fold `record` into `snapshot`: it becomes the newest plan. The plan it
/// replaces, when it is another turn's, becomes that turn's earlier plan;
/// an earlier plan of `record`'s own turn is replaced by it.
pub(crate) fn fold(snapshot: &mut SessionSnapshot, record: PlanRecord) -> PlanFold {
    let dropped = snapshot
        .earlier_plans
        .iter()
        .position(|earlier| earlier.turn == record.turn)
        .map(|at| (at, snapshot.earlier_plans.remove(at)));
    let previous = snapshot.plan.replace(record);
    let moved = match &previous {
        Some(previous) if Some(&previous.turn) != snapshot.plan.as_ref().map(|plan| &plan.turn) => {
            snapshot.earlier_plans.push(previous.clone());
            true
        }
        _ => false,
    };
    PlanFold {
        previous,
        moved,
        dropped,
    }
}

/// Undo what [`fold`] did.
pub(crate) fn unfold(snapshot: &mut SessionSnapshot, fold: PlanFold) {
    if fold.moved {
        snapshot.earlier_plans.pop();
    }
    snapshot.plan = fold.previous;
    if let Some((at, record)) = fold.dropped {
        snapshot.earlier_plans.insert(at, record);
    }
}

/// Checks a snapshot's plans: each names a turn it holds, sequences count
/// from 1 and rise from the oldest earlier plan to the newest plan, and no
/// turn has two.
pub(crate) fn validate_saved(snapshot: &SessionSnapshot) -> Result<(), StorageError> {
    if snapshot.plan.is_none() && !snapshot.earlier_plans.is_empty() {
        return Err(corrupt("an earlier plan without a newest one"));
    }
    if snapshot.plan.is_none() {
        return Ok(());
    }
    let held: std::collections::HashSet<&ExecutionId> = snapshot
        .invocations
        .iter()
        .map(|record| &record.request.execution_id)
        .collect();
    let mut last = 0;
    let mut turns = std::collections::HashSet::new();
    for record in snapshot.earlier_plans.iter().chain(snapshot.plan.as_ref()) {
        if !held.contains(&record.turn) {
            return Err(corrupt(
                "a plan names a turn the conversation does not hold",
            ));
        }
        if record.sequence <= last {
            return Err(corrupt("plans' sequences count from 1 and rise"));
        }
        if !turns.insert(&record.turn) {
            return Err(corrupt("a turn keeps one plan"));
        }
        last = record.sequence;
    }
    Ok(())
}

fn corrupt(reason: &str) -> StorageError {
    StorageError::Corrupt(format!("plan record: {reason}"))
}
