//! Answer selection and delivery must survive lost callers and failed effects.
use super::*;
use crate::sessions::{McpServerList, StdioMcpServer};
use nessa_agent_domain::agent_execution::permissions::{LastingChoices, ReviewedCall, RuleSubject};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_engine::agent_execution::hooks::{HookError, InvocationHook, ToolVerdict};
use nessa_agent_engine::agent_execution::providers::ProviderOperationFuture;
use nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock;
use nessa_session_store::InMemoryStorage;
use std::task::{Context, Waker};
use tokio::sync::oneshot;

#[derive(Default)]
struct AnswerAudit {
    records: Mutex<Vec<ExecutionAuditRecord>>,
    reject_call: Option<usize>,
    reject_calls: Vec<usize>,
    stall_call: Option<usize>,
    pause: Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
}
impl ExecutionAudit for AnswerAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async move {
            if matches!(record, ExecutionAuditRecord::NativeHooksLaunch(_)) {
                return Ok(());
            }
            let call = {
                let mut records = self.records.lock().unwrap();
                records.push(record);
                records.len()
            };
            let pause = self.pause.lock().unwrap().take();
            if let Some((entered, release)) = pause {
                entered.send(()).unwrap();
                release.await.unwrap();
            }
            if self.stall_call == Some(call) {
                return std::future::pending().await;
            }
            if self.reject_call == Some(call) || self.reject_calls.contains(&call) {
                return Err(AgentError::AuditFailure);
            }
            Ok(())
        })
    }
}
async fn fixture(
    mode: &str,
    audit: Arc<AnswerAudit>,
) -> (
    TempDir,
    OpenedProviderSession,
    tokio::task::JoinHandle<Result<ExecutionOutcome, AgentError>>,
    PermissionAnswer,
) {
    fixture_on(mode, audit, None).await
}
/// [`fixture`], on `clock` when there is one.
async fn fixture_on(
    mode: &str,
    audit: Arc<AnswerAudit>,
    clock: Option<Arc<ManualClock>>,
) -> (
    TempDir,
    OpenedProviderSession,
    tokio::task::JoinHandle<Result<ExecutionOutcome, AgentError>>,
    PermissionAnswer,
) {
    let (root, mut config, model) = test_acp_configuration(mode, 16);
    config.shutdown_grace = Duration::from_secs(2);
    config.execution_timeout = None;
    if let Some(clock) = clock {
        config.clock = clock;
    }
    let binding =
        AcpBinding::<Claude>::new(config, &model, TokenLimits::new(900, 100).unwrap(), audit)
            .unwrap();
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let active = start(&opened, "write").await;
    next(&mut opened).await;
    let ExecutionUpdate::PermissionRequested { id, .. } = next(&mut opened).await else {
        panic!("expected review")
    };
    let answer = PermissionAnswer {
        key: None,
        execution_id: ExecutionId::new("write").unwrap(),
        id,
        option_id: PermissionOptionId::new("approve-one").unwrap(),
        attribution: attribution(),
    };
    (root, opened, active, answer)
}
fn answers(audit: &AnswerAudit) -> Vec<PermissionAnswerRecord> {
    audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter_map(|record| match record {
            ExecutionAuditRecord::SessionClosed(_) | ExecutionAuditRecord::Finished(_) => None,
            ExecutionAuditRecord::Answered(record) => Some(record.clone()),
            ExecutionAuditRecord::Cancelled(_) => {
                panic!("resolved answer must not be relabelled on cleanup")
            }
            ExecutionAuditRecord::QueueReordered(_) => None,
            ExecutionAuditRecord::EffortLevelChanged(_) => {
                panic!("provider answer audit emitted an effort change")
            }
            ExecutionAuditRecord::Attachment(_)
            | ExecutionAuditRecord::QueueAdmitted(_)
            | ExecutionAuditRecord::QueueSettled(_)
            | ExecutionAuditRecord::SteeringAcknowledged(_) => {
                panic!("provider answer audit emitted SDK admission evidence")
            }
            ExecutionAuditRecord::ReviewDeclined(record) => {
                panic!("an offered review must not be refused unoffered: {record:?}")
            }
            ExecutionAuditRecord::QuestionAnswered(record) => {
                panic!("a review is not a question: {record:?}")
            }
            ExecutionAuditRecord::QuestionRefused(record) => {
                panic!("a review is not a question: {record:?}")
            }
            ExecutionAuditRecord::LateProviderResult(record) => {
                panic!("a review is not a late provider result: {record:?}")
            }
            ExecutionAuditRecord::ConfigurationControlled(record) => {
                panic!("a review is not a native configuration control: {record:?}")
            }
            ExecutionAuditRecord::NativeHooksLaunch(record) => {
                panic!("a review is not a hooks launch: {record:?}")
            }
            ExecutionAuditRecord::UntestedVersionLaunch(record) => {
                panic!("a review is not a launch: {record:?}")
            }
            ExecutionAuditRecord::TurnResumed(record) => {
                panic!("a review is not a resumed turn: {record:?}")
            }
        })
        .collect()
}

fn count_error(error: &AgentError, expected: &AgentError) -> usize {
    match error {
        AgentError::MultipleOperationFailures {
            first_error,
            subsequent_error,
        }
        | AgentError::OperationAndCleanupFailure {
            operation_error: first_error,
            cleanup_error: subsequent_error,
        } => count_error(first_error, expected) + count_error(subsequent_error, expected),
        error if error == expected => 1,
        _ => 0,
    }
}

#[tokio::test]
async fn allow_and_deny_retain_selection_delivery_and_exact_attribution_once() {
    let _slot = process_test_slot().await;
    for allow in [true, false] {
        let audit = Arc::new(AnswerAudit::default());
        let (root, opened, active, mut answer) = fixture("permission", audit.clone()).await;
        if !allow {
            answer.option_id = PermissionOptionId::new("deny-one").unwrap();
        }
        let resolution = opened
            .session
            .answer_permission(answer.clone())
            .await
            .map_err(|failure| failure.into_error())
            .unwrap();
        assert_eq!(resolution.session_id(), opened.session.id());
        assert_eq!(active.await.unwrap().unwrap(), ExecutionOutcome::Completed);
        assert_eq!(
            opened
                .session
                .answer_permission(answer)
                .await
                .map_err(|failure| failure.into_error()),
            Err(AgentError::StalePermission)
        );
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        let records = answers(&audit);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].delivery(), &PermissionAnswerDelivery::Selected);
        assert_eq!(records[1].delivery(), &PermissionAnswerDelivery::Written);
        for record in records {
            assert_eq!(record.session_id(), opened.session.id());
            assert_eq!(record.resolution(), &resolution);
            assert_eq!(record.resolution().attribution(), &attribution());
            assert!(matches!(
                record.resolution().request().state(),
                PermissionStateView::Answered { .. }
            ));
        }
        assert_eq!(root.path().join("fixture.txt").exists(), allow);
        assert_gone(&root, "pid");
    }
}

