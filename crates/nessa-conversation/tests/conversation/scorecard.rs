use super::*;
use crate::application::{
    ConversationRepository, ScorecardRuleState, ScorecardStanding, ScorecardSteerAsk,
    ScorecardSteerPlace, ScorecardSteerSend, ScorecardTestsStand, ScorecardTestsState,
    ScorecardToolAsk, ScorecardToolFailure, ScorecardToolNotRunBy, ScorecardToolRunEnd,
    ScorecardToolSectionId, ScorecardToolShow, SteerOriginKind, GRANT_READER_SURFACE,
};
use nessa_agent_domain::agent_execution::{
    executions::{
        ExecutionId, ExecutionOutcome, Initiation, InvocationKind, InvocationStage, MessageChunk,
        PromptUsage, SchedulingCause, SubmissionMode as DomainSubmissionMode, UsageCost,
    },
    prompts::{ProjectRuleContext, PromptText, UserMessage},
    sessions::{ExecutionSessionId, ProviderContext, SessionId},
    tools::{
        FilePath, ToolCallId, ToolCallInput, ToolCallUpdate, ToolContent, ToolKind,
        ToolOutcomeClass, ToolStatus,
    },
};
use nessa_agent_ports::agent_execution::{
    executions::{ExecutionEvent, ExecutionRequest, ExecutionUpdate},
    permissions::ActionContext,
    providers::{ExecutionReport, ProviderIdentity, ProviderSessionState},
    sessions::{
        InvocationRecord, InvocationSchedulingEvent, SessionSnapshot, SubmissionAcknowledgement,
    },
};
use nessa_conversation_core::scorecard::{
    RuleUseRecordSource, RuleUseState, ScorecardStore, SteerKind, StoredRuleUse, StoredSteer,
};
use nessa_session_view::{domain::ConversationTitle, view::SettleKind};

fn org() -> OrganizationId {
    OrganizationId::new("org").unwrap()
}

fn person(name: &str) -> PrincipalId {
    PrincipalId::new(name).unwrap()
}

async fn make_chat(h: &Harness, suffix: u16, owner_name: &str) -> ConversationId {
    let id = ConversationId::new(&format!("00000000-0000-4000-8000-00009999{suffix:04}")).unwrap();
    create_conversation(
        &h.store,
        &id,
        Owner::person(org(), person(owner_name)),
        person(owner_name),
        h.now_ms,
    )
    .await;
    id
}

fn grant_reader_caller(principal: &str, action: &str) -> ConversationCaller {
    let mut c = caller("org", principal, action);
    c.surface_id = GRANT_READER_SURFACE.to_owned();
    c
}

