use crate::conversation::application::ConversationError;
use crate::product::method_list::ProductMethod;
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_gateway_frame::{happened, Does, Failed, Happened, Said};
use nessa_product_values::Applied;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame};

pub(super) fn nothing_done(request_id: &str, code: &str) -> OutgoingMessage {
    let applied = on_the_wire(happened(Does::Changes, Failed::BeforeTheHandler));
    OutgoingMessage::Response(ResponseFrame::failure(request_id, code, code).applied(applied))
}

pub(super) fn chat_refused(
    method: &str,
    error: &ConversationError,
    response: OutgoingMessage,
) -> OutgoingMessage {
    match (ProductMethod::parse(method), response) {
        (Some(method), OutgoingMessage::Response(frame)) => {
            let happened =
                chat_command(method).map_or(Applied::Unknown, |command| applied(command, error));
            OutgoingMessage::Response(frame.applied(happened))
        }
        (_, response) => response,
    }
}

fn chat_command(method: ProductMethod) -> Option<ChatCommand> {
    Some(match method {
        ProductMethod::ConversationAnswer => ChatCommand::Answer,
        ProductMethod::ConversationSetModel | ProductMethod::ConversationSwitchAgent => {
            ChatCommand::ChooseAgentOrModel
        }
        ProductMethod::ConversationClose => ChatCommand::Close,
        ProductMethod::ConversationSend | ProductMethod::ConversationSteer => ChatCommand::Submit,
        ProductMethod::ConversationCreate
        | ProductMethod::ConversationFork
        | ProductMethod::ConversationStop
        | ProductMethod::ConversationMessage
        | ProductMethod::ConversationSetApprovalMode
        | ProductMethod::ConversationStartFresh
        | ProductMethod::ConversationReorder
        | ProductMethod::ConversationRemove
        | ProductMethod::ConversationAnswerQuestion
        | ProductMethod::ConversationCancel
        | ProductMethod::ConversationShare
        | ProductMethod::ConversationUnshare
        | ProductMethod::McpCallTool
        | ProductMethod::McpReadResource
        | ProductMethod::McpSendMessage
        | ProductMethod::McpUpdateModelContext
        | ProductMethod::McpReleaseApp => ChatCommand::Other,
        _ => return None,
    })
}

pub(super) fn from_handler(method: &str, response: OutgoingMessage) -> OutgoingMessage {
    let OutgoingMessage::Response(frame) = response else {
        return response;
    };
    let Some(said) = frame.error.as_ref().map(|error| match error.applied {
        Applied::No => Said::NothingHappened,
        Applied::Unknown => Said::CannotTell,
    }) else {
        return OutgoingMessage::Response(frame);
    };
    let does = match ProductMethod::parse(method) {
        Some(method) if !method.changes() => Does::Reads,
        _ => Does::Changes,
    };
    let applied = on_the_wire(happened(does, Failed::Refused(said)));
    OutgoingMessage::Response(frame.applied(applied))
}

pub(super) const fn on_the_wire(happened: Happened) -> Applied {
    match happened {
        Happened::No => Applied::No,
        Happened::Unknown => Applied::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::following::LiveReads;
    use crate::product::socket::failure;
    use nessa_agent_ports::agent_execution::{
        agents::AgentError, permissions::PermissionSelectionState,
    };
    use nessa_product_values::shapes::ConversationErrorCode;
    use nessa_product_values::ProductLane;

    fn told(method: &str, error: &ConversationError) -> Applied {
        applied(chat_refused(method, error, failure("1", "refused")))
    }

    #[test]
    fn spec_sessarea_016_only_a_listed_command_can_tell() {
        for method in [
            "conversation.create",
            "conversation.fork",
            "conversation.message",
            "conversation.setApprovalMode",
            "conversation.startFresh",
            "conversation.reorder",
            "conversation.remove",
            "conversation.answerQuestion",
            "conversation.cancel",
            "conversation.stop",
            "conversation.share",
            "conversation.unshare",
            "mcp.callTool",
            "mcp.readResource",
            "mcp.sendMessage",
            "mcp.updateModelContext",
            "mcp.releaseApp",
        ] {
            let answer = told(method, &ConversationError::NotFound);
            assert_eq!(answer, Applied::No, "{method}");
        }
        assert_eq!(
            told("conversation.resetSandbox", &ConversationError::NotFound),
            Applied::Unknown
        );
    }

    #[test]
    fn spec_sessarea_016_each_method_is_its_own_command() {
        let gone = ConversationError::Agent(AgentError::AgentUnavailable);
        assert_eq!(told("conversation.close", &gone), Applied::Unknown);
        assert_eq!(told("conversation.stop", &gone), Applied::No);
        for method in ["conversation.send", "conversation.steer"] {
            assert_eq!(told(method, &ConversationError::AskChanged), Applied::No);
        }
        let kept = ConversationError::SelectionNotApplied {
            code: ConversationErrorCode::TemporarilyUnavailable,
        };
        for method in ["conversation.setModel", "conversation.switchAgent"] {
            assert_eq!(told(method, &kept), Applied::No);
        }
        assert_eq!(told("conversation.stop", &kept), Applied::Unknown);
        let answered = ConversationError::PermissionAnswer {
            error: AgentError::Closed,
            selection: PermissionSelectionState::Pending,
        };
        assert_eq!(told("conversation.answer", &answered), Applied::No);
        assert_eq!(told("conversation.stop", &answered), Applied::Unknown);
    }

    #[test]
    fn spec_contract_020_reads_answered_outside_the_router_change_nothing() {
        let mut found = 0;
        for method in ProductMethod::ALL {
            if method.lane() == ProductLane::RecordReads
                || LiveReads::subscribes(method.as_str())
                || LiveReads::follows(method.as_str())
            {
                found += 1;
                assert!(!method.changes(), "{}", method.as_str());
            }
        }
        assert!(found > 12, "{found}");
    }

    fn applied(message: OutgoingMessage) -> Applied {
        let OutgoingMessage::Response(frame) = message else {
            panic!("response expected")
        };
        frame.error.unwrap().applied
    }

    #[test]
    fn spec_contract_020_a_handler_that_cannot_tell_leaves_a_change_unknown() {
        let refused = || failure("1", "group_store_unavailable");
        let stopped = || nothing_done("1", "forbidden");
        assert_eq!(
            applied(from_handler("group.rename", refused())),
            Applied::Unknown
        );
        assert_eq!(
            applied(from_handler("group.rename", stopped())),
            Applied::No
        );
        assert_eq!(applied(from_handler("group.list", refused())), Applied::No);
        assert_eq!(
            applied(from_handler("nobody.knows", refused())),
            Applied::Unknown
        );
    }
}
