use crate::application::{comes_before_the_work, error_code, ConversationError};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::Applied;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatCommand {
    Answer,
    ChooseAgentOrModel,
    Close,
    Delete,
    ResetSandbox,
    ShowAnyway,
    Submit,
    Other,
}

pub fn applied(command: ChatCommand, error: &ConversationError) -> Applied {
    if refused_before_acting(command, error) {
        Applied::No
    } else {
        Applied::Unknown
    }
}

fn refused_before_acting(command: ChatCommand, error: &ConversationError) -> bool {
    use SessionErrorCode as Code;
    let code = error_code(error);
    match (command, error) {
        (_, ConversationError::AfterItBegan(_)) => return false,
        (ChatCommand::ChooseAgentOrModel, ConversationError::SelectionNotApplied { .. }) => {
            return true
        }
        (ChatCommand::Answer, ConversationError::PermissionAnswer(error)) => {
            return error.applied() == nessa_agent_engine::handles::Applied::No
        }
        (ChatCommand::Submit | ChatCommand::ShowAnyway, ConversationError::AskChanged) => {
            return true
        }
        (ChatCommand::Submit, ConversationError::ViewChanged) => return true,
        (ChatCommand::ResetSandbox, ConversationError::RevisionChanged) => return true,
        (
            ChatCommand::Close,
            ConversationError::AgentKept(_)
            | ConversationError::Start(_)
            | ConversationError::CloseIncomplete { .. },
        ) => return false,
        _ => {}
    }
    if command == ChatCommand::Delete {
        return matches!(code, Code::SessionNotFound | Code::RequestReused)
            && comes_before_the_work(error);
    }
    comes_before_the_work(error)
}

#[cfg(test)]
#[path = "../tests/conversation/refused_command.rs"]
mod tests;
