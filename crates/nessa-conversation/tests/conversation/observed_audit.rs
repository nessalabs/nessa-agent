//! `ObservedExecutionAudit`: a written record is told as turn telemetry; a
//! record that failed to write is told as nothing.
use super::*;
use nessa_sdk::{
    application::agent_execution::{
        agents::AgentError,
        executions::{
            ExecutionController, QueueAdmissionRecord, QueueSettlementRecord,
            SteeringAcknowledgementRecord,
        },
        permissions::{ActionContext, CancellationOrigin},
    },
    domain::agent_execution::{
        executions::{
            ExecutionId, ExecutionOutcome, InvocationKind, SchedulingCause, SubmissionMode,
        },
        permissions::PermissionCancellationReason,
        sessions::{ExecutionSessionId, SessionId},
    },
};
use nessa_telemetry::{Shape, Sink};
use std::{
    sync::Mutex,
    time::{Duration, SystemTime},
};

#[derive(Default)]
struct Kept(Mutex<Vec<Event>>);
struct Recording(Arc<Kept>);
impl Sink for Recording {
    fn emit(&self, event: &Event) {
        self.0 .0.lock().unwrap().push(event.clone());
    }
}

struct Audit(bool);
impl ExecutionAudit for Audit {
    fn record(&self, _: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        let ok = self.0;
        Box::pin(async move {
            if ok {
                Ok(())
            } else {
                Err(AgentError::AuditFailure)
            }
        })
    }
}

struct Fixed;
impl Clock for Fixed {
    fn unix_seconds(&self) -> u64 {
        7
    }
    fn unix_milliseconds(&self) -> u64 {
        7_000
    }
}

fn records() -> (QueueAdmissionRecord, QueueSettlementRecord) {
    let session = SessionId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let execution = ExecutionId::new("turn-1").unwrap();
    let actor = ActionContext::new("owner", "credential", "request").unwrap();
    (
        QueueAdmissionRecord::submitted(
            session.clone(),
            execution.clone(),
            SubmissionMode::Queued,
            actor.clone(),
        ),
        QueueSettlementRecord::automatic_attachment_failed(
            session,
            execution,
            InvocationKind::Queued,
            None,
            actor,
        )
        .unwrap(),
    )
}

fn observed(written: bool) -> (ObservedExecutionAudit, Telemetry, Arc<Kept>) {
    let kept = Arc::new(Kept::default());
    let telemetry = Telemetry::new(vec![Box::new(Recording(kept.clone()))], 8).unwrap();
    (
        ObservedExecutionAudit::new(Arc::new(Audit(written)), telemetry.clone(), Arc::new(Fixed)),
        telemetry,
        kept,
    )
}

#[tokio::test]
async fn a_written_admission_and_settlement_are_told_inside_the_turn() {
    let (audit, telemetry, kept) = observed(true);
    let (admitted, settled) = records();
    audit
        .record(ExecutionAuditRecord::QueueAdmitted(admitted))
        .await
        .unwrap();
    audit
        .record(ExecutionAuditRecord::QueueSettled(settled))
        .await
        .unwrap();
    assert!(telemetry.flush(Duration::from_secs(5)));
    let events = kept.0.lock().unwrap().clone();
    let span = crate::application::turn_telemetry::turn_span(
        "00000000-0000-4000-8000-000000000001",
        "turn-1",
    );
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].name(), "nessa.turn.admitted");
    assert_eq!(
        events[0].shape(),
        &Shape::Point {
            within: Some(span.clone())
        }
    );
    assert_eq!(
        events[0].at(),
        SystemTime::UNIX_EPOCH + Duration::from_millis(7_000)
    );
    assert_eq!(events[1].shape(), &Shape::SpanEnd { span });
    let outcome: Vec<_> = events[1]
        .attributes()
        .iter()
        .map(|(key, value)| (key.to_owned(), value.clone()))
        .collect();
    assert!(outcome.contains(&("nessa.turn.outcome".into(), "settled".into())));
    assert!(outcome.contains(&("nessa.turn.cause".into(), "dispatch_failed".into())));
}