fn build_snapshot(chat_id: &ConversationId, invocations: Vec<InvocationRecord>) -> SessionSnapshot {
    use nessa_agent_domain::agent_execution::executions::QueueMutation;
    use nessa_agent_ports::agent_execution::sessions::QueueHistoryRecord;
    let mut queue_history = Vec::with_capacity(invocations.len() * 2);
    for rec in &invocations {
        queue_history.push(QueueHistoryRecord {
            mutation: QueueMutation::Admitted {
                id: rec.request.execution_id.clone(),
                kind: InvocationKind::Queued,
            },
            actor: Some(rec.actor.clone()),
            scheduling_length: Some(1),
        });
        queue_history.push(QueueHistoryRecord {
            mutation: QueueMutation::Selected {
                id: rec.request.execution_id.clone(),
            },
            actor: None,
            scheduling_length: Some(1),
        });
    }
    SessionSnapshot {
        model_change: None,
        current_configuration: None,
        id: SessionId::new(chat_id.to_string()).unwrap(),
        provider: ProviderIdentity::new("gateway-test", "test", "test").unwrap(),
        provider_context: ProviderContext::recorded_after(
            ExecutionSessionId::new("provider-1").unwrap(),
            0,
        ),
        invocations,
        queue_history,
        lease: None,
        handoffs: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        views: Vec::new(),
        turn_outcomes: Vec::new(),
        posts: None,
        notes: Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
fn make_invocation(
    exec_id: &str,
    prompt: &str,
    rules: Vec<ProjectRuleContext>,
    submitted_ms: u64,
    started_ms: u64,
    settled_ms: u64,
    cancelled: bool,
    events: Vec<ExecutionEvent>,
    usd_cost: Option<&str>,
) -> InvocationRecord {
    let mut user_msg = UserMessage::text_only(PromptText::new(prompt).unwrap());
    if !rules.is_empty() {
        user_msg = user_msg.with_project_rules(rules).unwrap();
    }
    let request = ExecutionRequest {
        execution_id: ExecutionId::new(exec_id).unwrap(),
        user_message: user_msg,
        estimated_input_tokens: 1,
        reserved_output_tokens: 1,
    };
    let actor = ActionContext::new("owner", "panel", exec_id).unwrap();
    let mk_sched = |before: Option<InvocationStage>,
                    stage: InvocationStage,
                    cause: SchedulingCause,
                    sched_actor: Option<ActionContext>,
                    at_ms: u64| InvocationSchedulingEvent {
        kind: InvocationKind::Queued,
        target: None,
        before,
        stage,
        cause,
        actor: sched_actor,
        steering_failure: None,
        at_ms: Some(at_ms),
    };
    let mut scheduling = vec![
        mk_sched(
            None,
            InvocationStage::Queued,
            SchedulingCause::Submitted,
            Some(actor.clone()),
            submitted_ms,
        ),
        mk_sched(
            Some(InvocationStage::Queued),
            InvocationStage::Running,
            SchedulingCause::Dispatched,
            None,
            started_ms,
        ),
    ];
    let result = if cancelled {
        scheduling.push(mk_sched(
            Some(InvocationStage::Running),
            InvocationStage::Settled,
            SchedulingCause::ExecutionSettled,
            None,
            settled_ms,
        ));
        Some(Ok(ExecutionOutcome::Cancelled))
    } else {
        scheduling.push(mk_sched(
            Some(InvocationStage::Running),
            InvocationStage::Settled,
            SchedulingCause::ExecutionSettled,
            None,
            settled_ms,
        ));
        Some(Ok(ExecutionOutcome::Completed))
    };
    let provider_report = usd_cost.map(|amount| {
        let usage = PromptUsage::from_parts(
            1,
            settled_ms,
            Some(12_000),
            Some(1_500),
            Some(300),
            Some(8_000),
            Some(42_000),
            Some(200_000),
            Some(UsageCost::new(amount, "USD").unwrap()),
        );
        ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::Usable,
        )
        .with_usage(usage)
    });
    InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: DomainSubmissionMode::Queued,
        request,
        actor: ActionContext::new("owner", "panel", exec_id).unwrap(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Acknowledged,
        events,
        scheduling,
        provider_report,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        result,
    }
}

#[allow(clippy::too_many_arguments)]
fn tool_event(
    exec_id: &str,
    tool_id: &str,
    kind: ToolKind,
    status: ToolStatus,
    name: &str,
    input_json: &str,
    outcome: Option<ToolOutcomeClass>,
    at_ms: u64,
) -> ExecutionEvent {
    let mut update = ToolCallUpdate::new(
        ToolCallId::new(tool_id).unwrap(),
        Some(name.to_owned()),
        Some(kind),
        Some(status),
        None,
        None,
    )
    .with_tool_name(name)
    .with_input(ToolCallInput::new(input_json).unwrap());
    if let Some(oc) = outcome {
        update = update.with_outcome_class(oc);
    }
    ExecutionEvent::new(
        ExecutionId::new(exec_id).unwrap(),
        ExecutionUpdate::Tool(update),
    )
    .with_observed_at_ms(at_ms)
}

#[tokio::test]
async fn spec_atrace_006_gateway_scorecard_overview_tools_rules_and_steers() {
    let h = harness(None);
    let chat_id = make_chat(&h, 1, "owner").await;

    let edit_update = ToolCallUpdate::new(
        ToolCallId::new("c-edit").unwrap(),
        Some("write".to_owned()),
        Some(ToolKind::Edit),
        Some(ToolStatus::Completed),
        None,
        Some(vec![ToolContent::diff(
            FilePath::new("src/lib.rs").unwrap(),
            Some("fn old() {}\n".to_owned()),
            "fn new_a() {}\nfn new_b() {}\n",
        )]),
    )
    .with_tool_name("write")
    .with_outcome_class(ToolOutcomeClass::Ok);

    let inv1 = make_invocation(
        "t1",
        "Update lib and run cargo test",
        vec![ProjectRuleContext::new("r-unreported", 2, "Keep code clean").unwrap()],
        1_000,
        1_200,
        11_000,
        false,
        vec![
            ExecutionEvent::new(
                ExecutionId::new("t1").unwrap(),
                ExecutionUpdate::Tool(edit_update),
            )
            .with_observed_at_ms(2_000),
            tool_event(
                "t1",
                "c-read",
                ToolKind::Read,
                ToolStatus::Completed,
                "read",
                r#"{"path":"src/lib.rs"}"#,
                Some(ToolOutcomeClass::Ok),
                2_500,
            ),
            tool_event(
                "t1",
                "c-denied",
                ToolKind::Execute,
                ToolStatus::Failed,
                "bash",
                r#"{"command":"rm -rf target"}"#,
                Some(ToolOutcomeClass::DeniedByPerson),
                3_000,
            ),
            tool_event(
                "t1",
                "c-test-1",
                ToolKind::Execute,
                ToolStatus::Completed,
                "bash",
                r#"{"command":"cargo test"}"#,
                Some(ToolOutcomeClass::Ok),
                5_000,
            ),
            tool_event(
                "t1",
                "c-test-2",
                ToolKind::Execute,
                ToolStatus::Failed,
                "bash",
                r#"{"command":"cargo test"}"#,
                Some(ToolOutcomeClass::NonZeroExit { code: 101 }),
                9_000,
            ),
        ],
        Some("0.0425"),
    );

    let snapshot = build_snapshot(&chat_id, vec![inv1]);
    h.snapshots
        .lock()
        .unwrap()
        .insert(chat_id.to_string(), snapshot);

    let mut ask = sample_ask("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", vec![], None, 2_000);
    ask.shown_at_ms = Some(6_000);
    ConversationSummaries::record(
        h.store.as_ref(),
        &chat_id,
        ConversationSummary::after_asking(None, ask),
        "default",
        None,
    )
    .await
    .unwrap();
    let before = ConversationSummaries::load(h.store.as_ref(), &chat_id)
        .await
        .unwrap();
    let settled = ConversationSummary::after_message(before.as_ref(), "Option A", None, 9_500)
        .answering(
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            "Option A",
            Settlement {
                by: DecisionActor::Chat,
                kind: SettleKind::Decided,
            },
            9_500,
        );
    ConversationSummaries::record(
        h.store.as_ref(),
        &chat_id,
        settled,
        "default",
        Some("owner"),
    )
    .await
    .unwrap();

    let overview = h
        .service
        .scorecard_overview(caller("org", "owner", "ov-1"), chat_id.clone())
        .await
        .unwrap();

    assert_eq!(
        overview.standing,
        ScorecardStanding::Ready {
            is_pushed: Some(false),
            still_failing: Some("cargo test".into()),
        }
    );
    assert_eq!(
        overview.tests,
        Some(ScorecardTestsStand::Ran {
            state: ScorecardTestsState::Failing,
            command: "cargo test".into(),
        })
    );
    assert_eq!(
        overview.changes,
        Some(crate::application::ScorecardChanges {
            additions: 2,
            deletions: 1,
        })
    );
    assert_eq!(overview.rules, None);
    assert_eq!(overview.tool_calls, Some(5));
    assert_eq!(overview.cost_micros, Some(42_500));
    let time = overview.time.expect("time present");
    assert_eq!(time.total_ms, 10_000);
    assert_eq!(time.waited_on_you_ms, 3_500);
    assert!(time.waited_on_you_ms <= time.total_ms);

    let rules = h
        .service
        .scorecard_rules(caller("org", "owner", "rules-1"), chat_id.clone())
        .await
        .unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].id, "r-unreported");
    assert_eq!(rules[0].rev, 2);
    assert_eq!(rules[0].state, ScorecardRuleState::Told);

    let sections = h
        .service
        .scorecard_tools(
            caller("org", "owner", "tools-1"),
            chat_id.clone(),
            ScorecardToolAsk {
                find: String::new(),
                show: ScorecardToolShow::Everything,
            },
            10,
        )
        .await
        .unwrap();

    let sec_ids: Vec<_> = sections.iter().map(|s| (s.id, s.count)).collect();
    assert_eq!(
        sec_ids,
        vec![
            (ScorecardToolSectionId::Failing, 1),
            (ScorecardToolSectionId::Command, 1),
            (ScorecardToolSectionId::Edit, 1),
            (ScorecardToolSectionId::Look, 1),
        ]
    );
    let rm_group = &sections[1].groups.items[0];
    assert_eq!(rm_group.target, "rm -rf target");
    assert_eq!(rm_group.failures, 0);
    assert_eq!(
        rm_group.latest.end,
        ScorecardToolRunEnd::NotRun {
            by: ScorecardToolNotRunBy::You
        }
    );
    assert_eq!(rm_group.latest.turn, 1);

    let test_runs = h
        .service
        .scorecard_runs(
            caller("org", "owner", "runs-1"),
            chat_id.clone(),
            "command:cargo test".into(),
            1,
        )
        .await
        .unwrap();
    assert_eq!(test_runs.items.len(), 1);
    assert_eq!(
        test_runs.items[0].end,
        ScorecardToolRunEnd::Failed {
            why: Some(ScorecardToolFailure::ExitCode)
        }
    );
    let cursor = test_runs.more.as_ref().unwrap().cursor.clone();
    let next_runs = h
        .service
        .scorecard_more_runs(
            caller("org", "owner", "runs-2"),
            chat_id.clone(),
            "command:cargo test".into(),
            cursor,
            10,
        )
        .await
        .unwrap();
    assert_eq!(next_runs.items.len(), 1);
    assert!(next_runs.more.is_none());

    let moved_err = h
        .service
        .scorecard_more_runs(
            caller("org", "owner", "runs-moved"),
            chat_id.clone(),
            "command:cargo test".into(),
            "vanished-cursor".into(),
            10,
        )
        .await
        .unwrap_err();
    assert!(matches!(moved_err, ConversationError::ScorecardMoved));
}

