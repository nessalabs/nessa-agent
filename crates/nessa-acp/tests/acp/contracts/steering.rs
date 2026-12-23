use super::support::*;
use nessa_agent_engine::agent_execution::providers::{
    OperationCapabilities, PermissionDeferralCapability, PermissionDenialCapability,
};

fn assert_capabilities(actual: OperationCapabilities, native_steering: bool, session_resume: bool) {
    assert!(actual.negotiated());
    assert_eq!(actual.native_steering(), native_steering);
    assert_eq!(actual.session_resume(), session_resume);
    assert!(!actual.image_input());
    assert_eq!(
        actual.permission_denial(),
        PermissionDenialCapability::SupportedForOfferedPermissionReviews
    );
    // Negotiated Claude cannot defer. That is the provider's gap, not a
    // capability Nessa has not built yet.
    assert_eq!(
        actual.permission_deferral(),
        PermissionDeferralCapability::Unsupported
    );
}

async fn steering_session(mode: &str) -> (TempDir, OpenedProviderSession) {
    let (root, mut config, model) = test_acp_configuration(mode, 32);
    config.execution_timeout = None;
    let provider = AcpBinding::<Claude>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        Arc::new(RecordingAudit::default()),
    )
    .unwrap();
    (
        root,
        provider
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .unwrap(),
    )
}

#[tokio::test]
async fn steering_injects_into_the_target_and_keeps_output_with_its_invocation() {
    let _slot = process_test_slot().await;
    let (root, mut opened) = steering_session("steering-injected").await;
    let active = start(&opened, "first").await;
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Message(MessageChunk::text("running:first"))
    );
    assert_eq!(
        opened
            .session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("adjust course"),
                &opened.session.capabilities(),
                &|| {}
            )
            .await
            .map_err(|failure| failure.into_error())
            .unwrap(),
        SteeringOutcome::Injected
    );
    let event = opened
        .events
        .next()
        .await
        .map_err(|failure| failure.into_error())
        .unwrap()
        .unwrap();
    assert_eq!(event.execution_id().as_str(), "first");
    assert_eq!(
        event.update(),
        &ExecutionUpdate::Message(MessageChunk::text("steered:adjust course"))
    );
    assert_eq!(active.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    let observed: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.path().join("steering-observed")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        observed,
        serde_json::json!([{"type":"text","text":"adjust course"}])
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn idle_race_returns_prompt_required_without_a_detached_invocation() {
    let _slot = process_test_slot().await;
    let (root, mut opened) = steering_session("steering-required").await;
    let active = start(&opened, "first").await;
    next(&mut opened).await;
    assert_eq!(
        opened
            .session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("later"),
                &opened.session.capabilities(),
                &|| {}
            )
            .await
            .map_err(|failure| failure.into_error())
            .unwrap(),
        SteeringOutcome::PromptRequired
    );
    assert_eq!(active.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.path().join("saved-session")).unwrap())
            .unwrap();
    assert_eq!(saved["history"], serde_json::json!(["first"]));
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
}

#[tokio::test]
async fn stale_target_and_unsupported_steering_never_send_the_message() {
    let _slot = process_test_slot().await;
    for mode in ["steering-injected", "steering-unsupported"] {
        let (root, mut opened) = steering_session(mode).await;
        let active = start(&opened, "newer").await;
        next(&mut opened).await;
        let result = opened
            .session
            .steer(
                ExecutionId::new("old").unwrap(),
                prompt("must not arrive"),
                &opened.session.capabilities(),
                &|| {},
            )
            .await
            .map_err(|failure| (failure.stage(), failure.into_error()));
        if mode == "steering-unsupported" {
            assert!(matches!(
                result,
                Err((
                    ProviderOperationStage::BeforeEffect,
                    AgentError::Unsupported(_)
                ))
            ));
        } else {
            assert_eq!(result.unwrap(), SteeringOutcome::PromptRequired);
        }
        assert!(!root.path().join("steering-observed").exists());
        let mut invalid = prompt("invalid");
        invalid.estimated_input_tokens = u64::MAX;
        assert!(matches!(
            opened
                .session
                .steer(
                    ExecutionId::new("newer").unwrap(),
                    invalid,
                    &opened.session.capabilities(),
                    &|| {}
                )
                .await
                .map_err(|failure| (failure.stage(), failure.into_error())),
            Err((
                ProviderOperationStage::BeforeEffect,
                AgentError::InvalidInput(_)
            ))
        ));
        assert!(!root.path().join("steering-observed").exists());
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        assert_eq!(active.await.unwrap().unwrap(), ExecutionOutcome::Cancelled);
    }
}