#[tokio::test]
async fn a_failed_write_emits_nothing() {
    let (audit, telemetry, kept) = observed(false);
    let (admitted, _) = records();
    assert!(matches!(
        audit
            .record(ExecutionAuditRecord::QueueAdmitted(admitted))
            .await,
        Err(AgentError::AuditFailure)
    ));
    assert!(telemetry.flush(Duration::from_secs(5)));
    assert!(kept.0.lock().unwrap().is_empty());
}

#[test]
fn a_finished_turn_ends_the_span_of_the_one_conversation_that_admitted_it() {
    let mut admitted = Admitted::default();
    admitted.remember("a", "turn-1", Run::here());
    assert_eq!(admitted.finished("turn-1").unwrap().0, "a");
    // Told once: a second Finished for it ends nothing.
    assert!(admitted.finished("turn-1").is_none());
    // Never admitted here (say, before a restart): nothing to end.
    assert!(admitted.finished("turn-2").is_none());
}

#[test]
fn two_conversations_running_one_execution_id_end_neither_span_rather_than_the_wrong_one() {
    let mut admitted = Admitted::default();
    admitted.remember("a", "same", Run::here());
    admitted.remember("b", "same", Run::here());
    assert!(admitted.finished("same").is_none());
    // Once one has ended by its own queue record, the other is told apart.
    admitted.forget("a", "same");
    assert_eq!(admitted.finished("same").unwrap().0, "b");
}

#[test]
fn past_its_bound_the_oldest_admission_is_forgotten() {
    let mut admitted = Admitted::default();
    for turn in 0..=MOST_REMEMBERED {
        admitted.remember("a", &format!("turn-{turn}"), Run::here());
    }
    assert!(admitted.finished("turn-0").is_none());
    let newest = admitted.finished(&format!("turn-{MOST_REMEMBERED}"));
    assert_eq!(newest.unwrap().0, "a");
    assert!(admitted.order.len() <= MOST_REMEMBERED);
}

const CONVERSATION: &str = "00000000-0000-4000-8000-000000000001";

fn finished(
    turn: &str,
    result: Result<ExecutionOutcome, PermissionCancellationReason>,
) -> ExecutionAuditRecord {
    let execution = ExecutionId::new(turn).unwrap();
    let mut controller = ExecutionController::new(ExecutionSessionId::new("provider").unwrap());
    controller.begin_execution(execution.clone()).unwrap();
    if let Err(reason) = &result {
        let _ = controller
            .close(reason.clone(), CancellationOrigin::Runtime)
            .unwrap();
    }
    let records = controller.finish_execution(&execution, result).unwrap();
    records.into_iter().next().unwrap()
}

fn admitted(turn: &str) -> ExecutionAuditRecord {
    ExecutionAuditRecord::QueueAdmitted(QueueAdmissionRecord::submitted(
        SessionId::new(CONVERSATION).unwrap(),
        ExecutionId::new(turn).unwrap(),
        SubmissionMode::Queued,
        ActionContext::new("owner", "credential", "request").unwrap(),
    ))
}

async fn told_in_one_run(records: Vec<ExecutionAuditRecord>, part: &str) -> Vec<String> {
    let audit =
        ObservedExecutionAudit::new(Arc::new(Audit(true)), Telemetry::default(), Arc::new(Fixed));
    let told = crate::told_facts::Told::of_process();
    let requested = told.begin();
    for record in records {
        requested.carry(audit.record(record)).await.unwrap();
    }
    assert!(told.in_run(&requested).is_empty());
    let lines = told.about(part);
    assert!(lines.iter().all(|(run, _)| *run == lines[0].0));
    lines.into_iter().map(|(_, line)| line).collect()
}