#[tokio::test]
async fn rules_record_turn_citations_helper_cited_rule_ids_and_ask_override_corrections() {
    let h = harness(None);
    let chat_id = make_chat(&h, 11, "owner").await;

    for (text, action) in [
        ("Always keep domain pure", "c-r1"),
        ("Route policy through Cedar", "c-r2"),
        ("Prefer single authority", "c-r3"),
    ] {
        h.service
            .change_rule(
                caller("org", "owner", action),
                RuleChangeRequest {
                    text: Some(text.into()),
                    ..rule_change("default", RuleChangeOp::Confirm)
                },
            )
            .await
            .unwrap();
    }
    let confirmed = h
        .service
        .confirmed_project_rule_contexts(&chat_id)
        .await
        .unwrap();
    assert_eq!(confirmed.len(), 3);
    let r1 = confirmed[0].id().to_owned();
    let r2 = confirmed[1].id().to_owned();
    let r3 = confirmed[2].id().to_owned();

    let inv = make_invocation(
        "exec-cite-1",
        "Check Cedar wiring",
        confirmed.clone(),
        1_000,
        1_100,
        2_000,
        false,
        vec![ExecutionEvent::new(
            ExecutionId::new("exec-cite-1").unwrap(),
            ExecutionUpdate::Message(MessageChunk::text(format!(
                "Routed scorecard access through Cedar.\n[nessa-rules: {r2}@1, bogus@99]"
            ))),
        )
        .with_observed_at_ms(1_900)],
        None,
    );
    let snap = build_snapshot(&chat_id, vec![inv]);
    h.snapshots
        .lock()
        .unwrap()
        .insert(chat_id.to_string(), snap.clone());
    h.service
        .record_settled_turn_scorecard_effects(&chat_id, &snap, "exec-cite-1")
        .await;

    let conv_record = ConversationRepository::load(h.store.as_ref(), &chat_id)
        .await
        .unwrap()
        .unwrap();
    h.service
        .record_helper_cited_rule_ids(
            &conv_record,
            "default",
            "ask-r3",
            Some(std::slice::from_ref(&r3)),
            Some("Helper cited single-authority rule"),
        )
        .await;

    let ask = sample_ask(
        "ask-r3",
        vec![AskAssumption {
            text: "Keep a single authority".into(),
            basis: AssumptionBasis::Rule {
                id: r3.clone(),
                rev: 1,
            },
        }],
        None,
        3_000,
    );
    h.service
        .record_ask_rule_assumptions(&chat_id, "default", "org", &ask, Some("exec-cite-1"))
        .await;

    let settled = nessa_session_view::domain::SettledAsk {
        ask,
        outcome: nessa_session_view::view::OwnerDecisionOutcome::Decided {
            text: "Option B".into(),
            choice: Some(1),
            at_ms: 3_500,
            settled_by: DecisionActor::Pill,
        },
    };
    h.service
        .record_settled_ask_effects(&chat_id, "default", &settled)
        .await;

    let uses = h
        .store
        .list_conversation_rule_uses("org", &chat_id.to_string())
        .unwrap();
    assert!(uses.iter().any(|u| u.rule_id == r2
        && u.state == RuleUseState::Followed
        && u.source == RuleUseRecordSource::Turn));
    assert!(!uses.iter().any(|u| u.rule_id == "bogus"));
    assert!(uses.iter().any(|u| u.rule_id == r3
        && u.state == RuleUseState::Followed
        && u.source == RuleUseRecordSource::Helper));
    assert!(uses.iter().any(|u| u.rule_id == r3
        && u.state == RuleUseState::Corrected
        && u.source == RuleUseRecordSource::AskOwner));

    let _ = StoredRuleUse {
        use_id: format!("unused-check-{r1}"),
        org_id: "org".into(),
        project_id: "default".into(),
        conversation_id: chat_id.to_string(),
        turn_number: 1,
        turn_id: "t".into(),
        tool_call_id: None,
        rule_id: r1.clone(),
        rule_rev: 1,
        state: RuleUseState::Followed,
        source: RuleUseRecordSource::Turn,
        note: String::new(),
        at_ms: 1,
    };

    let rules = h
        .service
        .scorecard_rules(caller("org", "owner", "list-rules"), chat_id.clone())
        .await
        .unwrap();
    assert_eq!(rules[0].id, r3);
    assert_eq!(rules[0].state, ScorecardRuleState::Corrected);
    assert!(rules
        .iter()
        .any(|r| r.id == r2 && r.state == ScorecardRuleState::Followed));
    assert!(rules
        .iter()
        .any(|r| r.id == r1 && r.state == ScorecardRuleState::Told));

    let overview = h
        .service
        .scorecard_overview(caller("org", "owner", "ov-corr"), chat_id)
        .await
        .unwrap();
    assert_eq!(
        overview.rules,
        Some(crate::application::ScorecardRulesSummary { corrected: 1 })
    );
}