#[tokio::test]
async fn ambiguous_steering_errors_are_terminal_and_never_replayed() {
    let _slot = process_test_slot().await;
    for mode in [
        "steering-malformed",
        "steering-wrong-id",
        "steering-error",
        "steering-transport",
    ] {
        let (root, mut opened) = steering_session(mode).await;
        let active = start(&opened, "first").await;
        next(&mut opened).await;
        let result = timeout(
            Duration::from_secs(5),
            opened.session.steer(
                ExecutionId::new("first").unwrap(),
                prompt("ambiguous"),
                &opened.session.capabilities(),
                &|| {},
            ),
        )
        .await
        .unwrap()
        .map_err(|failure| failure.into_error());
        assert_eq!(result, Err(AgentError::SteeringUnconfirmed), "{mode}");
        assert!(active.await.unwrap().is_err());
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(root.path().join("steering-count")).unwrap(),
            "1"
        );
        assert_gone(&root, "pid");
    }
}

#[tokio::test]
async fn pending_steering_blocks_new_prompts_and_close_settles_the_reply() {
    let _slot = process_test_slot().await;
    let (root, mut opened) = steering_session("steering-stall").await;
    let active = start(&opened, "first").await;
    next(&mut opened).await;
    let session = opened.session.clone();
    let steering = tokio::spawn(async move {
        session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("pending"),
                &session.capabilities(),
                &|| {},
            )
            .await
            .map_err(|failure| failure.into_error())
    });
    wait_for_file(&root, "steering-observed").await;
    assert_eq!(
        opened
            .session
            .execute(prompt("newer"), Arc::new(|| Ok(())))
            .await
            .into_result(),
        Err(AgentError::Busy)
    );
    assert_eq!(
        opened
            .session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("another"),
                &opened.session.capabilities(),
                &|| {}
            )
            .await
            .map_err(|failure| failure.into_error()),
        Err(AgentError::Busy)
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_eq!(
        steering.await.unwrap(),
        Err(AgentError::SteeringUnconfirmed)
    );
    assert_eq!(active.await.unwrap().unwrap(), ExecutionOutcome::Cancelled);
    assert_gone(&root, "pid");
}

/// A steer with no reply in time may or may not have reached the agent. It
/// is never sent again, and the turn it was sent into goes on; that turn's end
/// asks for a fresh process (MIDTURN-006, MIDTURN-007).
#[tokio::test]
async fn a_steer_with_no_reply_in_time_is_unconfirmed_and_its_turn_goes_on() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(RecordingAudit::default());
    let (root, mut config, model) = test_acp_configuration("steering-stall", 16);
    config.execution_timeout = None;
    let clock = manual_clock(&mut config);
    let binding = AcpBinding::<Claude>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        audit.clone(),
    )
    .unwrap();
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let active = start(&opened, "first").await;
    next(&mut opened).await;
    let session = opened.session.clone();
    let steering = tokio::spawn(async move {
        session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("pending"),
                &session.capabilities(),
                &|| {},
            )
            .await
            .map_err(|failure| (failure.session_state().clone(), failure.into_error()))
    });
    wait_for_file(&root, "steering-observed").await;
    clock.advance(Duration::from_secs(6));
    assert_eq!(
        timeout(Duration::from_secs(5), steering)
            .await
            .unwrap()
            .unwrap(),
        Err((
            ProviderSessionState::Usable,
            AgentError::SteeringUnconfirmed
        ))
    );
    assert!(!active.is_finished());
    assert_eq!(
        opened
            .session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("another"),
                &opened.session.capabilities(),
                &|| {}
            )
            .await
            .map_err(|failure| failure.into_error()),
        Ok(SteeringOutcome::PromptRequired)
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_eq!(active.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
    assert_eq!(
        std::fs::read_to_string(root.path().join("steering-count")).unwrap(),
        "1"
    );
    assert_gone(&root, "pid");
}

