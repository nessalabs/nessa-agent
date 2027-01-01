use crate::projection::{bound_view, Projection, MAX_VIEW_BYTES};
use crate::IntoView;
use nessa_agent_domain::agent_execution::{
    executions::{
        ExecutionId, ExecutionOutcome, Initiation, InvocationKind, InvocationStage, MessageChunk,
        PromptUsage, SchedulingCause, UsageCost,
    },
    permissions::{
        PermissionDecision, PermissionEffect, PermissionId, PermissionOfferPolicy,
        PermissionOption, PermissionOptionId, PermissionOptions, PermissionScope,
    },
    prompts::{ProjectRuleContext, PromptText, UserMessage},
    sessions::{ExecutionSessionId, ProviderContext, SessionId},
    tools::{ToolCallId, ToolCallUpdate, ToolKind, ToolObservation, ToolOutcomeClass, ToolStatus},
};
use nessa_agent_ports::agent_execution::{
    executions::{
        ExecutionEvent, ExecutionRequest, ExecutionUpdate, SubmissionMode as InvocationSubmission,
    },
    permissions::{ActionContext, PermissionAnswerBasis},
    providers::{ExecutionReport, OperationCapabilities, ProviderIdentity, ProviderSessionState},
    sessions::{
        InvocationRecord, InvocationSchedulingEvent, SessionSnapshot, SubmissionAcknowledgement,
    },
    tools::ToolReviewInput,
};
use nessa_session_view::view::{ConversationCapabilities, ConversationPromptUsage};

fn capabilities() -> ConversationCapabilities {
    ConversationCapabilities {
        queue: true,
        steer: true,
        resume: false,
        permissions: true,
        image_input: false,
        agent_features: OperationCapabilities::default().into_view(),
    }
}

fn empty_snapshot() -> SessionSnapshot {
    SessionSnapshot {
        id: SessionId::new("conv-trace").unwrap(),
        provider: ProviderIdentity::new("claude-code", "claude-sonnet-4", "cfg").unwrap(),
        provider_context: ProviderContext::recorded_after(
            ExecutionSessionId::new("provider-session").unwrap(),
            0,
        ),
        current_configuration: None,
        model_change: None,
        invocations: Vec::new(),
        queue_history: Vec::new(),
        notes: Vec::new(),
        handoffs: Vec::new(),
        posts: None,
        plan: None,
        earlier_plans: Vec::new(),
        views: Vec::new(),
        turn_outcomes: Vec::new(),
        lease: None,
    }
}

fn make_invocation(
    id: &str,
    user_message: UserMessage,
    scheduling: Vec<InvocationSchedulingEvent>,
    events: Vec<ExecutionEvent>,
    usage: Option<PromptUsage>,
) -> InvocationRecord {
    let report = ExecutionReport::new(
        Some(Ok(ExecutionOutcome::Completed)),
        None,
        ProviderSessionState::Usable,
    )
    .with_usage(usage);
    InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: InvocationSubmission::Queued,
        request: ExecutionRequest {
            execution_id: ExecutionId::new(id).unwrap(),
            user_message,
            estimated_input_tokens: 10,
            reserved_output_tokens: 10,
        },
        actor: ActionContext::new("person-1", "desktop", format!("req-{id}")).unwrap(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Acknowledged,
        events,
        scheduling,
        provider_report: Some(report),
        local_cancellation: None,
        stop_asked: None,
        local_outcome: Some(ExecutionOutcome::Completed),
        result: Some(Ok(ExecutionOutcome::Completed)),
    }
}

fn sched_edge(
    before: Option<InvocationStage>,
    stage: InvocationStage,
    cause: SchedulingCause,
    at_ms: u64,
) -> InvocationSchedulingEvent {
    InvocationSchedulingEvent {
        kind: InvocationKind::Queued,
        target: None,
        before,
        stage,
        cause,
        actor: None,
        steering_failure: None,
        at_ms: Some(at_ms),
    }
}

fn dummy_permission_requested(
    exec_id: &ExecutionId,
    perm_id: &str,
    tool_id: &str,
    tool_name: &str,
    at_ms: u64,
) -> ExecutionEvent {
    let options = PermissionOptions::new(
        vec![
            PermissionOption::new(
                PermissionOptionId::new("allow").unwrap(),
                "Allow",
                PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request()),
            )
            .unwrap(),
            PermissionOption::new(
                PermissionOptionId::new("deny").unwrap(),
                "Deny",
                PermissionDecision::new(PermissionEffect::Deny, PermissionScope::request()),
            )
            .unwrap(),
        ],
        &PermissionOfferPolicy::once_only(),
    )
    .unwrap();
    ExecutionEvent::new(
        exec_id.clone(),
        ExecutionUpdate::PermissionRequested {
            id: PermissionId::new(perm_id).unwrap(),
            tool_id: ToolCallId::new(tool_id).unwrap(),
            observation: ToolObservation::default(),
            input: ToolReviewInput {
                name: tool_name.into(),
                arguments_json: "{\"cmd\":\"cargo test\"}".into(),
            },
            options,
            deadline: None,
        },
    )
    .stamped_at_arrival(at_ms)
}