#[tokio::test]
async fn steers_preserve_and_filter_origins_sync_titles_and_enforce_grant_reader_cedar_scope() {
    let h = harness(None);
    let chat_a = make_chat(&h, 21, "owner").await;
    let chat_b = make_chat(&h, 22, "owner").await;

    for (id, conv, kind, origin_kind, detail, at_ms) in [
        (
            "st-person",
            &chat_a,
            SteerKind::Steered,
            "person",
            Some("computer"),
            10_000u64,
        ),
        (
            "st-grant",
            &chat_a,
            SteerKind::Refused,
            "grant",
            Some("grant-9:phone"),
            11_000,
        ),
        (
            "st-agent",
            &chat_a,
            SteerKind::ChangedPlan,
            "agent",
            Some("parent-thread:turn-3"),
            12_000,
        ),
        (
            "st-workflow",
            &chat_b,
            SteerKind::OtherAnswer,
            "workflow",
            Some("wf-nightly"),
            13_000,
        ),
        (
            "st-helper",
            &chat_a,
            SteerKind::ChangedPlan,
            "decision_helper",
            None,
            14_000,
        ),
    ] {
        h.store
            .upsert_steer(&StoredSteer {
                steer_id: id.into(),
                org_id: "org".into(),
                project_id: "default".into(),
                owner_id: "owner".into(),
                conversation_id: conv.to_string(),
                chat_title: "Initial title".into(),
                turn_id: "t1".into(),
                turn_number: 1,
                kind,
                origin_kind: origin_kind.into(),
                origin_detail: detail.map(str::to_owned),
                words: Some(format!("words for {id}")),
                before_text: "Working".into(),
                target_text: Some("src/main.rs".into()),
                after_text: None,
                at_ms,
                sent_at_ms: None,
                evaluated_at_ms: None,
            })
            .unwrap();
    }

    ConversationSummaries::record(
        h.store.as_ref(),
        &chat_a,
        ConversationSummary::after_message(None, "Initial title", None, 9_000),
        "default",
        Some("owner"),
    )
    .await
    .unwrap();

    let renamed = h
        .service
        .rename(
            chat_a.clone(),
            caller("org", "owner", "rename-a"),
            ConversationTitle::new("Renamed chat A").unwrap(),
        )
        .await
        .unwrap();
    assert!(renamed);

    let human_chat_a = h
        .service
        .scorecard_steers(
            caller("org", "owner", "steers-human"),
            chat_a.clone(),
            ScorecardSteerAsk {
                place: ScorecardSteerPlace::Chat,
                kind: None,
                days: None,
                is_unsent_only: false,
                origin: Some("human".into()),
            },
            10,
        )
        .await
        .unwrap();
    let human_ids: Vec<_> = human_chat_a
        .items
        .iter()
        .map(|s| (s.id.as_str(), s.origin.kind, s.chat_title.as_str()))
        .collect();
    assert_eq!(
        human_ids,
        vec![
            ("st-grant", SteerOriginKind::Grant, "Renamed chat A"),
            ("st-person", SteerOriginKind::Person, "Renamed chat A"),
        ]
    );

    let agent_only = h
        .service
        .scorecard_steers(
            caller("org", "owner", "steers-agent"),
            chat_a.clone(),
            ScorecardSteerAsk {
                place: ScorecardSteerPlace::Chat,
                kind: None,
                days: None,
                is_unsent_only: false,
                origin: Some("agent".into()),
            },
            10,
        )
        .await
        .unwrap();
    assert_eq!(agent_only.items.len(), 1);
    assert_eq!(agent_only.items[0].id, "st-agent");
    assert_eq!(agent_only.items[0].origin.kind, SteerOriginKind::Agent);
    assert_eq!(
        agent_only.items[0].origin.detail.as_deref(),
        Some("parent-thread:turn-3")
    );

    let everywhere = h
        .service
        .scorecard_steers(
            caller("org", "owner", "steers-all"),
            chat_a.clone(),
            ScorecardSteerAsk {
                place: ScorecardSteerPlace::Everywhere,
                kind: None,
                days: None,
                is_unsent_only: false,
                origin: None,
            },
            2,
        )
        .await
        .unwrap();
    assert_eq!(everywhere.items.len(), 2);
    assert_eq!(everywhere.more.as_ref().unwrap().left, 3);

    let grant_chat_ok = h
        .service
        .scorecard_steers(
            grant_reader_caller("guest", "g-chat"),
            chat_a.clone(),
            ScorecardSteerAsk {
                place: ScorecardSteerPlace::Chat,
                kind: None,
                days: None,
                is_unsent_only: false,
                origin: None,
            },
            10,
        )
        .await;
    assert!(grant_chat_ok.is_ok());

    let grant_proj_denied = h
        .service
        .scorecard_steers(
            grant_reader_caller("guest", "g-proj"),
            chat_a.clone(),
            ScorecardSteerAsk {
                place: ScorecardSteerPlace::Project,
                kind: None,
                days: None,
                is_unsent_only: false,
                origin: None,
            },
            10,
        )
        .await;
    assert!(matches!(
        grant_proj_denied,
        Err(ConversationError::CapabilitiesRefused { .. })
    ));

    let grant_send_denied = h
        .service
        .scorecard_send_steers(
            grant_reader_caller("guest", "g-send"),
            chat_a.clone(),
            ScorecardSteerSend {
                request_id: "req-g".into(),
                steer_ids: vec!["st-person".into()],
                prompt: "Review".into(),
                agent_id: "claude".into(),
                place: ScorecardSteerPlace::Chat,
            },
        )
        .await;
    assert!(matches!(
        grant_send_denied,
        Err(ConversationError::CapabilitiesRefused { .. })
    ));

    let marked = h
        .service
        .mark_steers_evaluated(
            caller("org", "owner", "eval-1"),
            None,
            vec!["st-person".into(), "st-workflow".into()],
        )
        .await
        .unwrap();
    assert_eq!(marked, 2);
    let loaded = h
        .store
        .get_steers_by_ids("org", &["st-person".into(), "st-agent".into()])
        .unwrap();
    assert!(loaded
        .iter()
        .find(|s| s.steer_id == "st-person")
        .unwrap()
        .evaluated_at_ms
        .is_some());
    assert!(loaded
        .iter()
        .find(|s| s.steer_id == "st-agent")
        .unwrap()
        .evaluated_at_ms
        .is_none());
}

#[tokio::test]
async fn send_steers_is_idempotent_on_request_id() {
    let h = harness(None);
    let source_chat = make_chat(&h, 31, "owner").await;

    h.store
        .upsert_steer(&StoredSteer {
            steer_id: "st-send-1".into(),
            org_id: "org".into(),
            project_id: "default".into(),
            owner_id: "owner".into(),
            conversation_id: source_chat.to_string(),
            chat_title: "Source session".into(),
            turn_id: "t1".into(),
            turn_number: 1,
            kind: SteerKind::Steered,
            origin_kind: "person".into(),
            origin_detail: Some("computer".into()),
            words: Some("Never bypass Cedar".into()),
            before_text: "Writing manual owner check".into(),
            target_text: Some("src/access.rs".into()),
            after_text: Some("Switched to CedarScorecardPolicy".into()),
            at_ms: 20_000,
            sent_at_ms: None,
            evaluated_at_ms: None,
        })
        .unwrap();

    let send = ScorecardSteerSend {
        request_id: "idem-req-42".into(),
        steer_ids: vec!["st-send-1".into()],
        prompt: "Distill durable project rules from these steers".into(),
        agent_id: "claude".into(),
        place: ScorecardSteerPlace::Chat,
    };

    let started_first = h
        .service
        .scorecard_send_steers(
            caller("org", "owner", "send-1"),
            source_chat.clone(),
            send.clone(),
        )
        .await
        .unwrap();

    let started_second = h
        .service
        .scorecard_send_steers(caller("org", "owner", "send-2"), source_chat.clone(), send)
        .await
        .unwrap();

    assert_eq!(started_first, started_second);
    let started_id = ConversationId::new(&started_first).unwrap();
    let created = ConversationRepository::load(h.store.as_ref(), &started_id)
        .await
        .unwrap();
    assert!(created.is_some());

    let updated = h
        .store
        .get_steers_by_ids("org", &["st-send-1".into()])
        .unwrap();
    assert!(updated[0].sent_at_ms.is_some());

    let unsent = h
        .service
        .scorecard_steers(
            caller("org", "owner", "unsent-check"),
            source_chat,
            ScorecardSteerAsk {
                place: ScorecardSteerPlace::Chat,
                kind: None,
                days: None,
                is_unsent_only: true,
                origin: None,
            },
            10,
        )
        .await
        .unwrap();
    assert!(unsent.items.is_empty());
}

