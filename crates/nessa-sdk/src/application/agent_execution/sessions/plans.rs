//! The agent's plan, as the conversation keeps it: the newest plan a turn's
//! agent recorded, replacing the one before. The host decides what a valid
//! plan is and records only plans it accepted; this record keeps the steps
//! as the host gave them, as JSON text within [`PlanSteps::MAX_BYTES`].
//!
//! ```text
//! host accepts a plan ──record_plan──▶ SessionChange::Plan ──fold──▶ SessionSnapshot::plan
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
pub(super) fn next(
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
pub(super) fn admit_saved(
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

/// Checks a snapshot's plan: its turn is held and its sequence counts from 1.
pub(super) fn validate_saved(snapshot: &SessionSnapshot) -> Result<(), StorageError> {
    let Some(record) = &snapshot.plan else {
        return Ok(());
    };
    if !holds_turn(snapshot, &record.turn) {
        return Err(corrupt(
            "a plan names a turn the conversation does not hold",
        ));
    }
    if record.sequence == 0 {
        return Err(corrupt("a plan's sequence counts from 1"));
    }
    Ok(())
}

fn holds_turn(snapshot: &SessionSnapshot, turn: &ExecutionId) -> bool {
    snapshot
        .invocations
        .iter()
        .any(|record| &record.request.execution_id == turn)
}

fn corrupt(reason: &str) -> StorageError {
    StorageError::Corrupt(format!("plan record: {reason}"))
}
