use super::{applied, ChatCommand};
use crate::application::ConversationError;
use nessa_agent_ports::agent_execution::{
    agents::AgentError, permissions::PermissionSelectionState, sessions::StorageError,
};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::Applied;

const CHAT_COMMANDS: [ChatCommand; 8] = [
    ChatCommand::Answer,
    ChatCommand::ChooseAgentOrModel,
    ChatCommand::Close,
    ChatCommand::Delete,
    ChatCommand::ResetSandbox,
    ChatCommand::ShowAnyway,
    ChatCommand::Submit,
    ChatCommand::Other,
];

fn certain(error: &ConversationError) -> Vec<ChatCommand> {
    CHAT_COMMANDS
        .into_iter()
        .filter(|command| applied(*command, error) == Applied::No)
        .collect()
}

fn all_but(left_out: &[ChatCommand]) -> Vec<ChatCommand> {
    CHAT_COMMANDS
        .into_iter()
        .filter(|command| !left_out.contains(command))
        .collect()
}

#[test]
fn spec_sessarea_016_refused_before_the_work() {
    let not_those = all_but(&[ChatCommand::Delete]);
    for error in [
        ConversationError::AgentNotConfigured,
        ConversationError::AgentUnavailable,
        ConversationError::Deleted,
        ConversationError::LeaseUnreadable,
    ] {
        assert_eq!(certain(&error), not_those, "{error:?}");
    }
    assert_eq!(
        certain(&ConversationError::InvalidInput),
        all_but(&[ChatCommand::Delete])
    );
    assert_eq!(certain(&ConversationError::NotFound), CHAT_COMMANDS);
    for error in [
        ConversationError::AskNotSettled,
        ConversationError::ExplainWindowExpired,
        ConversationError::AskNotReturned,
        ConversationError::RuleNotFound,
        ConversationError::RuleStale,
        ConversationError::RuleLimitReached,
        ConversationError::RuleQuestionNotAllowed,
        ConversationError::ChannelNotFound,
        ConversationError::ModelUnavailable,
    ] {
        assert_eq!(certain(&error), not_those, "{error:?}");
    }
    assert_eq!(
        certain(&ConversationError::AskChanged),
        [ChatCommand::ShowAnyway, ChatCommand::Submit]
    );
}

#[test]
fn spec_sessarea_016_cannot_tell() {
    for error in [
        ConversationError::Unavailable,
        ConversationError::Audit,
        ConversationError::Metadata,
        ConversationError::Storage(StorageError::Store("lost".into())),
        ConversationError::RevokedAfterSave,
        ConversationError::Agent(AgentError::SubmissionUnresolved),
        ConversationError::Agent(AgentError::Closed),
        ConversationError::ApprovalModeUncertain,
        ConversationError::ModelChangeUncertain,
    ] {
        assert_eq!(certain(&error), [], "{error:?}");
    }
}

#[test]
fn spec_sessarea_016_same_words_after_the_work() {
    for error in [
        ConversationError::NotFound,
        ConversationError::ProfileNotUsable,
        ConversationError::AskChanged,
    ] {
        let late = ConversationError::AfterItBegan(Box::new(error));
        assert_eq!(certain(&late), [], "{late:?}");
    }
    let gone = ConversationError::Agent(AgentError::AgentUnavailable);
    for (command, expected) in [
        (ChatCommand::Submit, Applied::No),
        (ChatCommand::Close, Applied::Unknown),
    ] {
        assert_eq!(applied(command, &gone), expected, "{command:?}");
    }
    let close = ConversationError::CloseIncomplete {
        agent: Box::new(ConversationError::AgentUnavailable),
        release: Box::new(ConversationError::Unavailable),
    };
    assert_eq!(applied(ChatCommand::Close, &close), Applied::Unknown);
}

#[test]
fn spec_sessarea_016_said_by_the_work_itself() {
    let kept = ConversationError::SelectionNotApplied {
        code: ConversationErrorCode::TemporarilyUnavailable,
    };
    assert_eq!(applied(ChatCommand::ChooseAgentOrModel, &kept), Applied::No);
    for (selection, expected) in [
        (PermissionSelectionState::Pending, Applied::No),
        (PermissionSelectionState::Consumed, Applied::Unknown),
        (PermissionSelectionState::Unknown, Applied::Unknown),
    ] {
        let answered = ConversationError::PermissionAnswer {
            error: AgentError::AgentUnavailable,
            selection,
        };
        assert_eq!(applied(ChatCommand::Answer, &answered), expected);
    }
    assert_eq!(
        applied(ChatCommand::Submit, &ConversationError::AskChanged),
        Applied::No
    );
}
