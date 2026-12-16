use super::*;
use crate::application::agent_execution::agents::AgentFuture;
use crate::application::agent_execution::permissions::ActionContext;
use crate::application::agent_execution::traces::{
    ContentCapture, FinishReason, LocalTraceStore, TraceRecorder,
};
use crate::infrastructure::acp::{
    executions::event_queue::EventQueueBudget,
    tests::profile_substitution::{profile_setup, TestAcpProfile},
};
use crate::infrastructure::clock::manual::ManualClock;
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

/// A clock on `config` that moves only when the test moves it.
fn manual_clock(config: &mut AcpConfig) -> Arc<ManualClock> {
    let clock = Arc::new(ManualClock::default());
    config.clock = clock.clone();
    clock
}
/// `operation`, which must finish without waiting for a deadline the test has
/// not reached. The real-time bound only turns such a wait into a failure.
async fn promptly<T>(operation: impl Future<Output = T>) -> T {
    timeout(Duration::from_secs(10), operation)
        .await
        .expect("it waited for a deadline the clock never reached")
}

/// `operation`, with the clock moved to `deadline` once something waits for
/// it: it must wait for exactly that moment, and end there.
async fn ending_at<T>(
    clock: &ManualClock,
    deadline: ClockInstant,
    operation: impl Future<Output = T>,
) -> T {
    let (answer, _) = promptly(async {
        tokio::join!(operation, clock.run_out(|wait| wait.deadline == deadline))
    })
    .await;
    answer
}

/// A prompt as a session hands one to the worker: its images already read,
/// and the deadline of the phase that began before that read.
fn dispatched(input: ExecutionRequest, deadline: Option<ClockInstant>) -> DispatchedPrompt {
    DispatchedPrompt {
        input,
        images: ImageBlocks::none(),
        deadline,
    }
}
/// The same for native steering, whose deadline is never absent.
fn steered(clock: &dyn Clock, input: ExecutionRequest) -> DispatchedPrompt {
    dispatched(input, Some(clock.now() + steering::RESPONSE_TIMEOUT))
}

struct UnexpectedAudit;
impl ExecutionAudit for UnexpectedAudit {
    fn record(&self, _: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        panic!("wire-only cancellation must not fabricate audit records")
    }
}

fn decline_publication(
    capacity: usize,
) -> (
    DeclineNoticePublication,
    crate::infrastructure::acp::executions::event_queue::EventReceiver,
) {
    let (events, receiver) = EventQueueBudget::new().channel(capacity);
    let review = DeclinedReview::selected(
        ReviewDeclineId::new("1").unwrap(),
        ReviewDecline::new(
            Some("Read"),
            ReviewDeclineReason::ToolNotReviewable,
            RefusalOutcome::Continue,
        ),
        None,
    )
    .unwrap();
    (
        DeclineNoticePublication::new(events, ExecutionId::new("execution").unwrap(), review),
        receiver,
    )
}

async fn decline_stage(
    receiver: &mut crate::infrastructure::acp::executions::event_queue::EventReceiver,
) -> ReviewDeclineStage {
    let ExecutionUpdate::ReviewDeclined(observation) = receiver.recv().await.unwrap().into_update()
    else {
        panic!("expected declined-review observation")
    };
    observation.stage()
}

#[tokio::test]
async fn dropping_decline_publication_finalizes_each_owned_write_state() {
    let (mut before_write, mut before_events) = decline_publication(2);
    before_write.publish_selected().unwrap();
    drop(before_write);
    assert_eq!(
        decline_stage(&mut before_events).await,
        ReviewDeclineStage::Selected
    );
    assert_eq!(
        decline_stage(&mut before_events).await,
        ReviewDeclineStage::WriteNotAttempted
    );

    let (mut during_write, mut during_events) = decline_publication(2);
    during_write.publish_selected().unwrap();
    during_write.begin_write();
    drop(during_write);
    assert_eq!(
        decline_stage(&mut during_events).await,
        ReviewDeclineStage::Selected
    );
    assert_eq!(
        decline_stage(&mut during_events).await,
        ReviewDeclineStage::WriteUnconfirmed
    );
}

