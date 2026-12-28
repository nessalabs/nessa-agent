use super::super::{ConversationError, ConversationService};
use super::mutation::SubmittedCommand;
use nessa_agent_ports::agent_execution::commands::{MutationFailure, MutationOutcome};
use nessa_conversation_core::ConversationId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmissionSettled {
    Taken,
    Conflict { other_taken: bool },
    Gone,
    Spent,
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ByAnswer {
    Settled(SubmissionSettled),
    Spent,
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
        Err(MutationFailure::Target(error))
            if matches!(
                error.cause(),
                ConversationError::NotFound
                    | ConversationError::Deleted
                    | ConversationError::Revoked
                    | ConversationError::RevokedAfterSave
            ) =>
        {
            ByAnswer::Settled(SubmissionSettled::Gone)
        }
        Err(_) => ByAnswer::Settled(SubmissionSettled::Later),
    }
}

fn dispatched(answer: &Result<SubmittedCommand, MutationFailure<ConversationError>>) -> bool {
    answer
        .as_ref()
        .is_ok_and(|submitted| submitted.progress.outcome() == Some(MutationOutcome::Dispatched))
}

impl ConversationService {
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
#[path = "../../../../tests/conversation/submission_settlement.rs"]
mod tests;
