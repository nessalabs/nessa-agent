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

#[tokio::test]
async fn spec_devrun_010_a_turn_ends_in_the_run_that_asked_for_it_without_telemetry_too() {
    let audit =
        ObservedExecutionAudit::new(Arc::new(Audit(true)), Telemetry::default(), Arc::new(Fixed));
    let told = crate::told_facts::Told::new();
    let (first, second, elsewhere) = (told.begin(), told.begin(), told.begin());
    first.carry(audit.record(admitted("turn-1"))).await.unwrap();
    second
        .carry(audit.record(admitted("turn-2")))
        .await
        .unwrap();
    let ends = [
        finished(
            "turn-2",
            Err(PermissionCancellationReason::session_failed()),
        ),
        finished("turn-1", Ok(ExecutionOutcome::Completed)),
        finished(
            "turn-3",
            Err(PermissionCancellationReason::session_closed()),
        ),
    ];
    for end in ends {
        elsewhere.carry(audit.record(end)).await.unwrap();
    }

    let turn = |turn: &str| format!("conversation={CONVERSATION} turn={turn}");
    assert_eq!(
        told.in_run(&first),
        [
            format!("turn.admitted {} mode=queued", turn("turn-1")),
            format!("turn.finished outcome=completed turn=turn-1 conversation={CONVERSATION}"),
        ]
    );
    assert_eq!(
        told.in_run(&second),
        [
            format!("turn.admitted {} mode=queued", turn("turn-2")),
            format!("turn.failed cause=session_failed turn=turn-2 conversation={CONVERSATION}"),
        ]
    );
    assert_eq!(
        told.in_run(&elsewhere),
        ["turn.stopped cause=session_closed turn=turn-3"]
    );
}

#[tokio::test]
async fn spec_devrun_010_a_turn_that_never_started_ends_in_its_run_and_one_that_joined_is_told() {
    let (audit, ..) = observed(true);
    let told = crate::told_facts::Told::new();
    let (asked, elsewhere) = (told.begin(), told.begin());
    let actor = ActionContext::new("owner", "credential", "request").unwrap();
    let conversation = SessionId::new(CONVERSATION).unwrap();
    for turn in ["turn-1", "turn-2"] {
        asked.carry(audit.record(admitted(turn))).await.unwrap();
    }
    let ends = [
        ExecutionAuditRecord::QueueSettled(records().1),
        ExecutionAuditRecord::QueueSettled(
            QueueSettlementRecord::cancelled(
                conversation.clone(),
                ExecutionId::new("turn-2").unwrap(),
                InvocationKind::Queued,
                None,
                SchedulingCause::SessionClosed,
                actor.clone(),
                Some(actor.clone()),
            )
            .unwrap(),
        ),
        ExecutionAuditRecord::SteeringAcknowledged(
            SteeringAcknowledgementRecord::provider_acknowledged(
                conversation,
                ExecutionId::new("turn-3").unwrap(),
                ExecutionId::new("turn-0").unwrap(),
                actor,
            ),
        ),
    ];
    for end in ends {
        elsewhere.carry(audit.record(end)).await.unwrap();
    }

    let of = format!("conversation={CONVERSATION}");
    assert_eq!(
        told.in_run(&asked)[2..],
        [
            format!("turn.failed {of} turn=turn-1 cause=dispatch_failed"),
            format!("turn.cancelled {of} turn=turn-2 cause=session_closed"),
        ]
    );
    assert_eq!(
        told.in_run(&elsewhere),
        [format!(
            "turn.joined_running_one {of} turn=turn-3 running=turn-0"
        )]
    );
}

#[tokio::test]
async fn spec_devrun_010_a_turn_a_person_stopped_did_not_finish_and_a_resumed_one_has_an_id() {
    let (audit, ..) = observed(true);
    let resumed = format!("resume-1-{}", "ab".repeat(32));
    let told = crate::told_facts::told_in(async {
        audit.record(admitted(&resumed)).await.unwrap();
        let stopped = finished(&resumed, Ok(ExecutionOutcome::Cancelled));
        audit.record(stopped).await.unwrap();
    })
    .await;
    let turn = format!("turn=resume-1-{}a", "ab".repeat(15));
    assert_eq!(
        told,
        [
            format!("turn.admitted conversation={CONVERSATION} {turn} mode=queued"),
            format!("turn.stopped cause=cancelled {turn} conversation={CONVERSATION}"),
        ]
    );
}

#[tokio::test]
async fn spec_devrun_010_a_turn_whose_record_failed_is_not_told() {
    let (audit, ..) = observed(false);
    let told = crate::told_facts::told_in(async {
        audit.record(admitted("turn-1")).await.unwrap_err();
    })
    .await;
    assert!(told.is_empty());
}