#[tokio::test]
async fn non_command_failures_stay_out_of_failing_and_stuck_requires_live_turn() {
    let h = harness(None);
    let chat_id = make_chat(&h, 41, "owner").await;

    let inv_settled = make_invocation(
        "t-settled",
        "Try fixing failing tests",
        vec![],
        1_000,
        1_100,
        9_000,
        false,
        vec![
            tool_event(
                "t-settled",
                "cmd-1",
                ToolKind::Execute,
                ToolStatus::Failed,
                "bash",
                r#"{"command":"cargo test"}"#,
                Some(ToolOutcomeClass::NonZeroExit { code: 1 }),
                2_000,
            ),
            tool_event(
                "t-settled",
                "cmd-2",
                ToolKind::Execute,
                ToolStatus::Failed,
                "bash",
                r#"{"command":"cargo test"}"#,
                Some(ToolOutcomeClass::NonZeroExit { code: 1 }),
                3_000,
            ),
            tool_event(
                "t-settled",
                "read-fail",
                ToolKind::Read,
                ToolStatus::Failed,
                "read",
                r#"{"path":"missing.rs"}"#,
                Some(ToolOutcomeClass::ProviderToolError),
                3_500,
            ),
            tool_event(
                "t-settled",
                "edit-fail",
                ToolKind::Edit,
                ToolStatus::Failed,
                "write",
                r#"{"path":"readonly.rs"}"#,
                Some(ToolOutcomeClass::ProviderToolError),
                3_800,
            ),
            tool_event(
                "t-settled",
                "cmd-3",
                ToolKind::Execute,
                ToolStatus::Failed,
                "bash",
                r#"{"command":"cargo test"}"#,
                Some(ToolOutcomeClass::NonZeroExit { code: 1 }),
                4_500,
            ),
            tool_event(
                "t-settled",
                "read-ok",
                ToolKind::Read,
                ToolStatus::Completed,
                "read",
                r#"{"path":"src/lib.rs"}"#,
                Some(ToolOutcomeClass::Ok),
                5_000,
            ),
            tool_event(
                "t-settled",
                "policy-refused",
                ToolKind::Execute,
                ToolStatus::Failed,
                "bash",
                r#"{"command":"curl https://blocked.example"}"#,
                Some(ToolOutcomeClass::DeniedByPolicy),
                5_500,
            ),
        ],
        None,
    );

    let snap_settled = build_snapshot(&chat_id, vec![inv_settled.clone()]);
    h.snapshots
        .lock()
        .unwrap()
        .insert(chat_id.to_string(), snap_settled.clone());

    let sections = h
        .service
        .scorecard_tools(
            caller("org", "owner", "tools-check"),
            chat_id.clone(),
            ScorecardToolAsk {
                find: String::new(),
                show: ScorecardToolShow::Everything,
            },
            20,
        )
        .await
        .unwrap();

    let failing_sec = sections
        .iter()
        .find(|s| s.id == ScorecardToolSectionId::Failing)
        .unwrap();
    for g in &failing_sec.groups.items {
        assert_eq!(g.kind, crate::application::ScorecardToolGroupKind::Command);
        assert!(g.is_failing);
    }
    let edit_sec = sections
        .iter()
        .find(|s| s.id == ScorecardToolSectionId::Edit)
        .unwrap();
    assert_eq!(edit_sec.groups.items.len(), 1);
    assert!(!edit_sec.groups.items[0].is_failing);
    assert_eq!(edit_sec.groups.items[0].failures, 1);

    let look_sec = sections
        .iter()
        .find(|s| s.id == ScorecardToolSectionId::Look)
        .unwrap();
    let failed_read = look_sec
        .groups
        .items
        .iter()
        .find(|g| g.target == "missing.rs")
        .unwrap();
    assert!(!failed_read.is_failing);
    assert_eq!(failed_read.failures, 1);

    let ov_settled = h
        .service
        .scorecard_overview(caller("org", "owner", "ov-settled"), chat_id.clone())
        .await
        .unwrap();
    assert!(matches!(
        ov_settled.standing,
        ScorecardStanding::Ready {
            still_failing: Some(_),
            ..
        }
    ));

    let mut inv_live = inv_settled.clone();
    inv_live.result = None;
    inv_live.scheduling.pop();
    inv_live.events.push(tool_event(
        "t-settled",
        "cmd-4-running",
        ToolKind::Execute,
        ToolStatus::Running,
        "bash",
        r#"{"command":"cargo test"}"#,
        None,
        6_000,
    ));
    let snap_live = build_snapshot(&chat_id, vec![inv_live]);
    let live_facts = nessa_chat_ports::scorecard::extract_session_tool_facts(
        Some(&snap_live),
        &std::collections::HashSet::from(["t-settled".to_owned()]),
    );
    assert_eq!(live_facts.trailing_fail_streak, 3);
    let live_groups = nessa_chat_ports::scorecard::groups_of(&live_facts.calls);
    let cargo_group = live_groups
        .iter()
        .find(|g| g.target == "cargo test")
        .unwrap();
    assert!(cargo_group.is_failing);
    assert_eq!(cargo_group.latest.end, ScorecardToolRunEnd::Running);

    let inv_cancelled = make_invocation(
        "t-cancelled",
        "Stopped after failures",
        vec![],
        10_000,
        10_100,
        12_000,
        true,
        inv_settled
            .events
            .iter()
            .take(5)
            .map(|e| {
                ExecutionEvent::new(ExecutionId::new("t-cancelled").unwrap(), e.update().clone())
                    .with_observed_at_ms(e.observed_at_ms().unwrap_or(11_000))
            })
            .collect(),
        None,
    );
    h.snapshots.lock().unwrap().insert(
        chat_id.to_string(),
        build_snapshot(&chat_id, vec![inv_cancelled]),
    );
    let ov_stopped = h
        .service
        .scorecard_overview(caller("org", "owner", "ov-stopped"), chat_id)
        .await
        .unwrap();
    assert_eq!(ov_stopped.standing, ScorecardStanding::Stopped);
}