#[tokio::test]
async fn a_full_notice_queue_retains_truthful_selection_and_reports_final_loss() {
    let (mut publication, mut events) = decline_publication(1);
    publication.publish_selected().unwrap();
    publication.begin_write();
    assert_eq!(
        publication.settle(ReviewDeclineStage::WriteConfirmed),
        Err(QueueError::Full)
    );
    drop(publication);
    assert_eq!(
        decline_stage(&mut events).await,
        ReviewDeclineStage::Selected
    );
    assert!(events.recv().await.is_none());
    assert_eq!(
        combine_decline_result(Err(AgentError::AuditFailure), Err(AgentError::Backpressure)),
        Err(AgentError::MultipleOperationFailures {
            first_error: Box::new(AgentError::AuditFailure),
            subsequent_error: Box::new(AgentError::Backpressure),
        })
    );
}

#[test]
fn event_publication_distinguishes_closed_from_full_and_preserves_an_earlier_cause() {
    let mut full_cause = None;
    assert_eq!(
        event_publication_result(&mut full_cause, Err(QueueError::Full)),
        Err(AgentError::Backpressure)
    );
    assert_eq!(full_cause, None, "an open full queue is not consumer loss");

    let mut closed_cause = None;
    assert_eq!(
        event_publication_result(&mut closed_cause, Err(QueueError::Closed)),
        Err(AgentError::Backpressure)
    );
    assert_eq!(
        closed_cause,
        Some((
            PermissionCancellationReason::event_consumer_dropped(),
            CancellationOrigin::Runtime,
        ))
    );

    let established = (
        PermissionCancellationReason::deadline_exceeded(),
        CancellationOrigin::Runtime,
    );
    let mut earlier_cause = Some(established.clone());
    assert_eq!(
        event_publication_result(&mut earlier_cause, Err(QueueError::Closed)),
        Err(AgentError::Backpressure)
    );
    assert_eq!(earlier_cause, Some(established));
}

