mod answering;
mod changes;
mod decisions;
mod permission_rules;
mod project_rules;
mod projects;
mod reading;
mod reply_styles;
mod running;
mod sending;
mod upkeep;
mod voice;

use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{agent_exit, error_code, refusal_causes, ConversationError};
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::Applied;

pub use answering::ServiceAnswers;
pub use changes::ServiceChanges;
pub use permission_rules::CatalogRules;
pub use project_rules::ServiceProjectRules;
pub use projects::{ServiceProjects, SourcesOfIssues};
pub use reading::ServiceHistory;
pub use reply_styles::ServiceReplyStyles;
pub use running::ServiceRunning;
pub use sending::ServiceSending;
pub use upkeep::ServiceUpkeep;
pub use voice::ServiceDecisions;

use crate::failed::Failed;
use crate::refusals::{Beside, NotRun};

pub(crate) fn told(method: &'static str, error: &ConversationError) -> ConversationErrorCode {
    let code = error_code(error);
    tracing::warn!(
        method,
        code = code.as_str(),
        causes = %refusal_causes(error),
        "conversation command refusal causes",
    );
    code
}

fn not_read(method: &'static str) -> impl FnOnce(ConversationError) -> Failed {
    move |error| Failed {
        code: told(method, &error),
        applied: Applied::No,
    }
}

fn not_changed(
    method: &'static str,
    command: ChatCommand,
) -> impl FnOnce(ConversationError) -> Failed {
    move |error| Failed {
        code: told(method, &error),
        applied: applied(command, &error),
    }
}

fn beside(error: &ConversationError) -> Option<Beside> {
    match error.cause() {
        ConversationError::SelectionNotApplied { .. } => Some(Beside::SelectionNotApplied),
        ConversationError::PermissionAnswer { selection, .. } => {
            Some(Beside::Permission(*selection))
        }
        error => agent_exit(error).map(Beside::AgentExit),
    }
}

fn command(method: &str) -> Option<ChatCommand> {
    Some(match method {
        names::CONVERSATION_READ
        | names::CONVERSATION_READ_EARLIER
        | names::CONVERSATION_PEEK
        | names::CONVERSATION_LIST
        | names::CONVERSATION_OBSERVE
        | names::CONVERSATION_WHOAMI
        | names::CONVERSATION_READ_TRANSCRIPT
        | names::CONVERSATION_SEARCH_TRANSCRIPT
        | names::CONVERSATION_READ_ATTACHMENT
        | names::CONVERSATION_RECEIPT
        | names::CONVERSATION_MESSAGE_STATUS
        | names::CONVERSATION_PERMISSION_REVIEW
        | names::CONVERSATION_QUESTION_REVIEW => return None,
        names::CONVERSATION_SET_MODEL | names::CONVERSATION_SWITCH_AGENT => {
            ChatCommand::ChooseAgentOrModel
        }
        names::CONVERSATION_RESET_SANDBOX => ChatCommand::ResetSandbox,
        names::CONVERSATION_CLOSE => ChatCommand::Close,
        names::CONVERSATION_ANSWER => ChatCommand::Answer,
        names::CONVERSATION_SEND | names::CONVERSATION_STEER => ChatCommand::Submit,
        _ => ChatCommand::Other,
    })
}

fn not_run(method: &'static str) -> impl FnOnce(ConversationError) -> NotRun {
    move |error| NotRun {
        code: told(method, &error),
        applied: command(method).map_or(Applied::No, |command| applied(command, &error)),
        beside: beside(&error),
    }
}

#[cfg(test)]
mod tests {
    use nessa_agent_ports::agent_execution::agents::AgentError;
    use nessa_agent_ports::agent_execution::permissions::PermissionSelectionState;

    use super::*;

    fn certain(error: fn() -> ConversationError) -> Vec<&'static str> {
        [
            names::CONVERSATION_SET_MODEL,
            names::CONVERSATION_SWITCH_AGENT,
            names::CONVERSATION_SET_APPROVAL_MODE,
            names::CONVERSATION_START_FRESH,
            names::CONVERSATION_RESET_SANDBOX,
            names::CONVERSATION_REORDER,
            names::CONVERSATION_REMOVE,
            names::CONVERSATION_CLOSE,
        ]
        .into_iter()
        .filter(|method| not_run(method)(error()).applied == Applied::No)
        .collect()
    }

    #[test]
    fn spec_sessarea_016_each_way_to_run_a_chat_knows_what_it_refused() {
        assert_eq!(
            certain(|| ConversationError::SelectionNotApplied {
                code: ConversationErrorCode::TemporarilyUnavailable,
            }),
            [
                names::CONVERSATION_SET_MODEL,
                names::CONVERSATION_SWITCH_AGENT
            ]
        );
        assert_eq!(
            certain(|| ConversationError::RevisionChanged),
            [names::CONVERSATION_RESET_SANDBOX]
        );
        let gone = certain(|| ConversationError::Agent(AgentError::AgentUnavailable));
        assert_eq!(gone.len(), 7);
        assert!(!gone.contains(&names::CONVERSATION_CLOSE));
    }

    #[test]
    fn spec_sessarea_088_an_answer_is_certain_only_while_the_choice_waits() {
        for (selection, expected) in [
            (PermissionSelectionState::Pending, Applied::No),
            (PermissionSelectionState::Consumed, Applied::Unknown),
            (PermissionSelectionState::Unknown, Applied::Unknown),
        ] {
            let refused =
                not_run(names::CONVERSATION_ANSWER)(ConversationError::PermissionAnswer {
                    error: AgentError::StalePermission,
                    selection,
                });
            assert_eq!(refused.applied, expected);
            assert_eq!(refused.beside, Some(Beside::Permission(selection)));
        }
    }

    #[test]
    fn spec_sessarea_088_a_turn_refused_after_it_was_kept_is_not_called_untaken() {
        let early = || ConversationError::AskChanged;
        for method in [names::CONVERSATION_SEND, names::CONVERSATION_STEER] {
            assert_eq!(not_run(method)(early()).applied, Applied::No);
            let late = ConversationError::AfterItBegan(Box::new(early()));
            assert_eq!(not_run(method)(late).applied, Applied::Unknown);
        }
        let stop = not_run(names::CONVERSATION_STOP)(early());
        assert_eq!(stop.applied, Applied::Unknown);
    }

    #[test]
    fn spec_sessarea_088_a_read_never_leaves_a_doubt() {
        for method in [
            names::CONVERSATION_READ,
            names::CONVERSATION_RECEIPT,
            names::CONVERSATION_MESSAGE_STATUS,
            names::CONVERSATION_PERMISSION_REVIEW,
            names::CONVERSATION_QUESTION_REVIEW,
        ] {
            let late = ConversationError::AfterItBegan(Box::new(ConversationError::Metadata));
            assert_eq!(not_run(method)(late).applied, Applied::No, "{method}");
        }
    }
}