#[tokio::test]
async fn dropped_answer_wait_cannot_erase_admitted_selection_or_delivery() {
    let _slot = process_test_slot().await;
    let (entered, observing) = oneshot::channel();
    let (release, waiting) = oneshot::channel();
    let audit = Arc::new(AnswerAudit {
        pause: Mutex::new(Some((entered, waiting))),
        ..Default::default()
    });
    let (root, opened, active, answer) = fixture("permission", audit.clone()).await;
    let session = opened.session.clone();
    let caller = tokio::spawn(async move {
        session
            .answer_permission(answer)
            .await
            .map_err(|failure| failure.into_error())
    });
    observing.await.unwrap();
    assert!(!root.path().join("fixture.txt").exists());
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    release.send(()).unwrap();
    assert_eq!(active.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    let records = answers(&audit);
    assert_eq!(records.len(), 2);
    assert_eq!(records[1].delivery(), &PermissionAnswerDelivery::Written);
    assert!(root.path().join("fixture.txt").exists());
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn selection_and_delivery_audit_failures_are_visible_and_cleanup_still_runs() {
    let _slot = process_test_slot().await;
    for reject_call in [1, 2] {
        let audit = Arc::new(AnswerAudit {
            reject_call: Some(reject_call),
            ..Default::default()
        });
        let (root, opened, active, answer) = fixture("permission", audit.clone()).await;
        let failure = opened.session.answer_permission(answer).await.unwrap_err();
        assert_eq!(failure.error(), &AgentError::AuditFailure);
        assert_eq!(
            failure.permission_selection(),
            Some(PermissionSelectionState::Consumed)
        );
        assert_eq!(active.await.unwrap(), Err(AgentError::AuditFailure));
        assert_eq!(
            opened
                .session
                .shutdown(SessionCloseRequest::Explicit(close_action()))
                .await
                .into_result(),
            Err(AgentError::AuditFailure)
        );
        let records = answers(&audit);
        assert_eq!(records.len(), reject_call);
        assert_eq!(records[0].delivery(), &PermissionAnswerDelivery::Selected);
        if reject_call == 1 {
            assert!(!root.path().join("fixture.txt").exists());
        }
        assert_gone(&root, "pid");
    }
}

#[tokio::test]
async fn failed_answer_write_retains_selected_decision_and_uncertain_delivery() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit::default());
    let (root, opened, active, answer) = fixture("permission-write-failure", audit.clone()).await;
    let failure = opened.session.answer_permission(answer).await.unwrap_err();
    assert_eq!(
        failure.permission_selection(),
        Some(PermissionSelectionState::Consumed)
    );
    let failure = failure.into_error();
    assert!(matches!(failure, AgentError::Transport(_)));
    assert!(active.await.unwrap().is_err());
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    let records = answers(&audit);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].delivery(), &PermissionAnswerDelivery::Selected);
    assert_eq!(
        records[1].delivery(),
        &PermissionAnswerDelivery::Failed(failure)
    );
    assert_eq!(records[0].resolution(), records[1].resolution());
    assert!(!root.path().join("fixture.txt").exists());
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn failed_answer_write_and_failed_delivery_audit_preserve_both_errors() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit {
        reject_call: Some(2),
        ..Default::default()
    });
    let (root, opened, active, answer) = fixture("permission-write-failure", audit.clone()).await;
    let failure = opened
        .session
        .answer_permission(answer)
        .await
        .map_err(|failure| failure.into_error())
        .unwrap_err();
    let AgentError::PermissionAnswerDeliveryAndAuditFailure {
        delivery_error,
        cleanup_error,
    } = &failure
    else {
        panic!("both failures required")
    };
    assert!(matches!(delivery_error.as_ref(), AgentError::Transport(_)));
    assert_eq!(cleanup_error, &None);
    let report = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await;
    assert!(report.is_confirmed());
    assert_eq!(report.audit(), &Err(AgentError::AuditFailure));
    assert_eq!(report.operation_failure(), Some(delivery_error.as_ref()));
    let cleanup_error = report.into_result().unwrap_err();
    assert_eq!(
        cleanup_error,
        AgentError::OperationAndCleanupFailure {
            operation_error: delivery_error.clone(),
            cleanup_error: Box::new(AgentError::AuditFailure),
        }
    );
    assert_eq!(active.await.unwrap(), Err(failure));
    assert_eq!(answers(&audit).len(), 2);
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn mixed_permission_delivery_and_late_closure_audits_remain_distinct() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit {
        reject_calls: vec![2, 3],
        ..Default::default()
    });
    let (root, opened, active, answer) = fixture("permission-write-failure", audit.clone()).await;
    let answer_error = opened
        .session
        .answer_permission(answer)
        .await
        .map_err(|failure| failure.into_error())
        .unwrap_err();
    assert!(matches!(
        answer_error,
        AgentError::PermissionAnswerDeliveryAndAuditFailure { .. }
    ));
    let report = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await;
    assert!(report.is_confirmed());
    assert_eq!(
        count_error(
            report.audit().as_ref().unwrap_err(),
            &AgentError::AuditFailure
        ),
        2
    );
    assert!(matches!(
        report.operation_failure(),
        Some(AgentError::Transport(_))
    ));
    let final_error = active.await.unwrap().unwrap_err();
    assert_eq!(count_error(&final_error, &AgentError::AuditFailure), 1);
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn stalled_answer_audit_is_bounded_and_prevents_wire_effect() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit {
        stall_call: Some(1),
        ..Default::default()
    });
    let clock = Arc::new(ManualClock::default());
    let (root, opened, active, answer) =
        fixture_on("permission", audit.clone(), Some(clock.clone())).await;
    let grace = |wait: &Wait| wait.limit() == Duration::from_secs(2);
    assert_eq!(
        timeout(
            Duration::from_secs(5),
            clock.passing(grace, opened.session.answer_permission(answer))
        )
        .await
        .unwrap()
        .map_err(|failure| failure.into_error()),
        Err(AgentError::AuditFailure)
    );
    assert_eq!(
        promptly(clock.passing(grace, active)).await.unwrap(),
        Err(AgentError::AuditFailure)
    );
    let closing = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()));
    assert_eq!(
        promptly(clock.passing(grace, closing)).await.into_result(),
        Err(AgentError::AuditFailure)
    );
    assert_eq!(answers(&audit).len(), 1);
    assert!(!root.path().join("fixture.txt").exists());
    assert_gone(&root, "pid");
}

