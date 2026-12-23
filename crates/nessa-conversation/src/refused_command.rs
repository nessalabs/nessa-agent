use crate::application::{comes_before_the_work, error_code, ConversationError};
use nessa_agent_ports::agent_execution::permissions::PermissionSelectionState;
use nessa_product_values::Applied;
use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::product_contract::generated::ConversationErrorCode;

pub fn applied(command: ProductMethod, error: &ConversationError) -> Applied {
    if refused_before_acting(command, error) {
        Applied::No
    } else {
        Applied::Unknown
    }
}

fn refused_before_acting(command: ProductMethod, error: &ConversationError) -> bool {
    use ConversationErrorCode as Code;
    let code = error_code(error);
    match (command, error) {
        (_, ConversationError::AfterItBegan(_)) => return false,
        (
            ProductMethod::ConversationSetModel | ProductMethod::ConversationSwitchAgent,
            ConversationError::SelectionNotApplied { .. },
        ) => return true,
        (
            ProductMethod::ConversationAnswer,
            ConversationError::PermissionAnswer { selection, .. },
        ) => return *selection == PermissionSelectionState::Pending,
        (
            ProductMethod::ConversationSend
            | ProductMethod::ConversationSteer
            | ProductMethod::DecisionShowAnyway,
            ConversationError::AskChanged,
        ) => return true,
        (ProductMethod::ConversationResetSandbox, ConversationError::RevisionChanged) => {
            return true
        }
        (
            ProductMethod::ConversationClose,
            ConversationError::Agent(_) | ConversationError::CloseIncomplete { .. },
        ) => return false,
        _ => {}
    }
    match command {
        ProductMethod::ConversationDelete => {
            matches!(code, Code::ConversationNotFound | Code::IdempotencyConflict)
        }
        ProductMethod::ConversationCreate
        | ProductMethod::ConversationFork
        | ProductMethod::ConversationStop
        | ProductMethod::ConversationSend
        | ProductMethod::ConversationSteer
        | ProductMethod::ConversationMessage
        | ProductMethod::ConversationSetModel
        | ProductMethod::ConversationSwitchAgent
        | ProductMethod::ConversationSetApprovalMode
        | ProductMethod::ConversationStartFresh
        | ProductMethod::ConversationResetSandbox
        | ProductMethod::ConversationReorder
        | ProductMethod::ConversationRemove
        | ProductMethod::ConversationAnswer
        | ProductMethod::ConversationAnswerQuestion
        | ProductMethod::ConversationCancel
        | ProductMethod::ConversationClose
        | ProductMethod::ConversationRename
        | ProductMethod::ConversationArchive
        | ProductMethod::ConversationUnarchive
        | ProductMethod::ConversationShare
        | ProductMethod::ConversationUnshare
        | ProductMethod::ConversationPauseAutoPick
        | ProductMethod::DecisionExplain
        | ProductMethod::DecisionSetHelper
        | ProductMethod::DecisionShowAnyway
        | ProductMethod::DecisionForgetNote
        | ProductMethod::RuleChange
        | ProductMethod::McpCallTool
        | ProductMethod::McpReadResource
        | ProductMethod::McpSendMessage
        | ProductMethod::McpUpdateModelContext
        | ProductMethod::McpReleaseApp => comes_before_the_work(code),
        _ => false,
    }
}

#[cfg(test)]
#[path = "../tests/conversation/refused_command.rs"]
mod tests;
