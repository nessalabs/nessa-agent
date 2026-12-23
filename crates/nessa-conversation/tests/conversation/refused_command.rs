use super::applied;
use crate::application::ConversationError;
use nessa_agent_ports::agent_execution::{
    agents::AgentError, permissions::PermissionSelectionState, sessions::StorageError,
};
use nessa_product_values::Applied;
use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::product_contract::generated::ConversationErrorCode;

const CHAT_CHANGES: [ProductMethod; 28] = [
    ProductMethod::ConversationCreate,
    ProductMethod::ConversationFork,
    ProductMethod::ConversationSend,
    ProductMethod::ConversationSteer,
    ProductMethod::ConversationMessage,
    ProductMethod::ConversationSetModel,
    ProductMethod::ConversationSwitchAgent,
    ProductMethod::ConversationSetApprovalMode,
    ProductMethod::ConversationStartFresh,
    ProductMethod::ConversationResetSandbox,
    ProductMethod::ConversationReorder,
    ProductMethod::ConversationRemove,
    ProductMethod::ConversationAnswer,
    ProductMethod::ConversationAnswerQuestion,
    ProductMethod::ConversationCancel,
    ProductMethod::ConversationStop,
    ProductMethod::ConversationClose,
    ProductMethod::ConversationRename,
    ProductMethod::ConversationArchive,
    ProductMethod::ConversationUnarchive,
    ProductMethod::ConversationShare,
    ProductMethod::ConversationDelete,
    ProductMethod::ConversationPauseAutoPick,
    ProductMethod::DecisionExplain,
    ProductMethod::DecisionSetHelper,
    ProductMethod::DecisionShowAnyway,
    ProductMethod::DecisionForgetNote,
    ProductMethod::RuleChange,
];

fn certain(error: &ConversationError) -> Vec<ProductMethod> {
    CHAT_CHANGES
        .into_iter()
        .filter(|command| applied(*command, error) == Applied::No)
        .collect()
}

fn all_but(left_out: &[ProductMethod]) -> Vec<ProductMethod> {
    CHAT_CHANGES
        .into_iter()
        .filter(|command| !left_out.contains(command))
        .collect()
}

#[test]
fn spec_sessarea_016_refused_before_the_work() {
    let not_those = all_but(&[ProductMethod::ConversationDelete]);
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
        all_but(&[ProductMethod::ConversationDelete])
    );
    assert_eq!(certain(&ConversationError::NotFound), CHAT_CHANGES);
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
        [
            ProductMethod::ConversationSend,
            ProductMethod::ConversationSteer,
            ProductMethod::DecisionShowAnyway,
        ]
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
        (ProductMethod::ConversationSend, Applied::No),
        (ProductMethod::ConversationClose, Applied::Unknown),
    ] {
        assert_eq!(applied(command, &gone), expected, "{command:?}");
    }
    let close = ConversationError::CloseIncomplete {
        agent: Box::new(ConversationError::AgentUnavailable),
        release: Box::new(ConversationError::Unavailable),
    };
    assert_eq!(
        applied(ProductMethod::ConversationClose, &close),
        Applied::Unknown
    );
}

#[test]
fn spec_sessarea_016_said_by_the_work_itself() {
    let kept = ConversationError::SelectionNotApplied {
        code: ConversationErrorCode::TemporarilyUnavailable,
    };
    for command in [
        ProductMethod::ConversationSetModel,
        ProductMethod::ConversationSwitchAgent,
    ] {
        assert_eq!(applied(command, &kept), Applied::No);
    }
    for (selection, expected) in [
        (PermissionSelectionState::Pending, Applied::No),
        (PermissionSelectionState::Consumed, Applied::Unknown),
        (PermissionSelectionState::Unknown, Applied::Unknown),
    ] {
        let answered = ConversationError::PermissionAnswer {
            error: AgentError::AgentUnavailable,
            selection,
        };
        assert_eq!(
            applied(ProductMethod::ConversationAnswer, &answered),
            expected
        );
    }
    assert_eq!(
        applied(
            ProductMethod::ConversationSend,
            &ConversationError::AskChanged
        ),
        Applied::No
    );
}

#[test]
fn spec_sessarea_016_an_old_lease_resets_no_sandbox() {
    assert_eq!(
        certain(&ConversationError::RevisionChanged),
        [ProductMethod::ConversationResetSandbox]
    );
}

#[test]
fn spec_sessarea_016_a_method_that_is_not_listed_cannot_tell() {
    assert_eq!(
        applied(ProductMethod::GroupCreate, &ConversationError::NotFound),
        Applied::Unknown
    );
}