#[tokio::test]
async fn worker_initial_and_fallback_cancellation_share_grace_with_a_full_pipe() {
    for (grace, pending_permission) in [
        (Duration::from_millis(20), false),
        (Duration::from_millis(20), true),
        (Duration::from_secs(5), false),
        (Duration::from_secs(5), true),
    ] {
        let (_root, mut config, capabilities) = profile_setup();
        config.shutdown_grace = grace;
        let clock = manual_clock(&mut config);
        let mut command = tokio::process::Command::new("/usr/bin/python3");
        command.args([
            "-c",
            "import sys,time;sys.stdout.write('!');sys.stdout.flush();time.sleep(60)",
        ]);
        let mut scope = ProcessScope::spawn(command).unwrap();
        let mut stdout = scope.stdout.take().unwrap();
        stdout.read_exact(&mut [0]).await.unwrap();
        // Establish actual pipe backpressure before the worker writes.
        // The child never reads stdin, so this write cannot finish.
        assert!(timeout(
            Duration::from_millis(100),
            scope
                .stdin
                .as_mut()
                .unwrap()
                .write_all(&vec![b'x'; 2 * 1024 * 1024])
        )
        .await
        .is_err());
        let (_commands, commands) = mpsc::channel(1);
        let (_close, close_requested) = watch::channel(None);
        let (operation_capabilities, _) = watch::channel(ProviderOperationCapabilities::default());
        let (events, _events) = EventQueueBudget::new().channel(1);
        let mut worker = Worker {
            profile: TestAcpProfile {
                reject_startup: false,
                reject_session: false,
            },
            audit: Arc::new(UnexpectedAudit),
            cancellation_cause: None,
            reader: Reader::new(stdout, config.max_incoming_frame_bytes),
            scope,
            config,
            capabilities,
            commands,
            close_requested,
            events,
            sequence: 0,
            permission_sequence: Arc::new(AtomicU64::new(0)),
            question_sequence: Arc::new(AtomicU64::new(0)),
            active: None,
            observed_rate_limit: Default::default(),
            steering: None,
            abandoned_steering: Vec::new(),
            steered: false,
            close_for_stop: false,
            detached_turn: false,
            steering_supported: false,
            agent_accepts_images: false,
            permission_authority: PermissionAuthoritySource::default(),
            operation_capabilities,
            permissions: HashMap::new(),
            permission_context: HashMap::new(),
            armed_permissions: HashMap::new(),
            path_classification: std::sync::Arc::new(tokio::sync::Semaphore::new(1)),
            startup_advisory_session: None,
            questions: AskedQuestions::default(),
            declined: None,
            stopped_prompts: Vec::new(),
            expired_stops: Vec::new(),
            held_prompts: VecDeque::new(),
            stop_reply_deadline: None,
            stop_cleanup: StopCleanup::None,
            shutdown_deadline: None,
            configured: true,
            closing: true,
            turn_cancel_requested: None,
            deferred_outcome: None,
            carried: std::collections::VecDeque::new(),
            provider_result: None,
            provider_usage: None,
            settlement_facts: SettlementFacts::new(),
            correlation_sequence: 0,
            failure_cause: ObservationFailureCause::ExecutionFailed,
            launch_id: 0,
            launch_cause:
                crate::application::agent_execution::executions::NativeHooksLaunchCause::Open,
            session_key: None,
            admitted_version: None,
            hold_remembered_allows: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            traces: TraceRecorder::new(LocalTraceStore::new(), ContentCapture::off()),
        };
        if pending_permission {
            worker
                .permissions
                .insert(PermissionId::new("review").unwrap(), RpcId::Number(7));
        }
        let deadline = worker.begin_shutdown_grace();
        // The write into the full pipe is given the earlier of the grace and
        // the write allowance, and ends only when the clock reaches it.
        let expected = grace.min(Duration::from_secs(1));
        let (initial, _) = promptly(async {
            tokio::join!(
                worker.send_cancellation("fixture-context"),
                clock.run_out(|wait| wait.limit() == expected)
            )
        })
        .await;
        if grace < Duration::from_secs(1) {
            assert_eq!(initial, Ok(()));
            // Answered at once: the fallback does not start another grace.
            assert_eq!(
                promptly(worker.send_cancellation("fixture-context")).await,
                Ok(())
            );
        } else {
            assert_eq!(
                initial,
                Err(AgentError::Deadline),
                "write timeout is not grace exhaustion"
            );
            clock.advance_to(deadline);
            assert_eq!(
                promptly(worker.send_cancellation("fixture-context")).await,
                Ok(())
            );
        }
        assert_eq!(worker.shutdown_deadline, Some(deadline));
        worker
            .scope
            .cleanup(Duration::ZERO, Duration::from_secs(2))
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn a_rejected_tool_update_is_not_traced() {
    let (mut worker, _commands, _close, _events) =
        dispatch_policy::worker_with_ready_frames(&[], "").await;
    let store = LocalTraceStore::new();
    worker.traces = TraceRecorder::new(store.clone(), ContentCapture::off());
    let mut execution = ExecutionController::new(ExecutionSessionId::new("context").unwrap());
    let (reply, _result) = oneshot::channel();
    worker
        .dispatch_execution(
            &mut execution,
            dispatched(dispatch_policy::request(), None),
            Arc::new(|| Ok(())),
            reply,
        )
        .await
        .unwrap_or_else(|failure| panic!("{}", failure.error()));
    let tool = |id: &str, title: String| {
        json!({
            "sessionId": "context",
            "update": {
                "sessionUpdate": "tool_call",
                "toolCallId": id,
                "title": title,
                "status": "in_progress",
            }
        })
    };
    worker
        .update(&mut execution, tool("kept", "list".into()))
        .unwrap();
    let oversized = "x".repeat(32 * 1024 * 1024 + 64);
    assert!(worker
        .update(&mut execution, tool("rejected", oversized))
        .is_err());
    worker
        .traces
        .finish(Duration::from_secs(1), FinishReason::Stop);
    let ids: Vec<_> = store
        .read("next")
        .iter()
        .filter(|span| span.operation() == "execute_tool")
        .map(|span| span.string("gen_ai.tool.call.id").unwrap().to_owned())
        .collect();
    assert_eq!(ids, vec!["kept".to_owned()]);
    worker
        .scope
        .cleanup(Duration::ZERO, Duration::from_secs(2))
        .await
        .unwrap();
}

#[tokio::test]
async fn usage_after_the_turn_closes_is_not_applied_to_the_next_turn() {
    let (mut worker, _commands, _close, _events) =
        dispatch_policy::worker_with_ready_frames(&[], "").await;
    let store = LocalTraceStore::new();
    worker.traces = TraceRecorder::new(store.clone(), ContentCapture::off());
    let mut execution = ExecutionController::new(ExecutionSessionId::new("context").unwrap());
    let (reply, _result) = oneshot::channel();
    worker
        .dispatch_execution(
            &mut execution,
            dispatched(dispatch_policy::request(), None),
            Arc::new(|| Ok(())),
            reply,
        )
        .await
        .unwrap_or_else(|failure| panic!("{}", failure.error()));
    let usage = |tokens: u64, used: Option<u64>| {
        let mut update = json!({
            "sessionUpdate": "usage_update",
            "inputTokens": tokens,
        });
        if let Some(used) = used {
            update["used"] = json!(used);
        }
        json!({"sessionId": "context", "update": update})
    };
    worker.update(&mut execution, usage(3, None)).unwrap();
    worker
        .traces
        .finish(Duration::from_secs(1), FinishReason::Stop);
    worker.active = None;
    worker.update(&mut execution, usage(9, Some(40))).unwrap();
    worker.traces.accept_usage_before_turn();
    worker.update(&mut execution, usage(5, None)).unwrap();
    worker.traces.begin_turn(
        Duration::from_secs(2),
        TurnIdentity::new("next", "later", "openai", "agent", "fixture", None),
        "",
    );
    worker
        .traces
        .finish(Duration::from_secs(3), FinishReason::Stop);
    let spans = store.read("next");
    let agent = |execution: &str| {
        spans
            .iter()
            .find(|span| {
                span.operation() == "invoke_agent"
                    && span.string("nessa.execution.id") == Some(execution)
            })
            .unwrap()
    };
    assert_eq!(agent("next").int("gen_ai.usage.input_tokens"), Some(3));
    assert_eq!(agent("later").int("gen_ai.usage.input_tokens"), Some(5));
    assert!(agent("later").int("nessa.context.used_tokens").is_none());
    worker
        .scope
        .cleanup(Duration::ZERO, Duration::from_secs(2))
        .await
        .unwrap();
}

#[tokio::test]
async fn usage_read_before_a_rejected_dispatch_does_not_land_on_the_next_turn() {
    let usage = json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "context",
            "update": {
                "sessionUpdate": "usage_update",
                "inputTokens": 9,
                "used": 40
            }
        }
    });
    let (mut worker, _commands, _close, _events) =
        dispatch_policy::worker_with_ready_frames(&[usage], "").await;
    let store = LocalTraceStore::new();
    worker.traces = TraceRecorder::new(store.clone(), ContentCapture::off());
    let (steer_reply, _steer_result) = oneshot::channel();
    worker.steering = Some(PendingSteering {
        id: 7,
        target: ExecutionId::new("context-turn").unwrap(),
        reply: steer_reply,
        deadline: worker.config.clock.now() + steering::RESPONSE_TIMEOUT,
    });
    let mut execution = ExecutionController::new(ExecutionSessionId::new("context").unwrap());
    let (reply, result) = oneshot::channel();
    worker
        .dispatch_execution(
            &mut execution,
            dispatched(dispatch_policy::request(), None),
            Arc::new(|| Ok(())),
            reply,
        )
        .await
        .unwrap_or_else(|failure| panic!("{}", failure.error()));
    assert!(matches!(
        result.await.unwrap(),
        ProviderExecutionReply::Rejected(AgentError::Busy)
    ));
    assert!(store.read("next").is_empty());
    worker.steering = None;
    let (reply, _result) = oneshot::channel();
    worker
        .dispatch_execution(
            &mut execution,
            dispatched(dispatch_policy::request(), None),
            Arc::new(|| Ok(())),
            reply,
        )
        .await
        .unwrap_or_else(|failure| panic!("{}", failure.error()));
    worker
        .traces
        .finish(Duration::from_secs(1), FinishReason::Stop);
    let spans = store.read("next");
    let agent = spans
        .iter()
        .find(|span| span.operation() == "invoke_agent")
        .unwrap();
    assert!(agent.int("gen_ai.usage.input_tokens").is_none());
    assert!(agent.int("nessa.context.used_tokens").is_none());
    worker
        .scope
        .cleanup(Duration::ZERO, Duration::from_secs(2))
        .await
        .unwrap();
}