#[tokio::test]
async fn send_steers_skips_gone_ids_refuses_when_none_remain_and_is_place_invariant_on_request_id()
{
    let h = harness(None);
    let source_chat = make_chat(&h, 42, "owner").await;

    h.store
        .upsert_steer(&StoredSteer {
            steer_id: "st-keep".into(),
            org_id: "org".into(),
            project_id: "default".into(),
            owner_id: "owner".into(),
            conversation_id: source_chat.to_string(),
            chat_title: "Source".into(),
            turn_id: "t1".into(),
            turn_number: 1,
            kind: SteerKind::Steered,
            origin_kind: "person".into(),
            origin_detail: None,
            words: Some("Keep domain pure".into()),
            before_text: "Editing".into(),
            target_text: None,
            after_text: None,
            at_ms: 30_000,
            sent_at_ms: None,
            evaluated_at_ms: None,
        })
        .unwrap();

    let empty_err = h
        .service
        .scorecard_send_steers(
            caller("org", "owner", "send-gone-only"),
            source_chat.clone(),
            ScorecardSteerSend {
                request_id: "req-retryable".into(),
                steer_ids: vec!["st-vanished".into()],
                prompt: "Review".into(),
                agent_id: "claude".into(),
                place: ScorecardSteerPlace::Chat,
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(empty_err, ConversationError::InvalidInput));

    let (first, concurrent_second) = tokio::join!(
        h.service.scorecard_send_steers(
            caller("org", "owner", "send-partial-1"),
            source_chat.clone(),
            ScorecardSteerSend {
                request_id: "req-retryable".into(),
                steer_ids: vec!["st-vanished".into(), "st-keep".into()],
                prompt: "Review".into(),
                agent_id: "claude".into(),
                place: ScorecardSteerPlace::Chat,
            },
        ),
        h.service.scorecard_send_steers(
            caller("org", "owner", "send-partial-2"),
            source_chat.clone(),
            ScorecardSteerSend {
                request_id: "req-retryable".into(),
                steer_ids: vec!["st-keep".into()],
                prompt: "Review".into(),
                agent_id: "claude".into(),
                place: ScorecardSteerPlace::Everywhere,
            },
        ),
    );
    let started_a = first.unwrap();
    let started_b = concurrent_second.unwrap();
    assert_eq!(started_a, started_b);

    let different_place = h
        .service
        .scorecard_send_steers(
            caller("org", "owner", "send-diff-place"),
            source_chat,
            ScorecardSteerSend {
                request_id: "req-retryable".into(),
                steer_ids: vec!["st-keep".into()],
                prompt: "Review".into(),
                agent_id: "claude".into(),
                place: ScorecardSteerPlace::Project,
            },
        )
        .await
        .unwrap();
    assert_eq!(started_a, different_place);

    let loaded = h
        .store
        .get_steers_by_ids("org", &["st-keep".into()])
        .unwrap();
    assert!(loaded[0].sent_at_ms.is_some());
}

#[tokio::test]
async fn mark_steers_evaluated_enforces_cedar_and_blocks_cross_owner_mutation() {
    let h = harness(None);
    let owner_chat = make_chat(&h, 43, "owner").await;

    let channel_id = ChannelId::from_random([7; 10]);
    let proj_id = channel_id.as_str().to_owned();
    let channel = Channel::new(
        channel_id.clone(),
        Owner::person(org(), person("owner")),
        ChannelParts {
            name: ChannelName::new("Owner Project").unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(h._dir.path().to_path_buf()).unwrap(),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("test").unwrap(),
                mode: ConversationApprovalMode::Ask,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        "req-ch-owner".into(),
        h.now_ms,
    )
    .unwrap();
    crate::application::ChannelStore::create(h.channels.as_ref(), channel)
        .await
        .unwrap();

    for (id, pid) in [
        ("st-owner-def", "default"),
        ("st-owner-proj", proj_id.as_str()),
    ] {
        h.store
            .upsert_steer(&StoredSteer {
                steer_id: id.into(),
                org_id: "org".into(),
                project_id: pid.into(),
                owner_id: "owner".into(),
                conversation_id: owner_chat.to_string(),
                chat_title: "Owner chat".into(),
                turn_id: "t1".into(),
                turn_number: 1,
                kind: SteerKind::Steered,
                origin_kind: "person".into(),
                origin_detail: None,
                words: Some("Private steer".into()),
                before_text: "Working".into(),
                target_text: None,
                after_text: None,
                at_ms: 40_000,
                sent_at_ms: None,
                evaluated_at_ms: None,
            })
            .unwrap();
    }

    let bob_default = h
        .service
        .mark_steers_evaluated(
            caller("org", "bob", "bob-eval-def"),
            Some("default".into()),
            vec!["st-owner-def".into()],
        )
        .await
        .unwrap();
    assert_eq!(bob_default, 0);

    let bob_none = h
        .service
        .mark_steers_evaluated(
            caller("org", "bob", "bob-eval-none"),
            None,
            vec!["st-owner-def".into(), "st-owner-proj".into()],
        )
        .await
        .unwrap();
    assert_eq!(bob_none, 0);

    let bob_proj = h
        .service
        .mark_steers_evaluated(
            caller("org", "bob", "bob-eval-proj"),
            Some(proj_id.clone()),
            vec!["st-owner-proj".into()],
        )
        .await;
    assert!(matches!(
        bob_proj,
        Err(ConversationError::CapabilitiesRefused { .. })
    ));

    let grant_denied = h
        .service
        .mark_steers_evaluated(
            grant_reader_caller("owner", "grant-eval"),
            None,
            vec!["st-owner-def".into()],
        )
        .await;
    assert!(matches!(
        grant_denied,
        Err(ConversationError::CapabilitiesRefused { .. })
    ));

    let after_bob = h
        .store
        .get_steers_by_ids("org", &["st-owner-def".into(), "st-owner-proj".into()])
        .unwrap();
    assert!(after_bob.iter().all(|s| s.evaluated_at_ms.is_none()));

    let owner_proj = h
        .service
        .mark_steers_evaluated(
            caller("org", "owner", "owner-eval-proj"),
            Some(proj_id),
            vec!["st-owner-proj".into()],
        )
        .await
        .unwrap();
    assert_eq!(owner_proj, 1);

    let after_owner = h
        .store
        .get_steers_by_ids("org", &["st-owner-def".into(), "st-owner-proj".into()])
        .unwrap();
    assert!(after_owner
        .iter()
        .find(|s| s.steer_id == "st-owner-proj")
        .unwrap()
        .evaluated_at_ms
        .is_some());
    assert!(after_owner
        .iter()
        .find(|s| s.steer_id == "st-owner-def")
        .unwrap()
        .evaluated_at_ms
        .is_none());
}

#[tokio::test]
async fn shared_execution_ids_across_conversations_keep_steers_and_rule_uses_isolated() {
    let h = harness(None);
    let alice_chat = make_chat(&h, 91, "alice").await;
    let bob_chat = make_chat(&h, 92, "bob").await;

    ConversationSummaries::record(
        h.store.as_ref(),
        &alice_chat,
        ConversationSummary::after_message(None, "Alice Secret", None, 900),
        "default",
        Some("alice"),
    )
    .await
    .unwrap();
    ConversationSummaries::record(
        h.store.as_ref(),
        &bob_chat,
        ConversationSummary::after_message(None, "Bob Chat", None, 900),
        "default",
        Some("bob"),
    )
    .await
    .unwrap();

    let rule = ProjectRuleContext::new("r-iso", 1, "Isolate per conversation").unwrap();
    for (chat, who, secret_words, reply_text) in [
        (
            &alice_chat,
            "alice",
            "Alice private steer",
            "Alice done.\n[nessa-rules: r-iso@1]",
        ),
        (
            &bob_chat,
            "bob",
            "Bob steer",
            "Bob done.\n[nessa-rules: r-iso@1]",
        ),
    ] {
        h.service
            .record_turn_stopped(chat, "shared-exec-1", &caller("org", who, "stop-1"), None)
            .await;
        h.service
            .record_mid_turn_steer(
                chat,
                "shared-mid-1",
                secret_words,
                (SteerOriginKind::Person, None),
                None,
            )
            .await;
        let settled_inv = make_invocation(
            "shared-exec-1",
            "Run task",
            vec![rule.clone()],
            1_000,
            1_100,
            2_000,
            false,
            vec![ExecutionEvent::new(
                ExecutionId::new("shared-exec-1").unwrap(),
                ExecutionUpdate::Message(MessageChunk::text(reply_text)),
            )],
            None,
        );
        let mut mid_inv = make_invocation(
            "shared-mid-1",
            secret_words,
            vec![],
            1_500,
            1_500,
            1_500,
            false,
            vec![],
            None,
        );
        mid_inv.scheduling.push(InvocationSchedulingEvent {
            kind: InvocationKind::Queued,
            target: Some(ExecutionId::new("shared-exec-1").unwrap()),
            before: Some(InvocationStage::Queued),
            stage: InvocationStage::Injected,
            cause: SchedulingCause::Submitted,
            actor: None,
            steering_failure: None,
            at_ms: Some(1_550),
        });
        let snap = build_snapshot(chat, vec![settled_inv, mid_inv]);
        h.service
            .record_settled_turn_scorecard_effects(chat, &snap, "shared-exec-1")
            .await;
    }

    let alice_steers = h
        .service
        .scorecard_steers(
            caller("org", "alice", "read-alice"),
            alice_chat.clone(),
            ScorecardSteerAsk {
                place: ScorecardSteerPlace::Everywhere,
                kind: None,
                days: None,
                is_unsent_only: false,
                origin: None,
            },
            20,
        )
        .await
        .unwrap();
    let bob_steers = h
        .service
        .scorecard_steers(
            caller("org", "bob", "read-bob"),
            bob_chat.clone(),
            ScorecardSteerAsk {
                place: ScorecardSteerPlace::Everywhere,
                kind: None,
                days: None,
                is_unsent_only: false,
                origin: None,
            },
            20,
        )
        .await
        .unwrap();

    assert_eq!(alice_steers.items.len(), 2);
    assert!(alice_steers
        .items
        .iter()
        .all(|s| s.chat_title == "Alice Secret"));
    assert!(alice_steers
        .items
        .iter()
        .any(|s| s.words.as_deref() == Some("Alice private steer")
            && s.after.as_deref() == Some("Alice done.")));

    assert_eq!(bob_steers.items.len(), 2);
    assert!(bob_steers.items.iter().all(|s| s.chat_title == "Bob Chat"));
    assert!(bob_steers
        .items
        .iter()
        .all(|s| s.words.as_deref() != Some("Alice private steer")
            && s.after.as_deref() != Some("Alice done.")));

    let alice_uses = h
        .store
        .list_conversation_rule_uses("org", &alice_chat.to_string())
        .unwrap();
    let bob_uses = h
        .store
        .list_conversation_rule_uses("org", &bob_chat.to_string())
        .unwrap();
    assert_eq!(alice_uses.len(), 1);
    assert_eq!(alice_uses[0].note, "Alice done.");
    assert_eq!(bob_uses.len(), 1);
    assert_eq!(bob_uses[0].note, "Bob done.");
}

#[tokio::test]
async fn completed_status_with_classified_failure_and_unchanged_diff_context_report_exact_failures_and_changes(
) {
    let h = harness(None);
    let chat_id = make_chat(&h, 93, "owner").await;

    let old_thousand: String = (0..1_000).map(|i| format!("line {i}\n")).collect();
    let new_thousand: String = (0..1_000)
        .map(|i| {
            if i == 500 {
                "line 500 changed\n".to_owned()
            } else {
                format!("line {i}\n")
            }
        })
        .collect();
    let edit_single = ToolCallUpdate::new(
        ToolCallId::new("edit-1000").unwrap(),
        Some("edit".to_owned()),
        Some(ToolKind::Edit),
        Some(ToolStatus::Completed),
        None,
        Some(vec![ToolContent::diff(
            FilePath::new("src/big.rs").unwrap(),
            Some(old_thousand),
            new_thousand,
        )]),
    )
    .with_tool_name("edit")
    .with_outcome_class(ToolOutcomeClass::Ok);

    let old_multi: String = (0..50).map(|i| format!("row {i}\n")).collect();
    let new_multi: String = (0..50)
        .map(|i| match i {
            10 => "row 10 edited\n".to_owned(),
            40 => "row 40 edited\n".to_owned(),
            _ => format!("row {i}\n"),
        })
        .collect();
    let edit_multi = ToolCallUpdate::new(
        ToolCallId::new("edit-multi").unwrap(),
        Some("edit".to_owned()),
        Some(ToolKind::Edit),
        Some(ToolStatus::Completed),
        None,
        Some(vec![ToolContent::diff(
            FilePath::new("src/multi.rs").unwrap(),
            Some(old_multi),
            new_multi,
        )]),
    )
    .with_tool_name("edit")
    .with_outcome_class(ToolOutcomeClass::Ok);

    let edit_denied = ToolCallUpdate::new(
        ToolCallId::new("edit-denied").unwrap(),
        Some("edit".to_owned()),
        Some(ToolKind::Edit),
        Some(ToolStatus::Failed),
        None,
        Some(vec![ToolContent::diff(
            FilePath::new("src/denied.rs").unwrap(),
            Some("before\n".to_owned()),
            "after_1\nafter_2\nafter_3\n",
        )]),
    )
    .with_tool_name("edit")
    .with_outcome_class(ToolOutcomeClass::DeniedByPerson);

    let inv = make_invocation(
        "t-codex-fixes",
        "Edit and run tests",
        vec![],
        1_000,
        1_100,
        5_000,
        false,
        vec![
            ExecutionEvent::new(
                ExecutionId::new("t-codex-fixes").unwrap(),
                ExecutionUpdate::Tool(edit_single),
            )
            .with_observed_at_ms(1_500),
            ExecutionEvent::new(
                ExecutionId::new("t-codex-fixes").unwrap(),
                ExecutionUpdate::Tool(edit_multi),
            )
            .with_observed_at_ms(2_000),
            ExecutionEvent::new(
                ExecutionId::new("t-codex-fixes").unwrap(),
                ExecutionUpdate::Tool(edit_denied),
            )
            .with_observed_at_ms(2_500),
            tool_event(
                "t-codex-fixes",
                "cmd-completed-nonzero-1",
                ToolKind::Execute,
                ToolStatus::Completed,
                "bash",
                r#"{"command":"cargo test"}"#,
                Some(ToolOutcomeClass::NonZeroExit { code: 101 }),
                3_000,
            ),
            tool_event(
                "t-codex-fixes",
                "cmd-completed-nonzero-2",
                ToolKind::Execute,
                ToolStatus::Completed,
                "bash",
                r#"{"command":"cargo test"}"#,
                Some(ToolOutcomeClass::TimedOut),
                4_000,
            ),
            tool_event(
                "t-codex-fixes",
                "cmd-completed-nonzero-3",
                ToolKind::Execute,
                ToolStatus::Completed,
                "bash",
                r#"{"command":"cargo test"}"#,
                Some(ToolOutcomeClass::NonZeroExit { code: 1 }),
                4_500,
            ),
        ],
        None,
    );

    let snap = build_snapshot(&chat_id, vec![inv]);
    let live_facts = nessa_chat_ports::scorecard::extract_session_tool_facts(
        Some(&snap),
        &std::collections::HashSet::new(),
    );
    assert_eq!(live_facts.trailing_fail_streak, 3);
    assert_eq!(live_facts.diff_totals, Some((3, 3)));

    h.snapshots
        .lock()
        .unwrap()
        .insert(chat_id.to_string(), snap);

    let ov = h
        .service
        .scorecard_overview(caller("org", "owner", "ov-codex"), chat_id.clone())
        .await
        .unwrap();
    assert_eq!(
        ov.changes,
        Some(crate::application::ScorecardChanges {
            additions: 3,
            deletions: 3,
        })
    );
    assert_eq!(
        ov.tests,
        Some(ScorecardTestsStand::Ran {
            state: ScorecardTestsState::Failing,
            command: "cargo test".into(),
        })
    );
    assert_eq!(
        ov.standing,
        ScorecardStanding::Ready {
            is_pushed: Some(false),
            still_failing: Some("cargo test".into()),
        }
    );

    let sections = h
        .service
        .scorecard_tools(
            caller("org", "owner", "tools-codex"),
            chat_id,
            ScorecardToolAsk {
                find: String::new(),
                show: ScorecardToolShow::Everything,
            },
            20,
        )
        .await
        .unwrap();
    let failing = sections
        .iter()
        .find(|s| s.id == ScorecardToolSectionId::Failing)
        .expect("Failing section includes Completed+NonZeroExit command");
    assert_eq!(failing.groups.items.len(), 1);
    assert_eq!(failing.groups.items[0].failures, 3);
    assert_eq!(
        failing.groups.items[0].latest.end,
        ScorecardToolRunEnd::Failed {
            why: Some(ScorecardToolFailure::ExitCode),
        }
    );
}

#[tokio::test]
async fn cancelled_and_deadline_permission_reviews_preserve_elapsed_human_wait() {
    use nessa_agent_domain::agent_execution::{
        permissions::{
            PermissionCancellationReason, PermissionDecision, PermissionEffect, PermissionId,
            PermissionOfferPolicy, PermissionOption, PermissionOptionId, PermissionOptions,
            PermissionReviewDeadline, PermissionScope, PermissionToolClass,
        },
        tools::ToolObservation,
    };
    use nessa_agent_ports::agent_execution::{
        executions::ExecutionController, permissions::CancellationOrigin, tools::ToolReviewInput,
    };

    let h = harness(None);
    let chat_id = make_chat(&h, 98, "owner").await;

    let exec = ExecutionId::new("t-cancel-wait").unwrap();
    let perm_cancel_id = PermissionId::new("perm-cancel-1").unwrap();
    let perm_deadline_id = PermissionId::new("perm-deadline-1").unwrap();
    let input = ToolReviewInput {
        name: "bash".into(),
        arguments_json: "{}".into(),
    };
    let options = PermissionOptions::new(
        vec![PermissionOption::new(
            PermissionOptionId::new("allow").unwrap(),
            "Allow once",
            PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request()),
        )
        .unwrap()],
        &PermissionOfferPolicy::once_only(),
    )
    .unwrap();
    let deadline = PermissionReviewDeadline::new(
        PermissionToolClass::Other,
        std::time::Duration::from_secs(30),
        PermissionEffect::Deny,
        "review timed out",
    )
    .unwrap();
    let obs_cancel = ToolObservation::default().with_update(
        ToolCallUpdate::new(
            ToolCallId::new("tool-cancel-1").unwrap(),
            Some("rm -rf build".into()),
            Some(ToolKind::Execute),
            Some(ToolStatus::Running),
            None,
            None,
        )
        .with_tool_name("bash"),
    );
    let obs_deadline = ToolObservation::default().with_update(
        ToolCallUpdate::new(
            ToolCallId::new("tool-deadline-1").unwrap(),
            Some("deploy prod".into()),
            Some(ToolKind::Execute),
            Some(ToolStatus::Running),
            None,
            None,
        )
        .with_tool_name("deploy"),
    );

    let mut ctrl = ExecutionController::new(ExecutionSessionId::new("sess-cancel-wait").unwrap());
    ctrl.begin_execution(exec.clone()).unwrap();
    ctrl.request_permission(
        &exec,
        perm_cancel_id.clone(),
        ToolCallUpdate::new(
            ToolCallId::new("tool-cancel-1").unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        input.clone(),
        options.clone(),
        None,
    )
    .unwrap();
    let cancelled = ctrl
        .cancel_permission(
            &exec,
            &perm_cancel_id,
            PermissionCancellationReason::provider_withdrawal(),
            CancellationOrigin::Provider,
        )
        .unwrap()
        .unwrap();

    let inv = make_invocation(
        "t-cancel-wait",
        "Run build and deploy",
        vec![],
        1_000,
        1_100,
        6_000,
        true,
        vec![
            ExecutionEvent::new(
                exec.clone(),
                ExecutionUpdate::PermissionRequested {
                    id: perm_cancel_id,
                    tool_id: ToolCallId::new("tool-cancel-1").unwrap(),
                    observation: obs_cancel,
                    input: input.clone(),
                    options: options.clone(),
                    deadline: None,
                },
            )
            .with_observed_at_ms(1_200),
            ExecutionEvent::new(
                exec.clone(),
                ExecutionUpdate::PermissionCancelled(cancelled),
            )
            .with_observed_at_ms(2_700),
            ExecutionEvent::new(
                exec.clone(),
                ExecutionUpdate::PermissionRequested {
                    id: perm_deadline_id.clone(),
                    tool_id: ToolCallId::new("tool-deadline-1").unwrap(),
                    observation: obs_deadline,
                    input,
                    options,
                    deadline: Some(deadline.clone().promise(33_000).unwrap()),
                },
            )
            .with_observed_at_ms(3_000),
            ExecutionEvent::new(
                exec,
                ExecutionUpdate::DeadlineAnswered {
                    id: perm_deadline_id,
                    effect: PermissionEffect::Deny,
                    reason: deadline.recorded_reason(),
                },
            )
            .with_observed_at_ms(3_900),
        ],
        None,
    );

    h.snapshots
        .lock()
        .unwrap()
        .insert(chat_id.to_string(), build_snapshot(&chat_id, vec![inv]));

    let ov = h
        .service
        .scorecard_overview(caller("org", "owner", "ov-cancel-wait"), chat_id)
        .await
        .unwrap();
    let spent = ov.time.expect("time present");
    assert_eq!(spent.total_ms, 5_000);
    assert_eq!(spent.waited_on_you_ms, 2_400);
    assert_eq!(
        spent.longest_wait,
        Some(crate::application::ScorecardLongestWait {
            ms: 1_500,
            on: "bash".into(),
        })
    );

    let cost_chat = make_chat(&h, 99, "owner").await;
    let c1 = make_invocation(
        "c-1",
        "Turn 1",
        vec![],
        1_000,
        1_100,
        2_000,
        false,
        vec![],
        Some("0.10"),
    );
    let c2 = make_invocation(
        "c-2",
        "Turn 2 cumulative in same provider session",
        vec![],
        3_000,
        3_100,
        4_000,
        false,
        vec![],
        Some("0.25"),
    );
    h.snapshots.lock().unwrap().insert(
        cost_chat.to_string(),
        build_snapshot(&cost_chat, vec![c1.clone(), c2.clone()]),
    );
    let cost_ov = h
        .service
        .scorecard_overview(caller("org", "owner", "ov-cum-cost-1"), cost_chat.clone())
        .await
        .unwrap();
    assert_eq!(cost_ov.cost_micros, Some(250_000));

    let c3_after_restart = make_invocation(
        "c-3",
        "Turn 3 after provider restart resets cumulative counter",
        vec![],
        5_000,
        5_100,
        6_000,
        false,
        vec![],
        Some("0.08"),
    );
    h.snapshots.lock().unwrap().insert(
        cost_chat.to_string(),
        build_snapshot(&cost_chat, vec![c1, c2, c3_after_restart]),
    );
    let cost_after_reset = h
        .service
        .scorecard_overview(caller("org", "owner", "ov-cum-cost-2"), cost_chat)
        .await
        .unwrap();
    assert_eq!(cost_after_reset.cost_micros, Some(330_000));
}
