use super::tests::completed_snapshot;
use crate::projection::{bound_view, Projection, MAX_VIEW_BYTES};
use nessa_agent_domain::agent_execution::{
    executions::{
        ExecutionId, ExecutionOutcome, InvocationKind, InvocationStage, MessageChunk, PromptUsage,
        SchedulingCause, UsageCost,
    },
    permissions::{
        PermissionDecision, PermissionEffect, PermissionId, PermissionOfferPolicy,
        PermissionOption, PermissionOptionId, PermissionOptions, PermissionScope,
    },
    tools::{ToolCallId, ToolCallUpdate, ToolKind, ToolObservation, ToolOutcomeClass, ToolStatus},
};
use nessa_agent_ports::agent_execution::{
    executions::{ExecutionEvent, ExecutionUpdate},
    permissions::PermissionAnswerBasis,
    providers::{ExecutionReport, ProviderSessionState},
    sessions::InvocationSchedulingEvent,
    tools::ToolReviewInput,
};
use nessa_session_view::view::{ConversationCapabilities, ConversationPromptUsage};

fn exec(id: &str) -> ExecutionId {
    ExecutionId::new(id).unwrap()
}

fn edge(
    before: Option<InvocationStage>,
    stage: InvocationStage,
    cause: SchedulingCause,
    at: u64,
) -> InvocationSchedulingEvent {
    InvocationSchedulingEvent {
        kind: InvocationKind::Queued,
        target: None,
        before,
        stage,
        cause,
        actor: None,
        steering_failure: None,
        at_ms: Some(at),
    }
}

#[test]
fn projects_turn_timings_usage_denials_and_post_approval_tool_start() {
    let tool_id = ToolCallId::new("call-1").unwrap();
    let perm_id = PermissionId::new("perm-1").unwrap();
    let deny_id = ToolCallId::new("call-2").unwrap();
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
    let events = vec![
        ExecutionEvent::new(
            exec("t1"),
            ExecutionUpdate::Tool(ToolCallUpdate::new(
                tool_id.clone(),
                Some("bash".into()),
                Some(ToolKind::Execute),
                Some(ToolStatus::Pending),
                None,
                None,
            )),
        )
        .stamped_at_arrival(1_100),
        ExecutionEvent::new(
            exec("t1"),
            ExecutionUpdate::PermissionRequested {
                id: perm_id.clone(),
                tool_id: tool_id.clone(),
                observation: ToolObservation::default(),
                input: ToolReviewInput {
                    name: "bash".into(),
                    arguments_json: "{\"cmd\":\"cargo test\"}".into(),
                },
                options,
                deadline: None,
            },
        )
        .stamped_at_arrival(1_150),
        ExecutionEvent::new(
            exec("t1"),
            ExecutionUpdate::PermissionAnswered {
                id: perm_id,
                tool_id: tool_id.clone(),
                effect: PermissionEffect::Allow,
                basis: PermissionAnswerBasis::Person,
            },
        )
        .stamped_at_arrival(3_200),
        ExecutionEvent::new(
            exec("t1"),
            ExecutionUpdate::Tool(ToolCallUpdate::new(
                tool_id,
                Some("bash".into()),
                Some(ToolKind::Execute),
                Some(ToolStatus::Completed),
                None,
                None,
            )),
        )
        .stamped_at_arrival(3_900),
        ExecutionEvent::new(
            exec("t1"),
            ExecutionUpdate::Tool(
                ToolCallUpdate::new(
                    deny_id,
                    Some("rm".into()),
                    Some(ToolKind::Execute),
                    Some(ToolStatus::Failed),
                    None,
                    None,
                )
                .with_outcome_class(ToolOutcomeClass::DeniedByPerson),
            ),
        )
        .stamped_at_arrival(4_000),
        ExecutionEvent::new(
            exec("t1"),
            ExecutionUpdate::Message(MessageChunk::text("done")),
        )
        .stamped_at_arrival(4_100),
    ];

    let mut snap = completed_snapshot("t1", events);
    let mut rec2 = completed_snapshot(
        "t2",
        vec![ExecutionEvent::new(
            exec("t2"),
            ExecutionUpdate::Message(MessageChunk::text("next")),
        )],
    )
    .invocations
    .remove(0);

    snap.invocations[0].scheduling = vec![
        edge(
            None,
            InvocationStage::Queued,
            SchedulingCause::Submitted,
            1_000,
        ),
        edge(
            Some(InvocationStage::Queued),
            InvocationStage::Running,
            SchedulingCause::Dispatched,
            1_050,
        ),
        edge(
            Some(InvocationStage::Running),
            InvocationStage::Settled,
            SchedulingCause::ExecutionSettled,
            4_200,
        ),
    ];
    snap.invocations[0].provider_report = Some(
        ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::Usable,
        )
        .with_usage(PromptUsage::from_settled(
            1,
            4_200,
            [Some(1_000), Some(200), Some(50), Some(500)],
            (Some(12_000), Some(200_000)),
            UsageCost::new("0.10", "USD"),
        )),
    );
    rec2.provider_report = Some(
        ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::Usable,
        )
        .with_usage(PromptUsage::from_settled(
            2,
            5_000,
            [Some(500), Some(100), None, Some(300)],
            (Some(14_000), Some(200_000)),
            UsageCost::new("0.25", "USD"),
        )),
    );
    snap.invocations.push(rec2);

    let view = bound_view(
        Projection::new(
            "conv-1".into(),
            ConversationCapabilities::read_only(),
            Some(&snap),
        )
        .read(),
    );
    assert!(serde_json::to_vec(&view).unwrap().len() <= MAX_VIEW_BYTES);
    assert_eq!(
        view.usage,
        Some(ConversationPromptUsage {
            input_tokens: Some(1_500),
            output_tokens: Some(300),
            reasoning_tokens: Some(50),
            cache_read_tokens: Some(800),
            context_used_tokens: Some(14_000),
            context_size_tokens: Some(200_000),
            cost_amount: Some("0.25".into()),
            cost_currency: Some("USD".into()),
        })
    );
    let m1 = &view.messages[0];
    assert_eq!(m1.submitted_at_ms, Some(1_000));
    assert_eq!(m1.started_at_ms, Some(1_050));
    assert_eq!(m1.ended_at_ms, Some(4_200));
    assert_eq!(m1.permission_denials, Some(1));
    assert_eq!(view.tools[0].started_at_ms, Some(3_200));
}