#[path = "worker/panics.rs"]
mod panics;

#[path = "worker/dispatch_policy.rs"]
mod dispatch_policy;

#[path = "worker/startup_responses.rs"]
mod startup_responses;

#[path = "worker/response_deadlines.rs"]
mod response_deadlines;

#[path = "worker/audit_deadlines.rs"]
mod audit_deadlines;

#[path = "worker/usage_read.rs"]
mod usage_read;

#[test]
fn questions_are_advertised_in_the_shape_acp_reads_and_only_where_answerable() {
    // ACP's schema reads `elicitation.form` as an object and discards anything
    // else as absent, so `true` told the agent nothing and it never asked.
    let advertised = initialize_params(true, None);
    assert_eq!(
        advertised["clientCapabilities"]["elicitation"],
        json!({"form":{}})
    );
    let silent = initialize_params(false, None);
    assert!(silent["clientCapabilities"].get("elicitation").is_none());
    assert!(silent["clientCapabilities"].get("_meta").is_none());
}

#[test]
fn a_wire_that_asks_for_typed_failures_says_so_under_the_capabilities_meta() {
    let failures = json!({"jetbrains":{"air":{"version":1,"capabilities":["sessionFailure"]}}});
    let asked = initialize_params(false, Some(failures.clone()));
    assert_eq!(asked["clientCapabilities"]["_meta"], failures);
    assert_eq!(asked["clientCapabilities"]["terminal"], json!(false));
}

