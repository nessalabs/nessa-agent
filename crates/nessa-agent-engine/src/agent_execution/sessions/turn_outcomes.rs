//! What the host found a turn ended as, beside what the agent reported: a
//! fact only the host can know, such as its model egress refusing the turn's
//! requests. The host encodes it and decodes it; this record keeps the bytes
//! as given, at most one per turn, never replaced.
//!
//! ```text
//! host learns why a turn ended ──record_turn_outcome──▶ SessionChange::TurnOutcome ──fold──▶ SessionSnapshot::turn_outcomes
//! ```
use super::{SessionSnapshot, StorageError};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use std::fmt;

/// The host's encoding of why a turn ended: at most [`Self::MAX_BYTES`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostTurnOutcome(Box<[u8]>);

impl HostTurnOutcome {
    /// The largest encoding a conversation keeps, in bytes.
    pub const MAX_BYTES: usize = 1024;

    /// Wraps the host's encoding. `None` when `bytes` is empty or longer
    /// than [`Self::MAX_BYTES`].
    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        (!bytes.is_empty() && bytes.len() <= Self::MAX_BYTES).then(|| Self(bytes.into()))
    }

    /// The host's encoding, exactly as it was given.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Why one turn ended, as its host recorded it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOutcomeRecord {
    /// The turn: one the conversation accepted.
    pub turn: ExecutionId,
    /// The host's encoding.
    pub outcome: HostTurnOutcome,
}

/// Why a turn's outcome was not recorded.
#[derive(Debug)]
pub enum TurnOutcomeError {
    /// The conversation is not loaded here.
    NotLoaded,
    /// The turn is not one the conversation accepted.
    UnknownTurn,
    /// The turn already has a different outcome; the first one stays.
    Recorded(TurnOutcomeRecord),
    /// Recorded here, not yet saved: the next save carries it.
    Storage(StorageError),
}

impl fmt::Display for TurnOutcomeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLoaded => f.write_str("the conversation is not loaded"),
            Self::UnknownTurn => {
                f.write_str("the outcome names a turn the conversation does not hold")
            }
            Self::Recorded(_) => f.write_str("the turn already has another outcome"),
            Self::Storage(error) => write!(f, "the outcome was not saved: {error}"),
        }
    }
}

impl std::error::Error for TurnOutcomeError {}

/// The record to add for `turn` with `outcome`: `None` when the snapshot
/// already holds that same record.
pub(super) fn next(
    snapshot: &SessionSnapshot,
    holds: impl FnOnce(&ExecutionId) -> bool,
    turn: ExecutionId,
    outcome: HostTurnOutcome,
) -> Result<Option<TurnOutcomeRecord>, TurnOutcomeError> {
    if !holds(&turn) {
        return Err(TurnOutcomeError::UnknownTurn);
    }
    let record = TurnOutcomeRecord { turn, outcome };
    match of_turn(snapshot, &record.turn) {
        Some(existing) if *existing == record => Ok(None),
        Some(existing) => Err(TurnOutcomeError::Recorded(existing.clone())),
        None => Ok(Some(record)),
    }
}

/// The outcome `snapshot` holds for `turn`.
pub(super) fn of_turn<'a>(
    snapshot: &'a SessionSnapshot,
    turn: &ExecutionId,
) -> Option<&'a TurnOutcomeRecord> {
    snapshot
        .turn_outcomes
        .iter()
        .find(|record| &record.turn == turn)
}

/// Checks a saved outcome against the snapshot it follows: its turn is held,
/// as `holds` finds the snapshot's turns, and has no outcome yet.
pub(super) fn admit_saved(
    snapshot: &SessionSnapshot,
    holds: impl FnOnce(&ExecutionId) -> bool,
    record: &TurnOutcomeRecord,
) -> Result<(), StorageError> {
    if !holds(&record.turn) {
        return Err(corrupt(
            "an outcome names a turn the conversation does not hold",
        ));
    }
    if of_turn(snapshot, &record.turn).is_some() {
        return Err(corrupt("a turn has a second outcome"));
    }
    Ok(())
}

/// Checks a snapshot's outcomes: each names a held turn, and no turn twice.
pub(super) fn validate_saved(snapshot: &SessionSnapshot) -> Result<(), StorageError> {
    for (index, record) in snapshot.turn_outcomes.iter().enumerate() {
        if !snapshot
            .invocations
            .iter()
            .any(|invocation| invocation.request.execution_id == record.turn)
        {
            return Err(corrupt(
                "an outcome names a turn the conversation does not hold",
            ));
        }
        if snapshot.turn_outcomes[..index]
            .iter()
            .any(|earlier| earlier.turn == record.turn)
        {
            return Err(corrupt("a turn has a second outcome"));
        }
    }
    Ok(())
}

fn corrupt(reason: &str) -> StorageError {
    StorageError::Corrupt(format!("turn outcome record: {reason}"))
}
