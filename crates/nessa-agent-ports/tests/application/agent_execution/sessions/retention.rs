use super::*;
use crate::agent_execution::{
    permissions::{CancellationOrigin, PermissionCancellation},
    tools::ToolReviewInput,
};
use nessa_agent_domain::agent_execution::{
    permissions::{
        PermissionCancellationReason, PermissionDecision, PermissionEffect, PermissionOfferPolicy,
        PermissionOption, PermissionOptionId, PermissionOptions, PermissionRequest,
        PermissionScope,
    },
    sessions::ExecutionSession,
    tools::{ToolCallId, ToolCallUpdate, ToolKind, ToolObservation, ToolStatus},
};
fn execution() -> ExecutionId {
    ExecutionId::new("execution").unwrap()
}
fn context() -> ExecutionSessionId {
    ExecutionSessionId::new("context").unwrap()
}
fn request(id: &str, bytes: usize) -> ExecutionEvent {
    let options = PermissionOptions::new(
        vec![PermissionOption::new(
            PermissionOptionId::new("allow").unwrap(),
            "Allow",
            PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request()),
        )
        .unwrap()],
        &PermissionOfferPolicy::once_only(),
    )
    .unwrap();
    ExecutionEvent::new(
        execution(),
        ExecutionUpdate::PermissionRequested {
            id: PermissionId::new(id).unwrap(),
            tool_id: ToolCallId::new(id).unwrap(),
            observation: ToolObservation::default(),
            input: ToolReviewInput {
                name: "tool".into(),
                arguments_json: "x".repeat(bytes),
            },
            options,
            deadline: None,
        },
    )
}
fn cancellation(event: &ExecutionEvent) -> ExecutionEvent {
    let ExecutionUpdate::PermissionRequested {
        id,
        tool_id,
        input,
        options,
        ..
    } = event.update()
    else {
        panic!("request fixture")
    };
    let mut session = ExecutionSession::new(context());
    session.begin_execution(execution()).unwrap();
    session
        .observe_tool(
            &execution(),
            ToolCallUpdate::new(tool_id.clone(), None, None, None, None, None),
        )
        .unwrap();
    session
        .request_permission(PermissionRequest::new(
            id.clone(),
            execution(),
            tool_id.clone(),
            options.clone(),
        ))
        .unwrap();
    let cancelled = session
        .cancel_permission(
            &execution(),
            id,
            PermissionCancellationReason::provider_withdrawal(),
        )
        .unwrap()
        .unwrap();
    ExecutionEvent::new(
        execution(),
        ExecutionUpdate::PermissionCancelled(
            PermissionCancellation::from_record(
                context(),
                cancelled,
                input.clone(),
                CancellationOrigin::Provider,
            )
            .unwrap(),
        ),
    )
}
#[test]
fn controller_weights_preserve_retroactive_cancellation_and_answered_witness() {
    let earlier = request("earlier", 17 * 1024 * 1024);
    let later = request("later", 17 * 1024 * 1024);
    let close_earlier = cancellation(&earlier);
    let close_later = cancellation(&later);
    let mut witness = Witness::new(context(), execution()).unwrap();
    witness.observe(&earlier).unwrap();
    witness.observe(&later).unwrap();
    let undo = witness.observe(&close_later).unwrap();
    assert!(witness.observe(&close_earlier).is_err());
    witness.restore(undo);
    witness.observe(&close_later).unwrap();
    let mut nonoverlapping = Witness::new(context(), execution()).unwrap();
    nonoverlapping.observe(&earlier).unwrap();
    nonoverlapping.observe(&close_earlier).unwrap();
    nonoverlapping.observe(&later).unwrap();
    nonoverlapping.observe(&close_later).unwrap();
    let mut earlier_first = Witness::new(context(), execution()).unwrap();
    earlier_first.observe(&earlier).unwrap();
    earlier_first.observe(&later).unwrap();
    assert!(earlier_first.observe(&close_earlier).is_err());
    let a = request("a", 15 * 1024 * 1024);
    let b = request("b", 15 * 1024 * 1024);
    let mut fitting = Witness::new(context(), execution()).unwrap();
    fitting.observe(&a).unwrap();
    fitting.observe(&b).unwrap();
    fitting.observe(&cancellation(&b)).unwrap();
    fitting.observe(&cancellation(&a)).unwrap();
}

#[test]
fn subagent_tool_retention_and_rollback_match_live_controller() {
    let parent = ToolCallId::new("agent-1").unwrap();
    let make = |id: &str, size: usize| {
        ExecutionEvent::new(
            execution(),
            ExecutionUpdate::SubagentTool {
                parent_id: parent.clone(),
                update: ToolCallUpdate::new(
                    ToolCallId::new(id).unwrap(),
                    Some("x".repeat(size)),
                    Some(ToolKind::Read),
                    Some(ToolStatus::Running),
                    None,
                    None,
                ),
            },
        )
    };
    let mut witness = Witness::new(context(), execution()).unwrap();
    let first = make("sub-1", 20 * 1024 * 1024);
    let second = make("sub-2", 20 * 1024 * 1024);
    let undo = witness.observe(&first).unwrap();
    assert!(witness.observe(&second).is_err());
    witness.restore(undo);
    witness.observe(&second).unwrap();
}

#[test]
fn witness_rejects_top_level_tool_after_subagent_tool() {
    let mut witness = Witness::new(context(), execution()).unwrap();
    let sub = ExecutionEvent::new(
        execution(),
        ExecutionUpdate::SubagentTool {
            parent_id: ToolCallId::new("agent-1").unwrap(),
            update: ToolCallUpdate::new(
                ToolCallId::new("sub-1").unwrap(),
                Some("Read".into()),
                Some(ToolKind::Read),
                Some(ToolStatus::Running),
                None,
                None,
            ),
        },
    );
    let top = ExecutionEvent::new(
        execution(),
        ExecutionUpdate::Tool(ToolCallUpdate::new(
            ToolCallId::new("sub-1").unwrap(),
            Some("Hijack".into()),
            Some(ToolKind::Execute),
            Some(ToolStatus::Completed),
            None,
            None,
        )),
    );
    witness.observe(&sub).unwrap();
    assert!(witness.observe(&top).is_err());
}
