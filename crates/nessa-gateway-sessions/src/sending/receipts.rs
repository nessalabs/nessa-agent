use nessa_agent_ports::agent_execution::commands::{CreationStage, MutationOutcome, MutationStage};
use nessa_agent_ports::agent_execution::sessions::{NoteRetirementReason, NoteState};
use nessa_contract_sessions::shapes::{
    ConversationCommandOutcome as Outcome, ConversationCommandReceipt,
    ConversationCommandStage as Stage, ConversationDisposition as WireDisposition,
    ConversationMessageReceipt, ConversationMessageRetiredReason, ConversationMessageState,
    ConversationMessageStatusResult, ConversationReceipt as WireReceipt, ConversationReceiptResult,
};
use nessa_session_view::view::{ConversationDisposition, SubmissionReceipt};

use super::{LeftNote, Progress};

pub(super) fn submitted(receipt: SubmissionReceipt) -> WireReceipt {
    WireReceipt {
        execution_id: receipt.execution_id,
        disposition: match receipt.disposition {
            ConversationDisposition::Queued => WireDisposition::Queued,
            ConversationDisposition::Injected => WireDisposition::Injected,
            ConversationDisposition::Settled => WireDisposition::Settled,
        },
    }
}

fn stage(stage: MutationStage) -> Stage {
    match stage {
        MutationStage::Accepted => Stage::Accepted,
        MutationStage::Attempted => Stage::Attempted,
        MutationStage::Settled => Stage::Settled,
    }
}

fn outcome(outcome: MutationOutcome) -> Outcome {
    match outcome {
        MutationOutcome::Dispatched => Outcome::Dispatched,
        MutationOutcome::Withdrawn => Outcome::Withdrawn,
        MutationOutcome::Cancelled => Outcome::Cancelled,
        MutationOutcome::AlreadyFinal => Outcome::AlreadyFinal,
        MutationOutcome::NoEffect
        | MutationOutcome::RefusedBeforeAttempt
        | MutationOutcome::ModelChangedBeforeAttempt
        | MutationOutcome::AskChanged
        | MutationOutcome::AgentChangedBeforeAttempt => Outcome::NoEffect,
        MutationOutcome::RefusedAfterSave => Outcome::RefusedAfterSave,
        MutationOutcome::UnavailableAfterSave => Outcome::UnavailableAfterSave,
    }
}

pub(super) fn stopped(request_id: String, progress: Progress) -> ConversationCommandReceipt {
    ConversationCommandReceipt {
        request_id,
        stage: stage(progress.stage),
        outcome: progress.outcome.map(outcome),
    }
}

pub(super) fn found(request_id: String, progress: Option<Progress>) -> ConversationReceiptResult {
    ConversationReceiptResult {
        found: progress.is_some(),
        request_id,
        stage: progress.map(|progress| stage(progress.stage)),
        outcome: progress.and_then(|progress| progress.outcome.map(outcome)),
    }
}

pub(super) fn found_chat(
    request_id: String,
    created: Option<CreationStage>,
) -> ConversationReceiptResult {
    ConversationReceiptResult {
        found: created.is_some(),
        request_id,
        stage: created.map(|stage| match stage {
            CreationStage::Accepted => Stage::Accepted,
            CreationStage::Attempted => Stage::Attempted,
            CreationStage::Ready => Stage::Ready,
        }),
        outcome: None,
    }
}

struct Standing {
    state: ConversationMessageState,
    turn: Option<String>,
    retired: Option<ConversationMessageRetiredReason>,
}

fn standing(state: NoteState) -> Standing {
    let (state, turn, retired) = match state {
        NoteState::Recorded => (ConversationMessageState::Recorded, None, None),
        NoteState::Pending => (ConversationMessageState::Pending, None, None),
        NoteState::Assigned(turn) => (
            ConversationMessageState::Assigned,
            Some(turn.as_str().to_owned()),
            None,
        ),
        NoteState::Retired(retirement) => (
            ConversationMessageState::Retired,
            None,
            Some(match retirement.reason {
                NoteRetirementReason::Expired => ConversationMessageRetiredReason::Expired,
                NoteRetirementReason::PermissionLost => {
                    ConversationMessageRetiredReason::PermissionLost
                }
                NoteRetirementReason::Withdrawn => ConversationMessageRetiredReason::Withdrawn,
            }),
        ),
    };
    Standing {
        state,
        turn,
        retired,
    }
}

pub(super) fn left(request_id: String, note: LeftNote) -> ConversationMessageReceipt {
    let standing = standing(note.state);
    ConversationMessageReceipt {
        request_id,
        message_id: note.id,
        accepted_at_ms: note.accepted_at_ms,
        delivery_state: standing.state,
        execution_id: standing.turn,
        retired_reason: standing.retired,
    }
}

pub(super) fn found_note(
    request_id: String,
    note: Option<LeftNote>,
) -> ConversationMessageStatusResult {
    let Some(note) = note else {
        return ConversationMessageStatusResult {
            found: false,
            request_id,
            message_id: None,
            accepted_at_ms: None,
            delivery_state: None,
            execution_id: None,
            retired_reason: None,
        };
    };
    let standing = standing(note.state);
    ConversationMessageStatusResult {
        found: true,
        request_id,
        message_id: Some(note.id),
        accepted_at_ms: Some(note.accepted_at_ms),
        delivery_state: Some(standing.state),
        execution_id: standing.turn,
        retired_reason: standing.retired,
    }
}