fn abandon_admitted<T>(mut command: ProviderOperationFuture<'_, T>) {
    let mut context = Context::from_waker(Waker::noop());
    assert!(command.as_mut().poll(&mut context).is_pending());
    drop(command);
}

#[tokio::test(flavor = "current_thread")]
async fn answer_admitted_before_dispatch_survives_dropped_waiter() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit::default());
    let (root, opened, active, answer) = fixture("permission", audit.clone()).await;
    abandon_admitted(opened.session.answer_permission(answer.clone()));
    assert_eq!(
        timeout(Duration::from_secs(5), active)
            .await
            .unwrap()
            .unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    assert_eq!(
        opened
            .session
            .answer_permission(answer.clone())
            .await
            .map_err(|failure| failure.into_error()),
        Err(AgentError::StalePermission)
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    let records = answers(&audit);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].delivery(), &PermissionAnswerDelivery::Selected);
    assert_eq!(records[1].delivery(), &PermissionAnswerDelivery::Written);
    for record in records {
        assert_eq!(record.session_id(), opened.session.id());
        assert_eq!(record.resolution().request().id(), &answer.id);
        assert_eq!(
            record.resolution().request().execution_id(),
            &answer.execution_id
        );
        assert_eq!(record.resolution().attribution(), &answer.attribution);
    }
    assert!(root.path().join("fixture.txt").exists());
    assert_gone(&root, "pid");
}

#[tokio::test(flavor = "current_thread")]
async fn cancellation_admitted_before_dispatch_survives_dropped_waiter() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit::default());
    let (root, mut opened, active, answer) = fixture("permission-stop", audit.clone()).await;
    let request = PermissionCancellationRequest {
        key: None,
        execution_id: answer.execution_id.clone(),
        id: answer.id.clone(),
        reason: PermissionCancellationReason::custom(
            CustomPermissionCancellationReason::new("guard-policy", "Guard withdrew this request")
                .unwrap(),
        ),
        actor: close_action(),
    };
    abandon_admitted(opened.session.cancel_permission(request.clone()));
    let ExecutionUpdate::PermissionCancelled(cancellation) = next(&mut opened).await else {
        panic!("expected admitted cancellation");
    };
    assert_eq!(cancellation.request().id(), &request.id);
    assert_eq!(cancellation.request().execution_id(), &request.execution_id);
    assert_eq!(cancellation.session_id(), opened.session.id());
    assert_eq!(
        cancellation.origin(),
        &CancellationOrigin::Client(request.actor)
    );
    assert_eq!(
        cancellation.request().state(),
        PermissionStateView::Cancelled {
            reason: &request.reason
        }
    );
    assert_eq!(
        opened
            .session
            .answer_permission(answer)
            .await
            .map_err(|failure| failure.into_error()),
        Err(AgentError::StalePermission)
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_eq!(active.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
    assert_eq!(
        audit
            .records
            .lock()
            .unwrap()
            .iter()
            .filter(|record| matches!(record, ExecutionAuditRecord::Cancelled(_)))
            .cloned()
            .collect::<Vec<_>>(),
        vec![ExecutionAuditRecord::Cancelled(cancellation)]
    );
    let choice: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.path().join("permission-outcome")).unwrap(),
    )
    .unwrap();
    assert_eq!(choice["outcome"], "cancelled");
    assert!(!root.path().join("fixture.txt").exists());
    assert_gone(&root, "pid");
}

#[tokio::test(flavor = "current_thread")]
async fn close_cannot_overtake_an_admitted_answer() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit::default());
    let (root, opened, active, answer) = fixture("permission", audit.clone()).await;
    let mut answering = opened.session.answer_permission(answer.clone());
    let mut closing = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()));
    let mut context = Context::from_waker(Waker::noop());
    assert!(answering.as_mut().poll(&mut context).is_pending());
    assert!(closing.as_mut().poll(&mut context).is_pending());
    assert_eq!(
        opened
            .session
            .answer_permission(answer.clone())
            .await
            .map_err(|failure| failure.into_error()),
        Err(AgentError::Closed)
    );
    let resolution = timeout(Duration::from_secs(5), answering)
        .await
        .unwrap()
        .unwrap();
    timeout(Duration::from_secs(5), closing)
        .await
        .unwrap()
        .into_result()
        .unwrap();
    assert!(active.await.unwrap().is_ok());
    let records = answers(&audit);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].resolution(), &resolution);
    assert_eq!(records[0].resolution().attribution(), &answer.attribution);
    assert_eq!(records[1].delivery(), &PermissionAnswerDelivery::Written);
    assert!(root.path().join("fixture.txt").exists());
    assert_gone(&root, "pid");
}