/// The agent answered `startedNewTurn` (codex-acp with no running turn), or
/// `injected` after the turn it was sent into had ended. Either way the
/// message is unconfirmed and the process ends at once, dropping whatever
/// the agent was doing with it (MIDTURN-004, MIDTURN-006).
#[tokio::test]
async fn a_steer_the_agent_took_outside_its_turn_is_unconfirmed_and_owes_a_restart() {
    let _slot = process_test_slot().await;
    for mode in [
        "steering-late",
        "steering-detached-idle",
        "steering-detached-output-first",
    ] {
        let (root, mut opened) = steering_session(mode).await;
        let active = start(&opened, "first").await;
        next(&mut opened).await;
        let result = timeout(
            Duration::from_secs(5),
            opened.session.steer(
                ExecutionId::new("first").unwrap(),
                prompt("outside"),
                &opened.session.capabilities(),
                &|| {},
            ),
        )
        .await
        .unwrap()
        .map_err(|failure| (failure.session_state().clone(), failure.into_error()));
        assert_eq!(
            result,
            Err((
                ProviderSessionState::Usable,
                AgentError::SteeringUnconfirmed
            )),
            "{mode}"
        );
        assert_eq!(
            active.await.unwrap(),
            Ok(ExecutionOutcome::Completed),
            "{mode}"
        );
        wait_until_gone(&root, "pid").await;
    }
}

/// A `startedNewTurn` that comes after its steer was given up on still
/// marks the agent's own turn: its output is shown in no turn (MIDTURN-004).
#[tokio::test]
async fn a_late_started_new_turn_after_a_timeout_shows_nothing_in_the_held_turn() {
    let _slot = process_test_slot().await;
    let (root, mut config, model) = test_acp_configuration("steering-late-detached", 16);
    config.execution_timeout = None;
    let clock = manual_clock(&mut config);
    let binding = AcpBinding::<Claude>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        Arc::new(RecordingAudit::default()),
    )
    .unwrap();
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let active = start(&opened, "first").await;
    next(&mut opened).await;
    let session = opened.session.clone();
    let steering = tokio::spawn(async move {
        session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("late"),
                &session.capabilities(),
                &|| {},
            )
            .await
            .map_err(|failure| failure.into_error())
    });
    wait_for_file(&root, "steering-observed").await;
    clock.advance(Duration::from_secs(6));
    assert_eq!(
        timeout(Duration::from_secs(5), steering)
            .await
            .unwrap()
            .unwrap(),
        Err(AgentError::SteeringUnconfirmed)
    );
    std::fs::write(root.path().join("release-steer"), "yes").unwrap();
    let detached = ExecutionUpdate::Message(MessageChunk::text("detached:late"));
    while let Ok(Ok(Some(event))) = timeout(Duration::from_millis(500), opened.events.next()).await
    {
        assert_ne!(
            event.into_update(),
            detached,
            "the detached turn's output was shown"
        );
    }
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_eq!(active.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
}

/// Stop after a steer went unanswered closes the agent even where a cancel
/// would end a steered turn: the agent may take the late steer after the
/// cancel and start a turn of its own (MIDTURN-005).
#[tokio::test]
async fn stop_after_a_steer_timed_out_closes_the_agent() {
    let _slot = process_test_slot().await;
    let (root, mut config, model) = codex_configuration("steering-stall", 16);
    config.execution_timeout = None;
    let clock = manual_clock(&mut config);
    let binding = AcpBinding::<Codex>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        Arc::new(RecordingAudit::default()),
    )
    .unwrap();
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let active = start(&opened, "first").await;
    next(&mut opened).await;
    let session = opened.session.clone();
    let steering = tokio::spawn(async move {
        session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("pending"),
                &session.capabilities(),
                &|| {},
            )
            .await
            .map_err(|failure| failure.into_error())
    });
    wait_for_file(&root, "steering-observed").await;
    clock.advance(Duration::from_secs(6));
    assert_eq!(
        timeout(Duration::from_secs(5), steering)
            .await
            .unwrap()
            .unwrap(),
        Err(AgentError::SteeringUnconfirmed)
    );
    opened
        .session
        .cancel_turn(ExecutionId::new("first").unwrap())
        .await
        .unwrap();
    assert_eq!(active.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
    wait_until_gone(&root, "pid").await;
}

