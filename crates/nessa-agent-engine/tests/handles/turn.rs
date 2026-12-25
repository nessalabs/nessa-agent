//! What each saved update looks like to a turn's reader.
use super::*;
use crate::agent_execution::{
    executions::{ExecutionController, ExecutionEvent},
    permissions::{CancellationOrigin, DeclinedReview, PermissionCancellation},
    tools::ToolReviewInput,
};
use nessa_agent_domain::agent_execution::{
    executions::MessageChunk,
    permissions::{
        PermissionCancellationReason, PermissionDecision, PermissionEffect, PermissionId,
        PermissionOfferPolicy, PermissionOption, PermissionOptionId, PermissionOptions,
        PermissionScope, RefusalOutcome, ReviewDecline, ReviewDeclineId, ReviewDeclineReason,
    },
    questions::QuestionId,
    sessions::ExecutionSessionId,
};

fn seen(update: ExecutionUpdate) -> Option<TurnEvent> {
    let turn = ExecutionId::new("turn").unwrap();
    let message = ExecutionId::new("message").unwrap();
    TurnEvent::of(
        Fed::Event(Box::new(ExecutionEvent::new(turn, update))),
        &message,
    )
}

fn tool() -> ToolCallUpdate {
    ToolCallUpdate::new(
        ToolCallId::new("tool").unwrap(),
        None,
        None,
        None,
        None,
        None,
    )
}

fn withdrawn() -> PermissionCancellation {
    let turn = ExecutionId::new("turn").unwrap();
    let mut controller = ExecutionController::new(ExecutionSessionId::new("program").unwrap());
    controller.begin_execution(turn.clone()).unwrap();
    let option = PermissionOption::new(
        PermissionOptionId::new("yes").unwrap(),
        "Yes",
        PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request()),
    );
    let input = ToolReviewInput {
        name: "Write".into(),
        arguments_json: "{}".into(),
    };
    let options =
        PermissionOptions::new(vec![option.unwrap()], &PermissionOfferPolicy::once_only());
    let id = PermissionId::new("review").unwrap();
    controller
        .request_permission(&turn, id, tool(), input, options.unwrap(), None)
        .unwrap();
    let reason = PermissionCancellationReason::provider_withdrawal();
    let records = controller.cancel_permissions(&turn, reason, CancellationOrigin::Provider);
    records.unwrap().remove(0)
}

#[test]
fn spec_embed_009_every_update_has_its_event() {
    let text = MessageChunk::text("hi");
    assert_eq!(
        seen(ExecutionUpdate::Message(text)),
        Some(TurnEvent::Text("hi".into()))
    );
    let thought = MessageChunk::thought("hm");
    assert_eq!(
        seen(ExecutionUpdate::Message(thought)),
        Some(TurnEvent::Thought("hm".into()))
    );
    assert_eq!(
        seen(ExecutionUpdate::Tool(tool())),
        Some(TurnEvent::Tool(tool()))
    );
    let parent = ToolCallId::new("parent").unwrap();
    assert_eq!(
        seen(ExecutionUpdate::SubagentTool {
            parent_id: parent.clone(),
            update: tool(),
        }),
        Some(TurnEvent::SubagentTool {
            parent,
            update: tool(),
        })
    );
    let plan = PlanProgress::new(1, 1, 3).unwrap();
    assert_eq!(
        seen(ExecutionUpdate::Plan(plan)),
        Some(TurnEvent::Plan(plan))
    );
    let message = ExecutionId::new("message").unwrap();
    assert_eq!(TurnEvent::of(Fed::Gap, &message), Some(TurnEvent::Skipped));
    let outcome = ExecutionOutcome::Completed;
    assert_eq!(seen(ExecutionUpdate::Finished(outcome)), None);
}

#[test]
fn spec_embed_009_a_review_that_ends_by_itself_is_told_as_closed() {
    let run = ExecutionId::new("turn").unwrap();
    let id = PermissionId::new("review").unwrap();
    let permission = ReviewId::of_permission(&run, &id);
    let question = ReviewId::of_question(&run, &QuestionId::new("review").unwrap());
    let next = ExecutionId::new("next").unwrap();
    assert_ne!(permission, ReviewId::of_permission(&next, &id));
    assert_ne!(permission, question);
    assert_eq!(permission.to_string(), "permission:4:turn:review");
    assert_eq!(question.to_string(), "question:4:turn:review");
    assert_eq!(
        seen(ExecutionUpdate::PermissionCancelled(withdrawn())),
        Some(TurnEvent::ReviewClosed(permission))
    );
    assert_eq!(
        seen(ExecutionUpdate::QuestionClosed {
            id: QuestionId::new("review").unwrap(),
        }),
        Some(TurnEvent::ReviewClosed(question))
    );
}

#[test]
fn spec_embed_009_a_tool_refused_unasked_is_told_once() {
    let first = DeclinedReview::selected(
        ReviewDeclineId::new("1").unwrap(),
        ReviewDecline::new(
            Some("Bash"),
            ReviewDeclineReason::ToolNotReviewable,
            RefusalOutcome::Continue,
        ),
        None,
    )
    .unwrap();
    let written = first.advance(ReviewDeclineStage::WriteConfirmed).unwrap();
    assert_eq!(
        seen(ExecutionUpdate::ReviewDeclined(first)),
        Some(TurnEvent::ToolRefused {
            tool: Some("Bash".into()),
        })
    );
    assert_eq!(seen(ExecutionUpdate::ReviewDeclined(written)), None);
}