#[tokio::test(flavor = "current_thread")]
async fn close_cannot_replace_an_admitted_explicit_cancellation() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit::default());
    let (root, opened, active, answer) = fixture("permission-stop", audit.clone()).await;
    let request = PermissionCancellationRequest {
        key: None,
        execution_id: answer.execution_id,
        id: answer.id,
        reason: PermissionCancellationReason::custom(
            CustomPermissionCancellationReason::new("guard", "Guard withdrew permission").unwrap(),
        ),
        actor: ActionContext::new("guard", "policy", "withdraw").unwrap(),
    };
    let mut cancelling = opened.session.cancel_permission(request.clone());
    let mut closing = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()));
    let mut context = Context::from_waker(Waker::noop());
    assert!(cancelling.as_mut().poll(&mut context).is_pending());
    assert!(closing.as_mut().poll(&mut context).is_pending());
    assert_eq!(
        opened
            .session
            .cancel_permission(request.clone())
            .await
            .map_err(|failure| failure.into_error()),
        Err(AgentError::Closed)
    );
    let record = timeout(Duration::from_secs(5), cancelling)
        .await
        .unwrap()
        .unwrap();
    timeout(Duration::from_secs(5), closing)
        .await
        .unwrap()
        .into_result()
        .unwrap();
    assert_eq!(active.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
    assert_eq!(
        record.request().state(),
        PermissionStateView::Cancelled {
            reason: &request.reason
        }
    );
    assert_eq!(record.origin(), &CancellationOrigin::Client(request.actor));
    let records = audit.records.lock().unwrap();
    assert_eq!(
        records
            .iter()
            .filter(|item| matches!(item, ExecutionAuditRecord::Cancelled(_)))
            .collect::<Vec<_>>(),
        vec![&ExecutionAuditRecord::Cancelled(record)]
    );
    assert!(!root.path().join("fixture.txt").exists());
    assert_gone(&root, "pid");
}

#[tokio::test(flavor = "current_thread")]
async fn close_drains_later_admitted_commands_after_audit_failure() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit {
        reject_call: Some(1),
        ..Default::default()
    });
    let (root, opened, active, answer) = fixture("permission", audit.clone()).await;
    let request = PermissionCancellationRequest {
        key: None,
        execution_id: answer.execution_id.clone(),
        id: answer.id.clone(),
        reason: PermissionCancellationReason::custom(
            CustomPermissionCancellationReason::new("guard.withdraw", "Guard withdrew the review")
                .unwrap(),
        ),
        actor: close_action(),
    };
    let mut answering = opened.session.answer_permission(answer);
    let mut cancelling = opened.session.cancel_permission(request);
    let mut closing = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()));
    let mut context = Context::from_waker(Waker::noop());
    assert!(answering.as_mut().poll(&mut context).is_pending());
    assert!(cancelling.as_mut().poll(&mut context).is_pending());
    assert!(closing.as_mut().poll(&mut context).is_pending());
    assert_eq!(
        answering.await.map_err(|failure| failure.into_error()),
        Err(AgentError::AuditFailure)
    );
    assert_eq!(
        cancelling.await.map_err(|failure| failure.into_error()),
        Err(AgentError::StalePermission)
    );
    assert_eq!(
        timeout(Duration::from_secs(5), closing)
            .await
            .unwrap()
            .into_result(),
        Err(AgentError::AuditFailure)
    );
    assert_eq!(active.await.unwrap(), Err(AgentError::AuditFailure));
    assert_eq!(answers(&audit).len(), 1);
    assert!(!root.path().join("fixture.txt").exists());
    assert_gone(&root, "pid");
}