/// The agent's startedNewTurn while a turn runs is unconfirmed too; the turn
/// goes on and is not failed by it.
#[tokio::test]
async fn started_new_turn_while_a_turn_runs_leaves_that_turn_running() {
    let _slot = process_test_slot().await;
    let (root, mut opened) = steering_session("steering-detached").await;
    let active = start(&opened, "first").await;
    next(&mut opened).await;
    let result = opened
        .session
        .steer(
            ExecutionId::new("first").unwrap(),
            prompt("detached"),
            &opened.session.capabilities(),
            &|| {},
        )
        .await
        .map_err(|failure| failure.into_error());
    assert_eq!(result, Err(AgentError::SteeringUnconfirmed));
    assert!(!active.is_finished());
    wait_for_file(&root, "detached-review").await;
    wait_for_file(&root, "detached-ask").await;
    let review: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.path().join("detached-review")).unwrap(),
    )
    .unwrap();
    assert_eq!(review["outcome"]["outcome"], "cancelled", "{review}");
    let ask: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.path().join("detached-ask")).unwrap())
            .unwrap();
    assert_eq!(ask["action"], "cancel", "{ask}");
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_eq!(active.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
    assert_gone(&root, "pid");
    let detached = ExecutionUpdate::Message(MessageChunk::text("detached:detached"));
    while let Ok(Ok(Some(event))) = timeout(Duration::from_millis(200), opened.events.next()).await
    {
        let update = event.into_update();
        assert_ne!(update, detached, "the detached turn's output was shown");
        assert!(
            !matches!(
                update,
                ExecutionUpdate::Plan(_)
                    | ExecutionUpdate::PermissionRequested { .. }
                    | ExecutionUpdate::ReviewDeclined(_)
                    | ExecutionUpdate::QuestionAsked { .. }
            ),
            "the detached turn's request was put to the held turn: {update:?}"
        );
    }
}

/// A message typed while the agent waits on a review, or after Stop, is the
/// next prompt: nothing is sent to the agent (MIDTURN-002).
#[tokio::test]
async fn a_steer_waits_while_a_review_is_open_or_after_stop() {
    let _slot = process_test_slot().await;
    for mode in ["steering-permission", "steering-slow-stop"] {
        let (root, mut opened) = steering_session(mode).await;
        let active = start(&opened, "first").await;
        next(&mut opened).await;
        if mode == "steering-permission" {
            loop {
                if matches!(
                    next(&mut opened).await,
                    ExecutionUpdate::PermissionRequested { .. }
                ) {
                    break;
                }
            }
        } else {
            opened
                .session
                .cancel_turn(ExecutionId::new("first").unwrap())
                .await
                .unwrap();
            wait_for_file(&root, "cancel-observed").await;
        }
        assert_eq!(
            opened
                .session
                .steer(
                    ExecutionId::new("first").unwrap(),
                    prompt("waits"),
                    &opened.session.capabilities(),
                    &|| {}
                )
                .await
                .map_err(|failure| failure.into_error()),
            Ok(SteeringOutcome::PromptRequired),
            "{mode}"
        );
        assert!(!root.path().join("steering-observed").exists(), "{mode}");
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        let _ = active.await.unwrap();
        assert_gone(&root, "pid");
    }
}