#[test]
fn a_policy_stop_log_names_the_rule_and_the_tool() {
    use std::io::{self, Write};
    use std::sync::Mutex;
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);
    impl Write for Log {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let captured = Log::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let rule = ApprovalRuleReference::new(
        "refuse-shell",
        "1",
        ActionContext::new("host", "policy", "grant").unwrap(),
    )
    .unwrap();
    tracing::subscriber::with_default(subscriber, || {
        super::log_policy_stop(
            "session",
            "execution",
            "Bash",
            &rule,
            StopKind::EndTurn,
            ReviewDeclineReason::ToolNotReviewable,
        );
    });
    let text = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert!(text.contains("refuse-shell"), "{text}");
    assert!(text.contains("Bash"), "{text}");
    assert!(
        text.contains("tool review declined and the execution stopped"),
        "{text}"
    );
    assert!(!text.contains("grant"), "{text}");
    assert!(!text.contains("arguments"), "{text}");
}

#[path = "worker/timing.rs"]
mod timing;

#[test]
fn acp_authentication_code_maps_to_its_own_failure_variant() {
    for phase in ["startup", "prompt", "steering"] {
        assert_eq!(
            provider_failure(
                phase,
                RpcError {
                    code: -32000,
                    message: None,
                    data: None,
                }
            ),
            AgentError::AuthenticationRequired { diagnostic: None }
        );
        for code in [-32001, -32603] {
            assert_eq!(
                provider_failure(
                    phase,
                    RpcError {
                        code,
                        message: Some("OAuth session expired".into()),
                        data: None,
                    }
                ),
                AgentError::Provider {
                    code,
                    diagnostic: Some(ProviderDiagnostic::new("OAuth session expired"))
                }
            );
        }
    }
}

/// Docs: sdk-turn-progress (`HeldPlanIsCurrent`).
#[tokio::test]
async fn a_plan_update_is_counted_for_the_running_turn_and_dropped_once_none_runs() {
    let (mut worker, _commands, _close, mut events) =
        dispatch_policy::worker_with_ready_frames(&[], "").await;
    let mut execution = ExecutionController::new(ExecutionSessionId::new("context").unwrap());
    let (reply, _result) = oneshot::channel();
    worker
        .dispatch_execution(
            &mut execution,
            dispatched(dispatch_policy::request(), None),
            Arc::new(|| Ok(())),
            reply,
        )
        .await
        .unwrap_or_else(|failure| panic!("{}", failure.error()));
    let plan = |statuses: &[&str]| {
        let entries: Vec<_> = statuses
            .iter()
            .map(|status| json!({"content": "step", "priority": "medium", "status": status}))
            .collect();
        json!({"sessionId": "context", "update": {"sessionUpdate": "plan", "entries": entries}})
    };
    worker
        .update(
            &mut execution,
            plan(&["completed", "in_progress", "pending"]),
        )
        .unwrap();
    worker
        .update(&mut execution, plan(&["completed", "unknown"]))
        .unwrap();
    worker.active = None;
    worker.update(&mut execution, plan(&["completed"])).unwrap();
    let first = tokio::time::timeout(Duration::from_secs(1), events.recv())
        .await
        .unwrap()
        .unwrap();
    let ExecutionUpdate::Plan(counted) = first.update() else {
        panic!("expected a plan, got {:?}", first.update());
    };
    assert_eq!(
        (counted.completed(), counted.in_progress(), counted.total()),
        (1, 1, 3)
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(50), events.recv())
            .await
            .is_err(),
        "an unreadable plan and one with no turn running publish nothing"
    );
    worker
        .scope
        .cleanup(Duration::ZERO, Duration::from_secs(2))
        .await
        .unwrap();
}