#[tokio::test(flavor = "current_thread")]
async fn failed_answer_drains_a_distinct_admitted_cancellation_before_bulk_close() {
    let _slot = process_test_slot().await;
    for explicit_close in [false, true] {
        let audit = Arc::new(AnswerAudit {
            reject_call: Some(1),
            ..Default::default()
        });
        let (root, mut config, model) = test_acp_configuration("permission-pair", 16);
        config.execution_timeout = None;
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
        let active = start(&opened, "write").await;
        assert!(matches!(next(&mut opened).await, ExecutionUpdate::Tool(_)));
        let mut ids = Vec::new();
        for _ in 0..2 {
            let ExecutionUpdate::PermissionRequested { id, .. } = next(&mut opened).await else {
                panic!("expected distinct pending review");
            };
            ids.push(id);
        }
        assert_ne!(ids[0], ids[1]);
        let answer = PermissionAnswer {
            key: None,
            execution_id: ExecutionId::new("write").unwrap(),
            id: ids[0].clone(),
            option_id: PermissionOptionId::new("deny-one").unwrap(),
            attribution: attribution(),
        };
        let cancellation = PermissionCancellationRequest {
            key: None,
            execution_id: answer.execution_id.clone(),
            id: ids[1].clone(),
            reason: PermissionCancellationReason::custom(
                CustomPermissionCancellationReason::new(
                    "guard.withdraw",
                    "Guard withdrew second review",
                )
                .unwrap(),
            ),
            actor: close_action(),
        };
        let mut answering = opened.session.answer_permission(answer.clone());
        let mut cancelling = opened.session.cancel_permission(cancellation.clone());
        let mut stale = opened.session.answer_permission(answer.clone());
        let mut closing = opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()));
        let mut context = Context::from_waker(Waker::noop());
        assert!(answering.as_mut().poll(&mut context).is_pending());
        assert!(cancelling.as_mut().poll(&mut context).is_pending());
        assert!(stale.as_mut().poll(&mut context).is_pending());
        if explicit_close {
            assert!(closing.as_mut().poll(&mut context).is_pending());
        }
        assert_eq!(
            answering.await.map_err(|failure| failure.into_error()),
            Err(AgentError::AuditFailure)
        );
        let recorded = cancelling
            .await
            .expect("admitted second review must retain its actor");
        assert_eq!(recorded.request().id(), &cancellation.id);
        assert_eq!(
            recorded.request().execution_id(),
            &cancellation.execution_id
        );
        assert_eq!(
            recorded.origin(),
            &CancellationOrigin::Client(cancellation.actor)
        );
        assert_eq!(
            recorded.request().state(),
            PermissionStateView::Cancelled {
                reason: &cancellation.reason
            }
        );
        assert_eq!(
            stale.await.map_err(|failure| failure.into_error()),
            Err(AgentError::StalePermission)
        );
        assert_eq!(active.await.unwrap(), Err(AgentError::AuditFailure));
        assert_eq!(closing.await.into_result(), Err(AgentError::AuditFailure));
        let records = audit.records.lock().unwrap();
        assert_eq!(
            records
                .iter()
                .filter(|record| matches!(record, ExecutionAuditRecord::Cancelled(_)))
                .count(),
            1
        );
        assert!(records.contains(&ExecutionAuditRecord::Cancelled(recorded)));
        let ExecutionAuditRecord::SessionClosed(closure) = records
            .iter()
            .find(|record| matches!(record, ExecutionAuditRecord::SessionClosed(_)))
            .unwrap()
        else {
            unreachable!()
        };
        assert_eq!(
            closure.closure().reason(),
            &if explicit_close {
                PermissionCancellationReason::session_closed()
            } else {
                PermissionCancellationReason::execution_failed()
            }
        );
        assert_eq!(
            closure.origin(),
            &if explicit_close {
                CancellationOrigin::Client(close_action())
            } else {
                CancellationOrigin::Runtime
            }
        );
        assert_gone(&root, "pid");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn admitted_answer_failures_retain_both_orders_and_confirmed_process_cleanup() {
    let _slot = process_test_slot().await;
    for (explicit_close, reject_call) in [false, true]
        .into_iter()
        .flat_map(|close| [1, 3].map(|call| (close, call)))
    {
        let audit = Arc::new(AnswerAudit {
            reject_call: Some(reject_call),
            ..Default::default()
        });
        let (root, mut config, model) = test_acp_configuration("permission-pair-write-failure", 16);
        config.execution_timeout = None;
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
        let active = start(&opened, "write").await;
        assert!(matches!(next(&mut opened).await, ExecutionUpdate::Tool(_)));
        let mut decisions = Vec::new();
        for _ in 0..2 {
            let ExecutionUpdate::PermissionRequested { id, .. } = next(&mut opened).await else {
                panic!("expected distinct pending review");
            };
            decisions.push(PermissionAnswer {
                key: None,
                execution_id: ExecutionId::new("write").unwrap(),
                id,
                option_id: PermissionOptionId::new("deny-one").unwrap(),
                attribution: attribution(),
            });
        }
        let mut first = opened.session.answer_permission(decisions[0].clone());
        let mut second = opened.session.answer_permission(decisions[1].clone());
        let mut closing = opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()));
        let mut context = Context::from_waker(Waker::noop());
        assert!(first.as_mut().poll(&mut context).is_pending());
        assert!(second.as_mut().poll(&mut context).is_pending());
        if explicit_close {
            assert!(closing.as_mut().poll(&mut context).is_pending());
        }
        let first_error = first
            .await
            .map_err(|failure| failure.into_error())
            .unwrap_err();
        let second_error = second
            .await
            .map_err(|failure| failure.into_error())
            .unwrap_err();
        let transport = if reject_call == 3 {
            first_error.clone()
        } else {
            second_error.clone()
        };
        assert!(matches!(transport, AgentError::Transport(_)));
        assert_eq!(
            if reject_call == 3 {
                &second_error
            } else {
                &first_error
            },
            &AgentError::AuditFailure
        );
        let combined = AgentError::MultipleOperationFailures {
            first_error: Box::new(first_error),
            subsequent_error: Box::new(second_error),
        };
        assert_eq!(active.await.unwrap(), Err(combined.clone()));
        let close_report = closing.await;
        assert!(close_report.is_confirmed());
        let close_error = close_report.into_result().unwrap_err();
        assert_eq!(
            close_error,
            AgentError::OperationAndCleanupFailure {
                operation_error: Box::new(transport.clone()),
                cleanup_error: Box::new(AgentError::AuditFailure),
            }
        );
        assert_gone(&root, "pid");
        let recorded = answers(&audit);
        assert_eq!(recorded.len(), 3);
        assert_eq!(recorded[0].resolution().request().id(), &decisions[0].id);
        assert_eq!(recorded[0].delivery(), &PermissionAnswerDelivery::Selected);
        assert_eq!(
            recorded[if reject_call == 3 { 1 } else { 2 }].delivery(),
            &PermissionAnswerDelivery::Failed(transport)
        );
        let second_selection = &recorded[if reject_call == 3 { 2 } else { 1 }];
        assert_eq!(
            second_selection.resolution().request().id(),
            &decisions[1].id
        );
        assert_eq!(
            second_selection.delivery(),
            &PermissionAnswerDelivery::Selected
        );
        assert_eq!(
            second_selection.resolution().attribution(),
            &decisions[1].attribution
        );
        assert_gone(&root, "pid");
    }
}

#[tokio::test]
async fn agent_acp_permission_query_does_not_wait_behind_consumed_answer_audit() {
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    use nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock;
    use nessa_session_store::InMemoryStorage;
    let _slot = process_test_slot().await;
    let audit = Arc::new(AnswerAudit {
        reject_call: Some(1),
        ..Default::default()
    });
    let (root, mut config, model) = test_acp_configuration("permission", 16);
    config.execution_timeout = None;
    let provider = AcpBinding::<Claude>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        audit.clone(),
    )
    .unwrap();
    let manager = SessionManager::open(
        Some(SessionId::new("authority").unwrap()),
        Arc::new(InMemoryStorage::new()),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(provider), manager).await.unwrap();
    let mut events = agent.subscribe();
    let receipt = agent
        .enqueue(prompt("write"), Submitter::owner(close_action()))
        .await
        .unwrap();
    let permission = loop {
        let event = timeout(Duration::from_secs(3), events.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let ExecutionUpdate::PermissionRequested { id, .. } = event.update() {
            break id.clone();
        }
    };
    let execution = ExecutionId::new("write").unwrap();
    assert!(agent.pending_permission(&execution, &permission).unwrap());
    let (entered, observing) = oneshot::channel();
    let (release, waiting) = oneshot::channel();
    *audit.pause.lock().unwrap() = Some((entered, waiting));
    let answering = tokio::spawn({
        let agent = agent.clone();
        let permission = permission.clone();
        let execution = execution.clone();
        async move {
            agent
                .answer_permission(PermissionAnswer {
                    key: None,
                    execution_id: execution,
                    id: permission,
                    option_id: PermissionOptionId::new("approve-one").unwrap(),
                    attribution: attribution(),
                })
                .await
        }
    });
    timeout(Duration::from_secs(3), observing)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        audit.records.lock().unwrap().last(),
        Some(ExecutionAuditRecord::Answered(_))
    ));
    assert!(!root.path().join("fixture.txt").exists());
    let query = tokio::task::spawn_blocking({
        let agent = agent.clone();
        let execution = execution.clone();
        let permission = permission.clone();
        move || agent.pending_permission(&execution, &permission)
    });
    let queried = timeout(Duration::from_secs(1), query).await;
    release.send(()).unwrap();
    let failure = answering.await.unwrap().unwrap_err();
    assert_eq!(failure.error(), &AgentError::AuditFailure);
    assert_eq!(failure.selection(), PermissionSelectionState::Consumed);
    assert!(
        matches!(receipt.wait().await, Err(AgentError::ExecutionObservation { execution_result: Some(result), .. }) if *result == Err(AgentError::AuditFailure))
    );
    assert!(!agent.pending_permission(&execution, &permission).unwrap());
    let _ = agent.close(close_action()).await;
    assert!(!agent.pending_permission(&execution, &permission).unwrap());
    assert_gone(&root, "pid");
    assert_eq!(queried.unwrap().unwrap(), Ok(false));
}