#[tokio::test]
async fn spec_devrun_010_a_turn_has_one_run_of_its_own_to_its_end_without_telemetry_too() {
    let failed = PermissionCancellationReason::session_failed();
    let closed = PermissionCancellationReason::session_closed();
    let ends = [
        (
            "own-1",
            Ok(ExecutionOutcome::Completed),
            "turn.finished outcome=completed",
        ),
        (
            "own-2",
            Ok(ExecutionOutcome::Cancelled),
            "turn.stopped cause=cancelled",
        ),
        ("own-3", Err(failed), "turn.failed cause=session_failed"),
        ("own-4", Err(closed), "turn.stopped cause=session_closed"),
    ];
    for (turn, result, ended) in ends {
        let records = vec![admitted(turn), finished(turn, result)];
        assert_eq!(
            told_in_one_run(records, &format!("turn={turn}")).await,
            [
                format!("turn.admitted conversation={CONVERSATION} turn={turn} mode=queued"),
                format!("{ended} turn={turn} conversation={CONVERSATION}"),
            ]
        );
    }
    assert_eq!(
        told_in_one_run(
            vec![finished("own-5", Ok(ExecutionOutcome::Completed))],
            "turn=own-5"
        )
        .await,
        ["turn.finished outcome=completed turn=own-5"]
    );
}

#[tokio::test]
async fn spec_devrun_010_a_turn_that_never_started_or_joined_another_is_told() {
    let actor = ActionContext::new("owner", "credential", "request").unwrap();
    let conversation = SessionId::new(CONVERSATION).unwrap();
    let queued = |turn: &str| {
        (
            conversation.clone(),
            ExecutionId::new(turn).unwrap(),
            InvocationKind::Queued,
        )
    };
    let (of, turn, kind) = queued("not-1");
    let failed =
        QueueSettlementRecord::automatic_attachment_failed(of, turn, kind, None, actor.clone());
    let (of, turn, kind) = queued("not-2");
    let cause = SchedulingCause::SessionClosed;
    let by = Some(actor.clone());
    let cancelled =
        QueueSettlementRecord::cancelled(of, turn, kind, None, cause, actor.clone(), by);
    let joined = SteeringAcknowledgementRecord::provider_acknowledged(
        conversation,
        ExecutionId::new("not-3").unwrap(),
        ExecutionId::new("not-0").unwrap(),
        actor,
    );
    let of = format!("conversation={CONVERSATION}");
    for (record, turn, line) in [
        (
            ExecutionAuditRecord::QueueSettled(failed.unwrap()),
            "not-1",
            format!("turn.failed {of} turn=not-1 cause=dispatch_failed"),
        ),
        (
            ExecutionAuditRecord::QueueSettled(cancelled.unwrap()),
            "not-2",
            format!("turn.cancelled {of} turn=not-2 cause=session_closed"),
        ),
    ] {
        assert_eq!(
            told_in_one_run(vec![admitted(turn), record], &format!("turn={turn}")).await,
            [format!("turn.admitted {of} turn={turn} mode=queued"), line]
        );
    }
    assert_eq!(
        told_in_one_run(
            vec![ExecutionAuditRecord::SteeringAcknowledged(joined)],
            "turn=not-3"
        )
        .await,
        [format!(
            "turn.joined_running_one {of} turn=not-3 running=not-0"
        )]
    );
}

#[tokio::test]
async fn spec_devrun_010_a_long_id_is_told_short_and_the_same_each_time() {
    let resumed = format!("resume-1-{}", "ab".repeat(32));
    let short = crate::infrastructure::evidence_record::told_id(&resumed).into_owned();
    assert_eq!(short.len(), "long-".len() + 16);
    let records = vec![
        admitted(&resumed),
        finished(&resumed, Ok(ExecutionOutcome::Completed)),
    ];
    assert_eq!(
        told_in_one_run(records, &format!("turn={short}"))
            .await
            .len(),
        2
    );
}

#[tokio::test]
async fn spec_devrun_010_a_turn_whose_record_failed_is_not_told() {
    let (audit, ..) = observed(false);
    audit.record(admitted("unkept")).await.unwrap_err();
    let told = crate::told_facts::Told::of_process();
    assert!(told.about("turn=unkept").is_empty());
}