#[test]
fn spec_atrace_003_permission_wait_separated_from_tool_exec() {
    let exec = ExecutionId::new("turn-1").unwrap();
    let events = vec![
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::Tool(ToolCallUpdate::new(
                ToolCallId::new("call-1").unwrap(),
                Some("cargo test".into()),
                Some(ToolKind::Execute),
                Some(ToolStatus::Pending),
                None,
                None,
            )),
        )
        .stamped_at_arrival(1_000),
        dummy_permission_requested(&exec, "perm-1", "call-1", "bash", 1_000),
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::PermissionAnswered {
                id: PermissionId::new("perm-1").unwrap(),
                tool_id: ToolCallId::new("call-1").unwrap(),
                effect: PermissionEffect::Allow,
                basis: PermissionAnswerBasis::Person,
            },
        )
        .stamped_at_arrival(4_000),
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::Tool(
                ToolCallUpdate::new(
                    ToolCallId::new("call-1").unwrap(),
                    Some("cargo test".into()),
                    Some(ToolKind::Execute),
                    Some(ToolStatus::Completed),
                    None,
                    None,
                )
                .with_outcome_class(ToolOutcomeClass::Ok),
            ),
        )
        .stamped_at_arrival(5_200),
        dummy_permission_requested(&exec, "perm-2", "call-2", "bash", 5_300),
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::PermissionAnswered {
                id: PermissionId::new("perm-2").unwrap(),
                tool_id: ToolCallId::new("call-2").unwrap(),
                effect: PermissionEffect::Allow,
                basis: PermissionAnswerBasis::Person,
            },
        )
        .stamped_at_arrival(7_300),
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::Tool(
                ToolCallUpdate::new(
                    ToolCallId::new("call-2").unwrap(),
                    Some("cargo clippy".into()),
                    Some(ToolKind::Execute),
                    Some(ToolStatus::Completed),
                    None,
                    None,
                )
                .with_outcome_class(ToolOutcomeClass::Ok),
            ),
        )
        .stamped_at_arrival(8_000),
        dummy_permission_requested(&exec, "perm-3", "call-3", "bash", 8_100),
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::PermissionAnswered {
                id: PermissionId::new("perm-3").unwrap(),
                tool_id: ToolCallId::new("call-3").unwrap(),
                effect: PermissionEffect::Allow,
                basis: PermissionAnswerBasis::Rule {
                    rule_id: "rule-auto".into(),
                },
            },
        )
        .stamped_at_arrival(8_120),
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::Tool(ToolCallUpdate::new(
                ToolCallId::new("call-3").unwrap(),
                Some("ls".into()),
                Some(ToolKind::Execute),
                Some(ToolStatus::Completed),
                None,
                None,
            )),
        )
        .stamped_at_arrival(8_200),
        dummy_permission_requested(&exec, "perm-4", "call-4", "bash", 8_300),
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::PermissionAnswered {
                id: PermissionId::new("perm-4").unwrap(),
                tool_id: ToolCallId::new("call-4").unwrap(),
                effect: PermissionEffect::Deny,
                basis: PermissionAnswerBasis::Person,
            },
        )
        .stamped_at_arrival(9_000),
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::Tool(
                ToolCallUpdate::new(
                    ToolCallId::new("call-4").unwrap(),
                    Some("rm -rf".into()),
                    Some(ToolKind::Execute),
                    Some(ToolStatus::Failed),
                    None,
                    None,
                )
                .with_outcome_class(ToolOutcomeClass::DeniedByPerson),
            ),
        )
        .stamped_at_arrival(9_005),
        ExecutionEvent::new(exec, ExecutionUpdate::Finished(ExecutionOutcome::Completed))
            .stamped_at_arrival(9_100),
    ];

    let mut snapshot = empty_snapshot();
    snapshot.invocations.push(make_invocation(
        "turn-1",
        UserMessage::text_only(PromptText::new("Run checks").unwrap()),
        vec![
            sched_edge(
                None,
                InvocationStage::Queued,
                SchedulingCause::Submitted,
                900,
            ),
            sched_edge(
                Some(InvocationStage::Queued),
                InvocationStage::Running,
                SchedulingCause::Dispatched,
                950,
            ),
            sched_edge(
                Some(InvocationStage::Running),
                InvocationStage::Settled,
                SchedulingCause::ExecutionSettled,
                9_100,
            ),
        ],
        events,
        None,
    ));

    let view = Projection::new("conv-trace".into(), capabilities(), Some(&snapshot)).read();
    assert_eq!(view.tools.len(), 4);

    let call1 = view.tools.iter().find(|t| t.tool_id == "call-1").unwrap();
    assert_eq!(call1.started_at_ms, Some(4_000));
    assert_eq!(call1.ended_at_ms, Some(5_200));
    assert_eq!(call1.permission_wait_ms, Some(3_000));

    let call2 = view.tools.iter().find(|t| t.tool_id == "call-2").unwrap();
    assert_eq!(call2.started_at_ms, Some(7_300));
    assert_eq!(call2.ended_at_ms, Some(8_000));
    assert_eq!(call2.permission_wait_ms, Some(2_000));

    let call3 = view.tools.iter().find(|t| t.tool_id == "call-3").unwrap();
    assert_eq!(call3.started_at_ms, Some(8_120));
    assert_eq!(call3.ended_at_ms, Some(8_200));
    assert_eq!(call3.permission_wait_ms, None);

    let call4 = view.tools.iter().find(|t| t.tool_id == "call-4").unwrap();
    assert_eq!(call4.started_at_ms, Some(9_005));
    assert_eq!(call4.permission_wait_ms, Some(700));

    let msg = &view.messages[0];
    assert_eq!(msg.submitted_at_ms, Some(900));
    assert_eq!(msg.started_at_ms, Some(950));
    assert_eq!(msg.ended_at_ms, Some(9_100));
    assert_eq!(msg.human_permission_wait_ms, Some(5_700));
    assert_eq!(msg.permission_denials, Some(1));
    assert_eq!(view.permission_denials, Some(1));
}