/// Rules a test stores. A failed selection audit leaves the grant in place.
struct RememberingRules {
    live: Mutex<Vec<SettledRule>>,
}

impl PermissionRules for RememberingRules {
    fn settle(
        &self,
        _: PermissionCaller,
        _: &str,
        _: &str,
        _: RuleSubject<'_>,
    ) -> Option<SettledRule> {
        self.live.lock().unwrap().last().cloned()
    }
    fn lasting_choices(&self, _: &str, _: &str, _: &ReviewedCall) -> LastingChoices {
        LastingChoices {
            always: Some("Always allow changes in this project".into()),
            never: Some("Never allow changes in this project".into()),
        }
    }
    fn offers_remember(&self, _: &str, _: &ExecutionId) -> bool {
        true
    }
    fn arm(&self, _: &str, _: &ExecutionId, _: TurnStanding) {}
    fn answerer(&self, _: &str, _: &ExecutionId, _: &str) -> Option<PermissionCaller> {
        Some(PermissionCaller::Owner)
    }
    fn remember(&self, request: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
        let RuleSubject::Call(call) = request.about else {
            return Err(RememberError::Refused);
        };
        let places = call.places.as_ref().expect("the file has a place");
        let place = places.project().join("fixture.txt");
        assert_eq!(places.every(), Some(&*vec![place]));
        let settled = SettledRule::new(
            ApprovalRuleReference::new("pr_test", "1", request.granted_by.clone()).unwrap(),
            request.effect,
        );
        self.live.lock().unwrap().push(settled.clone());
        Ok(settled)
    }
}

#[tokio::test]
async fn remembered_choices_confirm_the_original_answer_and_map_only_the_wire_option() {
    let _slot = process_test_slot().await;
    for allow in [true, false] {
        let rules = Arc::new(RememberingRules {
            live: Mutex::new(Vec::new()),
        });
        let audit = Arc::new(AnswerAudit::default());
        let (root, mut config, model) = test_acp_configuration("permission", 16);
        config.shutdown_grace = Duration::from_secs(2);
        config.execution_timeout = None;
        config.permission_rules = rules.clone();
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
        let active = start(&opened, "write").await;
        next(&mut opened).await;
        let ExecutionUpdate::PermissionRequested { id, options, .. } = next(&mut opened).await
        else {
            panic!("expected review")
        };
        let choice = if allow {
            "nessa.remember.allow"
        } else {
            "nessa.remember.deny"
        };
        let option_id = options
            .choices()
            .iter()
            .find(|option| option.id().as_str() == choice)
            .expect("owner review offers remember choice")
            .id()
            .clone();
        let answer = PermissionAnswer {
            key: None,
            execution_id: ExecutionId::new("write").unwrap(),
            id,
            option_id,
            attribution: ApprovalAttribution::new(
                attribution().actor().clone(),
                ApprovalBasis::Explicit,
            ),
        };
        let resolution = opened
            .session
            .answer_permission(answer.clone())
            .await
            .unwrap();
        assert_eq!(resolution.attribution(), &answer.attribution);
        assert!(
            matches!(resolution.request().state(), PermissionStateView::Answered { option_id, .. }
            if option_id == &answer.option_id)
        );
        assert_eq!(rules.live.lock().unwrap().len(), 1);
        assert_eq!(
            rules.live.lock().unwrap()[0].effect(),
            if allow {
                PermissionEffect::Allow
            } else {
                PermissionEffect::Deny
            }
        );
        assert_eq!(active.await.unwrap().unwrap(), ExecutionOutcome::Completed);
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        let records = answers(&audit);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].delivery(), &PermissionAnswerDelivery::Selected);
        assert_eq!(records[1].delivery(), &PermissionAnswerDelivery::Written);
        for record in records {
            assert_eq!(record.resolution(), &resolution);
        }
        assert_eq!(root.path().join("fixture.txt").exists(), allow);
        assert_gone(&root, "pid");
    }
}

/// A remembered choice commits before the selection is recorded. A failed
/// selection audit leaves that grant in place.
#[tokio::test]
async fn a_failed_selection_audit_leaves_the_remembered_rule() {
    let _slot = process_test_slot().await;
    let rules = Arc::new(RememberingRules {
        live: Mutex::new(Vec::new()),
    });
    let audit = Arc::new(AnswerAudit {
        reject_call: Some(1),
        ..Default::default()
    });
    let (root, mut config, model) = test_acp_configuration("permission", 16);
    config.shutdown_grace = Duration::from_secs(2);
    config.execution_timeout = None;
    config.permission_rules = rules.clone();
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
    let active = start(&opened, "write").await;
    next(&mut opened).await;
    let ExecutionUpdate::PermissionRequested { id, options, .. } = next(&mut opened).await else {
        panic!("expected review")
    };
    let option_id = options
        .choices()
        .iter()
        .find(|option| option.id().as_str() == "nessa.remember.allow")
        .expect("owner review offers the project rule")
        .id()
        .clone();
    let failure = opened
        .session
        .answer_permission(PermissionAnswer {
            key: None,
            execution_id: ExecutionId::new("write").unwrap(),
            id,
            option_id,
            attribution: attribution(),
        })
        .await
        .unwrap_err();
    assert_eq!(failure.error(), &AgentError::AuditFailure);
    assert_eq!(rules.live.lock().unwrap().len(), 1);
    assert_eq!(
        rules.live.lock().unwrap()[0].reference().rule_id(),
        "pr_test"
    );
    let records = answers(&audit);
    assert_eq!(records[0].delivery(), &PermissionAnswerDelivery::Selected);
    assert_eq!(records[0].resolution().attribution(), &attribution());
    assert!(!root.path().join("fixture.txt").exists());
    assert_eq!(active.await.unwrap(), Err(AgentError::AuditFailure));
    assert_eq!(
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result(),
        Err(AgentError::AuditFailure)
    );
    assert_gone(&root, "pid");
}

