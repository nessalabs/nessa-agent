use super::applied;
use crate::application::ConversationError;
use nessa_product_values::Applied;
use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_sdk::application::agent_execution::{
    agents::AgentError, permissions::PermissionSelectionState, sessions::StorageError,
};

const CHAT_CHANGES: [ProductMethod; 21] = [
    ProductMethod::ConversationCreate,
    ProductMethod::ConversationFork,
    ProductMethod::ConversationSend,
    ProductMethod::ConversationSteer,
    ProductMethod::ConversationMessage,
    ProductMethod::ConversationSetModel,
    ProductMethod::ConversationSwitchAgent,
    ProductMethod::ConversationSetApprovalMode,
    ProductMethod::ConversationStartFresh,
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
fn spec_sessarea_006_refused_before_the_work() {
    let not_those = all_but(&[
        ProductMethod::ConversationStop,
        ProductMethod::ConversationDelete,
    ]);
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
    assert_eq!(
        certain(&ConversationError::NotFound),
        all_but(&[ProductMethod::ConversationStop])
    );
}

#[test]
fn spec_sessarea_006_cannot_tell() {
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
fn spec_sessarea_006_same_words_after_the_work() {
    for error in [
        ConversationError::ProfileRequired,
        ConversationError::ProfileNotUsable,
    ] {
        assert_eq!(
            applied(ProductMethod::ConversationFork, &error),
            Applied::Unknown
        );
        assert_eq!(
            applied(ProductMethod::ConversationSend, &error),
            Applied::No
        );
    }
    let exited = ConversationError::Agent(AgentError::AgentUnavailable);
    for (command, expected) in [
        (ProductMethod::ConversationSend, Applied::No),
        (ProductMethod::ConversationClose, Applied::Unknown),
        (ProductMethod::ConversationSetApprovalMode, Applied::Unknown),
        (ProductMethod::ConversationStop, Applied::Unknown),
    ] {
        assert_eq!(applied(command, &exited), expected, "{command:?}");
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
fn spec_sessarea_006_said_by_the_work_itself() {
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
fn spec_sessarea_006_a_method_that_is_not_listed_cannot_tell() {
    assert_eq!(
        applied(
            ProductMethod::ConversationResetSandbox,
            &ConversationError::NotFound
        ),
        Applied::Unknown
    );
}
