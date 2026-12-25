use nessa_agent_ports::agent_execution::commands::{CreationStage, MutationOutcome, MutationStage};
use nessa_agent_ports::agent_execution::sessions::{NoteRetirementReason, NoteState};
use nessa_contract_sessions::shapes::{
    SessionCommandOutcome as Outcome, SessionCommandReceipt, SessionCommandStage as Stage,
    SessionDisposition as WireDisposition, SessionMessageReceipt, SessionMessageRetiredReason,
    SessionMessageState, SessionReceipt as WireReceipt, SessionsGetNoteResult,
    SessionsGetReceiptResult,
};
use nessa_session_view::view::{ConversationDisposition, SubmissionReceipt};

use super::{LeftNote, Progress};

pub(super) fn submitted(receipt: SubmissionReceipt) -> WireReceipt {
    WireReceipt {
        turn_id: receipt.execution_id,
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

pub(super) fn stopped(request_id: String, progress: Progress) -> SessionCommandReceipt {
    SessionCommandReceipt {
        request_id,
        stage: stage(progress.stage),
        outcome: progress.outcome.map(outcome),
    }
}

pub(super) fn found(request_id: String, progress: Option<Progress>) -> SessionsGetReceiptResult {
    SessionsGetReceiptResult {
        found: progress.is_some(),
        of_request_id: request_id,
        stage: progress.map(|progress| stage(progress.stage)),
        outcome: progress.and_then(|progress| progress.outcome.map(outcome)),
    }
}

pub(super) fn found_chat(
    request_id: String,
    created: Option<CreationStage>,
) -> SessionsGetReceiptResult {
    SessionsGetReceiptResult {
        found: created.is_some(),
        of_request_id: request_id,
        stage: created.map(|stage| match stage {
            CreationStage::Accepted => Stage::Accepted,
            CreationStage::Attempted => Stage::Attempted,
            CreationStage::Ready => Stage::Ready,
        }),
        outcome: None,
    }
}

struct Standing {
    state: SessionMessageState,
    turn: Option<String>,
    retired: Option<SessionMessageRetiredReason>,
}

fn standing(state: NoteState) -> Standing {
    let (state, turn, retired) = match state {
        NoteState::Recorded => (SessionMessageState::Recorded, None, None),
        NoteState::Pending => (SessionMessageState::Pending, None, None),
        NoteState::Assigned(turn) => (
            SessionMessageState::Assigned,
            Some(turn.as_str().to_owned()),
            None,
        ),
        NoteState::Retired(retirement) => (
            SessionMessageState::Retired,
            None,
            Some(match retirement.reason {
                NoteRetirementReason::Expired => SessionMessageRetiredReason::Expired,
                NoteRetirementReason::PermissionLost => SessionMessageRetiredReason::PermissionLost,
                NoteRetirementReason::Withdrawn => SessionMessageRetiredReason::Withdrawn,
            }),
        ),
    };
    Standing {
        state,
        turn,
        retired,
    }
}

pub(super) fn left(request_id: String, note: LeftNote) -> SessionMessageReceipt {
    let standing = standing(note.state);
    SessionMessageReceipt {
        request_id,
        message_id: note.id,
        accepted_at_ms: note.accepted_at_ms,
        delivery_state: standing.state,
        turn_id: standing.turn,
        retired_reason: standing.retired,
    }
}

pub(super) fn found_note(request_id: String, note: Option<LeftNote>) -> SessionsGetNoteResult {
    let Some(note) = note else {
        return SessionsGetNoteResult {
            found: false,
            of_request_id: request_id,
            message_id: None,
            accepted_at_ms: None,
            delivery_state: None,
            turn_id: None,
            retired_reason: None,
        };
    };
    let standing = standing(note.state);
    SessionsGetNoteResult {
        found: true,
        of_request_id: request_id,
        message_id: Some(note.id),
        accepted_at_ms: Some(note.accepted_at_ms),
        delivery_state: Some(standing.state),
        turn_id: standing.turn,
        retired_reason: standing.retired,
    }
}