/// A review settled by a rule already stored also carries `ApprovalBasis::Rule`.
/// Failing to record that answer must not withdraw the live rule.
#[tokio::test]
async fn a_settled_rule_is_not_withdrawn_when_the_answer_audit_fails() {
    let _slot = process_test_slot().await;
    let rules = Arc::new(RememberingRules {
        live: Mutex::new(vec![SettledRule::new(
            ApprovalRuleReference::new("pr_live", "4", attribution().actor().clone()).unwrap(),
            PermissionEffect::Allow,
        )]),
    });
    let audit = Arc::new(AnswerAudit {
        reject_call: Some(1),
        ..Default::default()
    });
    let (root, mut config, model) = test_acp_configuration("permission", 16);
    config.shutdown_grace = Duration::from_secs(2);
    config.execution_timeout = None;
    config.permission_rules = rules.clone();
    let binding =
        AcpBinding::<Claude>::new(config, &model, TokenLimits::new(900, 100).unwrap(), audit)
            .unwrap();
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let active = start(&opened, "write").await;
    next(&mut opened).await;
    let ExecutionUpdate::PermissionRequested { .. } = next(&mut opened).await else {
        panic!("expected the settled review to be announced")
    };
    let result = timeout(Duration::from_secs(5), active)
        .await
        .expect("the execution finishes");
    assert_eq!(result.unwrap(), Err(AgentError::AuditFailure));
    {
        let live = rules.live.lock().unwrap();
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].reference().rule_id(), "pr_live");
    }
    let _ = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await;
    assert_gone(&root, "pid");
}

/// A permission-review hook is the per-turn tool policy. It refuses this call.
struct RefusingReview(RefusalOutcome);
impl InvocationHook for RefusingReview {
    fn before_permission_review(
        &self,
        _call: &nessa_agent_engine::agent_execution::hooks::ProposedToolCall<'_>,
        _observations: &nessa_agent_engine::agent_execution::hooks::InvocationObservationWindow<'_>,
    ) -> Result<ToolVerdict, HookError> {
        Ok(ToolVerdict::refuse(
            "the grant does not allow this tool",
            self.0,
        ))
    }
}

/// A permission-review hook that admits the call.
struct AllowingReview;
impl InvocationHook for AllowingReview {
    fn before_permission_review(
        &self,
        _call: &nessa_agent_engine::agent_execution::hooks::ProposedToolCall<'_>,
        _observations: &nessa_agent_engine::agent_execution::hooks::InvocationObservationWindow<'_>,
    ) -> Result<ToolVerdict, HookError> {
        Ok(ToolVerdict::Allow)
    }
}

async fn agent_with_live_allow(hook: Arc<dyn InvocationHook>) -> (TempDir, Agent) {
    let rules = Arc::new(RememberingRules {
        live: Mutex::new(vec![SettledRule::new(
            ApprovalRuleReference::new("pr_live", "4", attribution().actor().clone()).unwrap(),
            PermissionEffect::Allow,
        )]),
    });
    let (root, mut config, model) = test_acp_configuration("permission", 16);
    config.shutdown_grace = Duration::from_secs(2);
    config.execution_timeout = None;
    config.permission_rules = rules;
    let binding = AcpBinding::<Claude>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        Arc::new(AcceptingAudit),
    )
    .unwrap();
    let manager = SessionManager::open(
        Some(SessionId::new("remembered-allow").unwrap()),
        Arc::new(InMemoryStorage::new()),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(binding), manager).await.unwrap();
    agent.add_invocation_hook(hook);
    (root, agent)
}

