//! What one keyed submission did, read from the conversation's own record
//! when its answer cannot say.
//!
//! A submission keyed by a request and a turn id answers the same forever.
//! A dispatch is a turn taken. A request cut off after its attempt was saved
//! (the gateway stopped, or queueing failed after the save) is spent: its
//! answer never says whether the turn is there, so only the conversation's
//! committed history decides. A spent request whose turn is not there never
//! gets one later, so a sender moves on to a new request and turn id.
//!
//! A request already used for another submission conflicts. This one was
//! never taken under it; a turn on record there is the other submission's,
//! and the record says only whether that one is.
//!
//! ```text
//! answer ── Ok, dispatched ─────────────────────────────▶ Taken
//!        ├─ Ok, not dispatched | interrupted
//!        │  | unavailable after save ──▶ record ── turn ─▶ Taken
//!        │                                     ├── no turn ─▶ Spent
//!        │                                     └── unreadable ─▶ Later
//!        ├─ conflict | idempotency conflict ──▶ record ── turn ─▶ Conflict { other_taken }
//!        │                                           ├── no turn ─▶ Conflict { !other_taken }
//!        │                                           └── unreadable ─▶ Later
//!        ├─ conversation gone, deleted or revoked ──────▶ Gone
//!        └─ anything else (refused before a save) ──────▶ Later
//! ```
//!
//! The issue brief relay and `create_thread`'s first message both settle
//! their sends here.
use super::mutation::SubmittedCommand;
use super::{ConversationError, ConversationService};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::commands::{MutationFailure, MutationOutcome};

/// Where one keyed submission ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmissionSettled {
    /// Its turn is in the conversation's history.
    Taken,
    /// The request was already used for another submission; this one was
    /// not taken. `other_taken` says whether that one's turn is in the
    /// conversation's history.
    Conflict { other_taken: bool },
    /// The conversation is gone; no turn will be taken there.
    Gone,
    /// The request is spent and its turn is not there: send again under a
    /// new request and turn id.
    Spent,
    /// Nothing was saved, or the record could not be read: the same request
    /// may be sent again.
    Later,
}

/// How a submission's own answer settles it, before the record is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ByAnswer {
    Settled(SubmissionSettled),
    /// Spent: the record says whether its turn is there.
    Spent,
    /// Used for another submission: the record says whether that one's
    /// turn is there.
    Conflict,
}

fn settled_by_answer<T>(
    answer: &Result<T, MutationFailure<ConversationError>>,
    dispatched: bool,
) -> ByAnswer {
    match answer {
        Ok(_) if dispatched => ByAnswer::Settled(SubmissionSettled::Taken),
        Ok(_) => ByAnswer::Spent,
        Err(MutationFailure::Interrupted(_)) => ByAnswer::Spent,
        Err(MutationFailure::Target(ConversationError::UnavailableAfterSave)) => ByAnswer::Spent,
        Err(
            MutationFailure::Conflict
            | MutationFailure::Target(ConversationError::IdempotencyConflict),
        ) => ByAnswer::Conflict,
        Err(MutationFailure::Target(
            ConversationError::NotFound
            | ConversationError::Deleted
            | ConversationError::Revoked
            | ConversationError::RevokedAfterSave,
        )) => ByAnswer::Settled(SubmissionSettled::Gone),
        Err(_) => ByAnswer::Settled(SubmissionSettled::Later),
    }
}

fn dispatched(answer: &Result<SubmittedCommand, MutationFailure<ConversationError>>) -> bool {
    answer
        .as_ref()
        .is_ok_and(|submitted| submitted.progress.outcome() == Some(MutationOutcome::Dispatched))
}

impl ConversationService {
    /// Settle the submission of turn `execution` to `id` from its answer, and
    /// from the conversation's committed history where the answer is spent.
    pub async fn settle_submission(
        &self,
        id: &ConversationId,
        execution: &str,
        answer: &Result<SubmittedCommand, MutationFailure<ConversationError>>,
    ) -> SubmissionSettled {
        let by_answer = settled_by_answer(answer, dispatched(answer));
        let saved = match by_answer {
            ByAnswer::Settled(settled) => return settled,
            ByAnswer::Spent | ByAnswer::Conflict => self.execution_saved(id, execution).await,
        };
        match (by_answer, saved) {
            (_, Err(_)) => SubmissionSettled::Later,
            (ByAnswer::Conflict, Ok(other_taken)) => SubmissionSettled::Conflict { other_taken },
            (_, Ok(true)) => SubmissionSettled::Taken,
            (_, Ok(false)) => SubmissionSettled::Spent,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/submission_settlement.rs"]
mod tests;