/// Stop while a steer waits for its reply closes the agent: the turn ends
/// cancelled, the steer is unconfirmed, and the process is gone
/// (MIDTURN-005).
#[tokio::test]
async fn stop_while_a_steer_waits_closes_the_agent() {
    let _slot = process_test_slot().await;
    let (root, mut opened) = steering_session("steering-stall").await;
    let active = start(&opened, "first").await;
    next(&mut opened).await;
    let session = opened.session.clone();
    let steering = tokio::spawn(async move {
        session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("pending"),
                &session.capabilities(),
                &|| {},
            )
            .await
            .map_err(|failure| failure.into_error())
    });
    wait_for_file(&root, "steering-observed").await;
    opened
        .session
        .cancel_turn(ExecutionId::new("first").unwrap())
        .await
        .unwrap();
    assert_eq!(
        steering.await.unwrap(),
        Err(AgentError::SteeringUnconfirmed)
    );
    assert_eq!(active.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
    wait_until_gone(&root, "pid").await;
}

/// Stop after Claude took a steer closes the agent instead of cancelling:
/// Claude would run the queued steer once the cancelled turn ended
/// (MIDTURN-005).
#[tokio::test]
async fn stop_after_a_claude_steer_closes_the_agent() {
    let _slot = process_test_slot().await;
    let (root, mut opened) = steering_session("steering-hold").await;
    let active = start(&opened, "first").await;
    next(&mut opened).await;
    assert_eq!(
        opened
            .session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("joined"),
                &opened.session.capabilities(),
                &|| {}
            )
            .await
            .map_err(|failure| failure.into_error()),
        Ok(SteeringOutcome::Injected)
    );
    opened
        .session
        .cancel_turn(ExecutionId::new("first").unwrap())
        .await
        .unwrap();
    assert_eq!(active.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
    wait_until_gone(&root, "pid").await;
}