struct AcceptingAudit;
impl ExecutionAudit for AcceptingAudit {
    fn record(&self, _record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

async fn finish_turn(
    agent: &Agent,
) -> Result<Result<ExecutionOutcome, AgentError>, tokio::time::error::Elapsed> {
    timeout(
        Duration::from_secs(20),
        agent.invoke(prompt("write"), Submitter::owner(close_action())),
    )
    .await
}

/// A remembered allow must not start the tool before the permission-review
/// hook refuses it. The fixture writes `fixture.txt` only when it is told to
/// allow the write.
#[tokio::test]
async fn a_review_hook_refusal_stops_a_remembered_allow_before_the_tool_starts() {
    let _slot = process_test_slot().await;
    let (root, agent) =
        agent_with_live_allow(Arc::new(RefusingReview(RefusalOutcome::Continue))).await;
    let finished = finish_turn(&agent).await;
    let wrote = root.path().join("fixture.txt").exists();
    let _ = agent.close(close_action()).await;
    assert_gone(&root, "pid");
    let finished = finished.expect("the turn did not finish");
    assert!(
        !wrote,
        "the tool started before the review hook refused it: {finished:?}"
    );
    assert!(finished.is_ok(), "{finished:?}");
}

/// The same remembered allow is sent once the hook admits the call, and the
/// tool then runs.
#[tokio::test]
async fn a_review_hook_allow_sends_the_remembered_allow() {
    let _slot = process_test_slot().await;
    let (root, agent) = agent_with_live_allow(Arc::new(AllowingReview)).await;
    let finished = finish_turn(&agent).await;
    let wrote = root.path().join("fixture.txt").exists();
    let _ = agent.close(close_action()).await;
    assert_gone(&root, "pid");
    let finished = finished.expect("the turn did not finish");
    assert!(finished.is_ok(), "{finished:?}");
    assert!(wrote);
}

/// The review stream repeats the refusal that was already saved when the turn
/// was withdrawn. It is saved once, and the turn ends as one that was stopped.
#[tokio::test]
async fn a_review_hook_refusal_that_ends_the_turn_is_saved_once() {
    let _slot = process_test_slot().await;
    let (root, agent) =
        agent_with_live_allow(Arc::new(RefusingReview(RefusalOutcome::EndTurn))).await;
    let finished = finish_turn(&agent).await;
    let snapshot = agent.session_manager().snapshot().await.unwrap();
    let refused = snapshot.invocations[0]
        .events
        .iter()
        .filter(|event| matches!(event.update(), ExecutionUpdate::PermissionCancelled(_)))
        .count();
    let owed = agent.owed_turns().await;
    let next = timeout(
        Duration::from_secs(20),
        agent.invoke(prompt("next"), Submitter::owner(close_action())),
    )
    .await;
    let _ = agent.close(close_action()).await;
    assert_gone(&root, "pid");
    assert_eq!(finished.unwrap(), Ok(ExecutionOutcome::Cancelled));
    assert_eq!(refused, 1);
    assert!(owed.is_empty());
    assert!(next.unwrap().is_ok());
}

/// Nessa's own rule for a chat's history. No person's rule is stored, and the
/// turn is the owner's or somebody else's.
struct OwnHistoryRules {
    owner: bool,
    asked: Mutex<Vec<(String, ReviewedCall)>>,
}

impl PermissionRules for OwnHistoryRules {
    fn settle(
        &self,
        _: PermissionCaller,
        _: &str,
        _: &str,
        _: RuleSubject<'_>,
    ) -> Option<SettledRule> {
        None
    }
    fn settle_own_call(
        &self,
        conversation: &str,
        execution: &ExecutionId,
        _: &str,
        source: &str,
        call: &ReviewedCall,
    ) -> Option<SettledRule> {
        assert_eq!(source, "claude");
        self.asked.lock().unwrap().push((
            format!("{conversation}/{}", execution.as_str()),
            call.clone(),
        ));
        Some(SettledRule::new(
            ApprovalRuleReference::new("nessa.own-history", "1", attribution().actor().clone())
                .unwrap(),
            PermissionEffect::Allow,
        ))
    }
    fn offers_remember(&self, _: &str, _: &ExecutionId) -> bool {
        self.owner
    }
    fn arm(&self, _: &str, _: &ExecutionId, _: TurnStanding) {}
    fn answerer(&self, _: &str, _: &ExecutionId, _: &str) -> Option<PermissionCaller> {
        None
    }
    fn remember(&self, _: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
        Err(RememberError::Refused)
    }
}

/// The read is allowed with nobody answering, in anybody's turn, and once a
/// permission-review hook admitted it when there is one.
#[tokio::test]
async fn spec_review_011_own_history_read_asks_nothing() {
    let _slot = process_test_slot().await;
    for (owner, hook) in [(true, false), (false, false), (true, true), (false, true)] {
        let rules = Arc::new(OwnHistoryRules {
            owner,
            asked: Mutex::new(Vec::new()),
        });
        let (root, mut config, model) = test_acp_configuration("own-history-read", 16);
        config.shutdown_grace = Duration::from_secs(2);
        config.execution_timeout = None;
        config.permission_rules = rules.clone();
        config.mcp_servers = McpServerList::fixed(vec![StdioMcpServer {
            name: "nessa-agents".into(),
            command: "/bin/stand-in".into(),
            args: vec!["mcp-relay".into(), "nessa-agents".into()],
        }]);
        let binding = AcpBinding::<Claude>::new(
            config,
            &model,
            TokenLimits::new(900, 100).unwrap(),
            Arc::new(AcceptingAudit),
        )
        .unwrap();
        let manager = SessionManager::open(
            Some(SessionId::new("own-history").unwrap()),
            Arc::new(InMemoryStorage::new()),
            Arc::new(RuntimeMessageCommitClock::new()),
        )
        .await
        .unwrap();
        let agent = attached_agent(Arc::new(binding), manager).await.unwrap();
        if hook {
            agent.add_invocation_hook(Arc::new(AllowingReview));
        }
        let finished = finish_turn(&agent).await;
        let outcome = std::fs::read_to_string(root.path().join("permission-outcome"));
        let _ = agent.close(close_action()).await;
        assert_gone(&root, "pid");
        assert_eq!(
            finished.expect("the turn did not finish"),
            Ok(ExecutionOutcome::Completed),
            "owner {owner}, hook {hook}"
        );
        assert!(outcome.unwrap().contains("approve-one"));
        let asked = rules.asked.lock().unwrap();
        assert_eq!(asked.len(), 1);
        assert!(asked[0].0.starts_with("own-history/"), "{}", asked[0].0);
        assert_eq!(asked[0].1.mcp.as_ref().unwrap().server(), "nessa-agents");
        assert_eq!(asked[0].1.mcp.as_ref().unwrap().tool(), "read_transcript");
        assert_eq!(asked[0].1.arguments_json, r#"{"limit":5}"#);
    }
}

#[tokio::test]
async fn answered_permission_emits_durable_event_after_request_with_basis_and_arrival_timestamp() {
    use nessa_agent_domain::agent_execution::tools::ToolOutcomeClass;
    use nessa_agent_ports::agent_execution::permissions::PermissionAnswerBasis;

    let _slot = process_test_slot().await;
    let (root, agent) = agent_with_live_allow(Arc::new(AllowingReview)).await;
    let finished = finish_turn(&agent).await;
    let snapshot = agent.session_manager().snapshot().await.unwrap();
    let _ = agent.close(close_action()).await;
    assert_gone(&root, "pid");
    assert_eq!(finished.unwrap(), Ok(ExecutionOutcome::Completed));

    let events = &snapshot.invocations[0].events;
    let req_index = events
        .iter()
        .position(|event| matches!(event.update(), ExecutionUpdate::PermissionRequested { .. }))
        .expect("permission requested event");
    let ans_index = events
        .iter()
        .position(|event| matches!(event.update(), ExecutionUpdate::PermissionAnswered { .. }))
        .expect("permission answered event");
    assert!(req_index < ans_index);
    let answered = &events[ans_index];
    assert!(answered.observed_at_ms().is_some());
    assert!(matches!(
        answered.update(),
        ExecutionUpdate::PermissionAnswered {
            effect: PermissionEffect::Allow,
            basis: PermissionAnswerBasis::Rule { rule_id },
            ..
        } if &**rule_id == "pr_live"
    ));

    let terminal_tool = events.iter().rev().find_map(|event| match event.update() {
        ExecutionUpdate::Tool(update) if update.outcome_class().is_some() => Some(update),
        _ => None,
    });
    if let Some(tool) = terminal_tool {
        assert_eq!(tool.outcome_class(), Some(ToolOutcomeClass::Ok));
    }
}