#[test]
fn spec_atrace_004_projection_strips_and_validates_trailing_rule_citations() {
    let exec = ExecutionId::new("turn-rules").unwrap();
    let user_msg = UserMessage::text_only(PromptText::new("Apply project rules").unwrap())
        .with_project_rules(vec![
            ProjectRuleContext::new("no-prose-comments", 2, "Write zero prose comments.").unwrap(),
            ProjectRuleContext::new("cedar-only", 1, "Authorize policy via Cedar.").unwrap(),
        ])
        .unwrap();

    let reply_text =
        "Finished the projection with [links](https://nessa.dev).\n\n[nessa-rules: no-prose-comments@2, no-prose-comments@1, phantom@3, cedar-only@1, no-prose-comments@2]\n";
    let events = vec![
        ExecutionEvent::new(
            exec.clone(),
            ExecutionUpdate::Message(MessageChunk::text(reply_text)),
        )
        .stamped_at_arrival(2_000),
        ExecutionEvent::new(exec, ExecutionUpdate::Finished(ExecutionOutcome::Completed))
            .stamped_at_arrival(2_100),
    ];

    let mut snapshot = empty_snapshot();
    snapshot.invocations.push(make_invocation(
        "turn-rules",
        user_msg,
        vec![
            sched_edge(
                None,
                InvocationStage::Running,
                SchedulingCause::Dispatched,
                1_900,
            ),
            sched_edge(
                Some(InvocationStage::Running),
                InvocationStage::Settled,
                SchedulingCause::ExecutionSettled,
                2_100,
            ),
        ],
        events,
        None,
    ));

    let view = Projection::new("conv-trace".into(), capabilities(), Some(&snapshot)).read();
    let msg = &view.messages[0];
    assert_eq!(
        msg.display_text,
        "Finished the projection with [links](https://nessa.dev)."
    );
    assert_eq!(
        msg.parts[0].text,
        "Finished the projection with [links](https://nessa.dev)."
    );
    assert_eq!(
        msg.rule_citations,
        vec![
            ("no-prose-comments".to_owned(), 2),
            ("cedar-only".to_owned(), 1),
        ]
    );

    let mut live = Projection::new("conv-live".into(), capabilities(), None);
    live.set_admitted_rules("live-1", vec![("rule-x".into(), 4)]);
    let live_exec = ExecutionId::new("live-1").unwrap();
    live.observe(
        &ExecutionEvent::new(
            live_exec.clone(),
            ExecutionUpdate::Message(MessageChunk::text("Streaming text\n[nessa-rules: rule-x")),
        )
        .stamped_at_arrival(100),
    );
    let partial_view = live.read();
    assert_eq!(
        partial_view.messages[0].display_text,
        "Streaming text\n[nessa-rules: rule-x"
    );
    assert!(partial_view.messages[0].rule_citations.is_empty());

    live.observe(
        &ExecutionEvent::new(
            live_exec.clone(),
            ExecutionUpdate::Message(MessageChunk::text("@4]\n")),
        )
        .stamped_at_arrival(120),
    );
    let completed_trailer = live.read();
    assert_eq!(completed_trailer.messages[0].display_text, "Streaming text");
    assert_eq!(
        completed_trailer.messages[0].rule_citations,
        vec![("rule-x".to_owned(), 4)]
    );

    live.observe(
        &ExecutionEvent::new(
            live_exec,
            ExecutionUpdate::Message(MessageChunk::text("Followed by more prose.")),
        )
        .stamped_at_arrival(140),
    );
    let continued = live.read();
    assert_eq!(
        continued.messages[0].display_text,
        "Streaming text\n[nessa-rules: rule-x@4]\nFollowed by more prose."
    );
    assert!(continued.messages[0].rule_citations.is_empty());
}