#[tokio::test]
async fn a_completed_target_cannot_steer_the_next_running_invocation() {
    let _slot = process_test_slot().await;
    let (root, mut opened) = steering_session("steering-injected").await;
    let first = start(&opened, "first").await;
    next(&mut opened).await;
    assert_eq!(
        opened
            .session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("finish first"),
                &opened.session.capabilities(),
                &|| {}
            )
            .await
            .map_err(|failure| failure.into_error())
            .unwrap(),
        SteeringOutcome::Injected
    );
    next(&mut opened).await;
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Finished(ExecutionOutcome::Completed)
    );
    assert_eq!(first.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    let second = start(&opened, "second").await;
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Message(MessageChunk::text("running:second"))
    );
    assert_eq!(
        opened
            .session
            .steer(
                ExecutionId::new("first").unwrap(),
                prompt("stale"),
                &opened.session.capabilities(),
                &|| {}
            )
            .await
            .map_err(|failure| failure.into_error())
            .unwrap(),
        SteeringOutcome::PromptRequired
    );
    assert_eq!(
        std::fs::read_to_string(root.path().join("steering-count")).unwrap(),
        "1"
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_eq!(second.await.unwrap().unwrap(), ExecutionOutcome::Cancelled);
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn operation_capabilities_follow_successful_negotiation_and_restoration() {
    let _slot = process_test_slot().await;
    for mode in ["steering-unsupported", "resume-unsupported"] {
        let (_root, opened) = steering_session(mode).await;
        assert_capabilities(
            opened.session.operation_capabilities(),
            false,
            mode != "resume-unsupported",
        );
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
    }
    let (_root, mut opened) = steering_session("steering-capabilities-change").await;
    assert_capabilities(opened.session.operation_capabilities(), true, true);
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    // A provider's resume receipt precedes configuration and reader publication.
    // Await preparation, which owns that entire readiness boundary.
    opened.session.prepare_invocation().await.unwrap();
    assert_capabilities(opened.session.operation_capabilities(), false, true);
    let active = start(&opened, "restored").await;
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Message(MessageChunk::text("running:restored"))
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_eq!(active.await.unwrap().unwrap(), ExecutionOutcome::Cancelled);
}

#[tokio::test]
async fn restoration_publishes_provider_facts_only_after_verified_readiness() {
    let _slot = process_test_slot().await;
    let (root, opened) = steering_session("resume-gated").await;
    let ready = opened.session.operation_capabilities();
    assert!(ready.negotiated());
    assert!(!ready.image_input());
    assert_eq!(
        ready.permission_denial(),
        PermissionDenialCapability::SupportedForOfferedPermissionReviews
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();

    let restoring = opened.session.clone();
    let preparation = tokio::spawn(async move { restoring.prepare_invocation().await });
    wait_for_file(&root, "resume-observed").await;

    let pending = opened.session.operation_capabilities();
    assert!(!pending.negotiated());
    assert!(!pending.image_input());
    assert_eq!(
        pending.permission_denial(),
        PermissionDenialCapability::Unknown
    );
    assert_eq!(
        pending.native_hook_suppression(),
        NativeHookSuppressionCapability::Unknown
    );
    assert_eq!(
        pending.elicitation_forwarding(),
        ElicitationForwardingCapability::Unknown
    );
    assert_eq!(
        pending.compaction_reporting(),
        CompactionReportingCapability::UnsupportedNotImplemented
    );
    assert_eq!(
        pending.model_switch_reporting(),
        ModelSwitchReportingCapability::UnsupportedNotImplemented
    );
    assert_eq!(
        pending.permission_deferral(),
        PermissionDeferralCapability::UnsupportedNotImplemented
    );
    assert_eq!(
        pending.incoming_elicitation(),
        IncomingElicitationCapability::Unknown
    );

    std::fs::write(root.path().join("resume-healthy"), "ready").unwrap();
    preparation.await.unwrap().unwrap();
    let restored = opened.session.operation_capabilities();
    assert!(restored.negotiated());
    assert!(!restored.image_input());
    assert_eq!(
        restored.incoming_elicitation(),
        IncomingElicitationCapability::SupportedWithCorrelatedRoundTrip
    );
    assert_eq!(
        restored.permission_denial(),
        PermissionDenialCapability::SupportedForOfferedPermissionReviews
    );
    assert_eq!(
        restored.compaction_reporting(),
        CompactionReportingCapability::UnsupportedNotImplemented
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
}

#[tokio::test]
async fn failed_restoration_clears_previously_negotiated_operation_support() {
    let _slot = process_test_slot().await;
    let (_root, opened) = steering_session("steering-resume-removed").await;
    assert!(opened.session.operation_capabilities().native_steering());
    assert!(opened.session.operation_capabilities().session_resume());
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert!(matches!(
        opened
            .session
            .execute(prompt("restore"), Arc::new(|| Ok(())))
            .await
            .into_result(),
        Err(AgentError::ContextNotRestored { diagnostic: None })
    ));
    assert_eq!(
        opened.session.operation_capabilities(),
        OperationCapabilities::default()
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
}

#[tokio::test]
async fn oversized_steering_is_rejected_without_interrupting_the_active_prompt() {
    let _slot = process_test_slot().await;
    let (root, mut opened) = steering_session("steering-injected").await;
    let active = start(&opened, "active-survives").await;
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Message(MessageChunk::text("running:active-survives"))
    );
    let oversized = ExecutionRequest {
        user_message: UserMessage::text_only(PromptText::new("\u{0}".repeat(2048)).unwrap()),
        ..prompt("oversized-steering")
    };
    assert!(matches!(
        opened
            .session
            .steer(
                ExecutionId::new("active-survives").unwrap(),
                oversized,
                &opened.session.capabilities(),
                &|| {}
            )
            .await
            .map_err(|failure| (failure.stage(), failure.into_error())),
        Err((
            ProviderOperationStage::BeforeEffect,
            AgentError::MessageTooLarge { .. }
        ))
    ));
    assert!(!active.is_finished());
    assert!(!root.path().join("cancel-observed").exists());
    assert!(!root.path().join("steering-observed").exists());
    assert_eq!(
        opened
            .session
            .steer(
                ExecutionId::new("active-survives").unwrap(),
                prompt("valid-followup"),
                &opened.session.capabilities(),
                &|| {},
            )
            .await
            .map_err(|failure| failure.into_error())
            .unwrap(),
        SteeringOutcome::Injected
    );
    assert_eq!(active.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Message(MessageChunk::text("steered:valid-followup"))
    );
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Finished(ExecutionOutcome::Completed)
    );
    let launches: Vec<u32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(launches.len(), 1);
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}
