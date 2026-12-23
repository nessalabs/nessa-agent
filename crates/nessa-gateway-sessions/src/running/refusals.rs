use nessa_agent_ports::agent_execution::permissions::PermissionSelectionState;
use nessa_gateway_frame::Refused;
use nessa_product_values::{Applied, ErrorCode, ReadBack, SharedRefusal};
use nessa_protocol::product::generated::{
    ConversationPermissionAnswerErrorDetails, ConversationPermissionSelectionState,
    ConversationSelectionErrorDetails, ConversationSelectionOutcome,
};
use serde_json::{json, Value};

use super::{Beside, NotRun};

fn said(beside: Beside) -> Value {
    match beside {
        Beside::AgentExit(exit) => json!(exit),
        Beside::SelectionNotApplied => json!(ConversationSelectionErrorDetails {
            selection_outcome: ConversationSelectionOutcome::NotApplied,
        }),
        Beside::Permission(state) => json!(ConversationPermissionAnswerErrorDetails {
            selection_state: match state {
                PermissionSelectionState::Pending => ConversationPermissionSelectionState::Pending,
                PermissionSelectionState::Consumed => {
                    ConversationPermissionSelectionState::Consumed
                }
                PermissionSelectionState::Unknown => ConversationPermissionSelectionState::Unknown,
            },
        }),
    }
}

fn shared(code: &str) -> Option<SharedRefusal> {
    [SharedRefusal::InvalidRequest, SharedRefusal::Unavailable]
        .into_iter()
        .find(|shared| shared.code() == code)
}

fn reason<E: ReadBack>(not_run: &NotRun) -> Result<E, SharedRefusal> {
    let code = not_run.code.as_str();
    let details = not_run.beside.clone().map(said);
    let shared = shared(code).unwrap_or(SharedRefusal::Unavailable);
    E::from_wire(code, details.clone())
        .or_else(|| E::from_wire(shared.code(), details))
        .ok_or(shared)
}

pub(super) fn refused<E: ReadBack>(not_run: NotRun) -> Refused<E> {
    match (not_run.applied, reason(&not_run)) {
        (Applied::No, Ok(own)) => Refused::Because(own),
        (Applied::No, Err(shared)) => Refused::Shared(shared),
        (Applied::Unknown, Ok(own)) => Refused::Unknown(own),
        (Applied::Unknown, Err(shared)) => Refused::UnknownShared(shared),
    }
}