#[test]
fn spec_atrace_005_projects_scheduling_timestamps_and_prompt_usage_within_max_view_bytes() {
    let mut snapshot = empty_snapshot();
    for idx in 0..26u64 {
        let id = format!("turn-{idx}");
        let exec = ExecutionId::new(&id).unwrap();
        let usage = PromptUsage::from_parts(
            i64::try_from(idx + 1).unwrap(),
            10_000 + idx * 1_000,
            Some(1_000),
            Some(250),
            Some(50),
            Some(400),
            Some(12_000 + idx * 1_000),
            Some(200_000),
            UsageCost::new(format!("0.{:04}", (idx + 1) * 25), "USD"),
        );
        let events = vec![
            ExecutionEvent::new(
                exec.clone(),
                ExecutionUpdate::Message(MessageChunk::text(format!(
                    "Answer {idx}: {}",
                    "x".repeat(2_400)
                ))),
            )
            .stamped_at_arrival(10_100 + idx * 1_000),
            ExecutionEvent::new(exec, ExecutionUpdate::Finished(ExecutionOutcome::Completed))
                .stamped_at_arrival(10_500 + idx * 1_000),
        ];
        snapshot.invocations.push(make_invocation(
            &id,
            UserMessage::text_only(PromptText::new(format!("Prompt {idx}")).unwrap()),
            vec![
                sched_edge(
                    None,
                    InvocationStage::Queued,
                    SchedulingCause::Submitted,
                    10_000 + idx * 1_000,
                ),
                sched_edge(
                    Some(InvocationStage::Queued),
                    InvocationStage::Running,
                    SchedulingCause::Dispatched,
                    10_050 + idx * 1_000,
                ),
                sched_edge(
                    Some(InvocationStage::Running),
                    InvocationStage::Settled,
                    SchedulingCause::ExecutionSettled,
                    10_500 + idx * 1_000,
                ),
            ],
            events,
            usage,
        ));
    }

    let view =
        bound_view(Projection::new("conv-trace".into(), capabilities(), Some(&snapshot)).read());
    let encoded = serde_json::to_vec(&view).unwrap();
    assert!(encoded.len() <= MAX_VIEW_BYTES);
    assert!(view.earlier);

    assert_eq!(
        view.usage,
        Some(ConversationPromptUsage {
            input_tokens: Some(26_000),
            output_tokens: Some(6_500),
            reasoning_tokens: Some(1_300),
            cache_read_tokens: Some(10_400),
            context_used_tokens: Some(37_000),
            context_size_tokens: Some(200_000),
            cost_amount: Some("0.0650".into()),
            cost_currency: Some("USD".into()),
        })
    );

    let latest = view.messages.last().unwrap();
    assert_eq!(latest.execution_id, "turn-25");
    assert_eq!(latest.submitted_at_ms, Some(35_000));
    assert_eq!(latest.started_at_ms, Some(35_050));
    assert_eq!(latest.ended_at_ms, Some(35_500));
    assert_eq!(
        latest.usage,
        Some(ConversationPromptUsage {
            input_tokens: Some(1_000),
            output_tokens: Some(250),
            reasoning_tokens: Some(50),
            cache_read_tokens: Some(400),
            context_used_tokens: Some(37_000),
            context_size_tokens: Some(200_000),
            cost_amount: Some("0.0650".into()),
            cost_currency: Some("USD".into()),
        })
    );
}
