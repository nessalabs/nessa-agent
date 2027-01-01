mod answering;
mod changes;
mod companions;
mod decisions;
mod permission_rules;
mod project_rules;
mod project_tools;
mod projects;
mod reading;
mod reply_styles;
mod running;
mod sending;
mod step_agents;
mod upkeep;
mod voice;

use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{agent_exit, error_code, refusal_causes, ConversationError};
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::Applied;

pub use answering::ServiceAnswers;
pub use changes::ServiceChanges;
pub use companions::ServiceCompanions;
pub use permission_rules::CatalogRules;
pub use project_rules::ServiceProjectRules;
pub use project_tools::ServiceToolChoices;
pub use projects::{ServiceProjects, SourcesOfIssues};
pub use reading::ServiceHistory;
pub use reply_styles::ServiceReplyStyles;
pub use running::ServiceRunning;
pub use sending::ServiceSending;
pub use step_agents::ServiceStepAgents;
pub use upkeep::ServiceUpkeep;
pub use voice::ServiceDecisions;

use crate::failed::Failed;
use crate::refusals::{Beside, NotRun};

pub(crate) fn told(method: &'static str, error: &ConversationError) -> SessionErrorCode {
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
        ConversationError::PermissionAnswer(error) => Some(Beside::Permission(error.selection())),
        error => agent_exit(error).map(Beside::AgentExit),
    }
}

fn command(method: &str) -> Option<ChatCommand> {
    Some(match method {
        names::SESSIONS_SET_MODEL | names::SESSIONS_SET_AGENT => ChatCommand::ChooseAgentOrModel,
        names::SESSIONS_RESET_SANDBOX => ChatCommand::ResetSandbox,
        names::SESSIONS_CLOSE => ChatCommand::Close,
        names::REVIEWS_ANSWER => ChatCommand::Answer,
        names::SESSIONS_SEND | names::SESSIONS_STEER => ChatCommand::Submit,
        names::SESSIONS_SET_APPROVAL_MODE
        | names::SESSIONS_START_FRESH
        | names::SESSIONS_REORDER_TURNS
        | names::TURNS_REMOVE
        | names::REVIEWS_CANCEL
        | names::QUESTIONS_ANSWER
        | names::SESSIONS_CREATE
        | names::SESSIONS_FORK
        | names::SESSIONS_SET_PROFILE
        | names::TURNS_STOP
        | names::SESSIONS_ADD_NOTE => ChatCommand::Other,
        _ => return None,
    })
}

fn not_run(method: &'static str) -> impl FnOnce(ConversationError) -> NotRun {
    move |error| NotRun {
        code: told(method, &error),
        applied: command(method).map_or(Applied::Unknown, |command| applied(command, &error)),
        beside: beside(&error),
    }
}

fn not_answered(method: &'static str) -> impl FnOnce(ConversationError) -> NotRun {
    move |error| NotRun {
        code: told(method, &error),
        applied: Applied::No,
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
            names::SESSIONS_SET_MODEL,
            names::SESSIONS_SET_AGENT,
            names::SESSIONS_SET_APPROVAL_MODE,
            names::SESSIONS_START_FRESH,
            names::SESSIONS_RESET_SANDBOX,
            names::SESSIONS_REORDER_TURNS,
            names::TURNS_REMOVE,
            names::SESSIONS_CLOSE,
        ]
        .into_iter()
        .filter(|method| not_run(method)(error()).applied == Applied::No)
        .collect()
    }

    #[test]
    fn spec_sessarea_016_each_way_to_run_a_chat_knows_what_it_refused() {
        assert_eq!(
            certain(|| ConversationError::SelectionNotApplied {
                code: SessionErrorCode::Busy,
            }),
            [names::SESSIONS_SET_MODEL, names::SESSIONS_SET_AGENT]
        );
        assert_eq!(
            certain(|| ConversationError::RevisionChanged),
            [names::SESSIONS_RESET_SANDBOX]
        );
        let gone = certain(|| ConversationError::not_started(&AgentError::AgentUnavailable));
        assert_eq!(gone.len(), 7);
        assert!(!gone.contains(&names::SESSIONS_CLOSE));
    }

    #[test]
    fn spec_sessarea_088_an_answer_is_certain_only_while_the_choice_waits() {
        for (selection, expected) in [
            (PermissionSelectionState::Pending, Applied::No),
            (PermissionSelectionState::Consumed, Applied::Unknown),
            (PermissionSelectionState::Unknown, Applied::Unknown),
        ] {
            let error = nessa_conversation::application::ReviewError::Unrecorded { selection };
            let refused =
                not_run(names::REVIEWS_ANSWER)(ConversationError::PermissionAnswer(error));
            assert_eq!(refused.applied, expected);
            assert_eq!(refused.beside, Some(Beside::Permission(selection)));
        }
    }

    #[test]
    fn spec_sessarea_088_a_turn_refused_after_it_was_kept_is_not_called_untaken() {
        let early = || ConversationError::AskChanged;
        for method in [names::SESSIONS_SEND, names::SESSIONS_STEER] {
            assert_eq!(not_run(method)(early()).applied, Applied::No);
            let late = ConversationError::AfterItBegan(Box::new(early()));
            assert_eq!(not_run(method)(late).applied, Applied::Unknown);
        }
        let stop = not_run(names::TURNS_STOP)(early());
        assert_eq!(stop.applied, Applied::Unknown);
    }

    #[test]
    fn spec_sessarea_016_only_a_listed_command_can_tell() {
        let refused = not_run("conversation.madeUp")(ConversationError::Metadata);
        assert_eq!(refused.applied, Applied::Unknown);
    }
}
