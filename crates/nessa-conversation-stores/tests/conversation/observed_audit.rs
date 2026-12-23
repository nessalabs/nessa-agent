//! `ObservedExecutionAudit`: a written record is told as turn telemetry; a
//! record that failed to write is told as nothing.
use super::*;
use nessa_sdk::{
    application::agent_execution::{
        agents::AgentError,
        executions::{
            ExecutionController, LateProviderResultRecord, NativeHooksLaunchCause,
            NativeHooksLaunchRecord, QueueAdmissionRecord, QueueOrderRecord, QueueSettlementRecord,
            SessionClosureRecord, SteeringAcknowledgementRecord, UntestedVersionLaunchRecord,
        },
        permissions::{
            ActionContext, ApprovalAttribution, ApprovalBasis, CancellationOrigin,
            PermissionAnswer, PermissionAnswerDelivery, PermissionAnswerRecord,
            QuestionAnswerRecord, QuestionRefusalRecord,
        },
        tools::ToolReviewInput,
    },
    domain::agent_execution::{
        executions::{
            ExecutionId, ExecutionOutcome, InvocationKind, QueueOrderChange, SchedulingCause,
            SubmissionMode,
        },
        permissions::{
            PermissionCancellationReason, PermissionDecision, PermissionEffect, PermissionId,
            PermissionOfferPolicy, PermissionOption, PermissionOptionId, PermissionOptions,
            PermissionScope, RefusalOutcome, ReviewDecline, ReviewDeclineId, ReviewDeclineReason,
        },
        questions::{
            AgentQuestion, AnswerOption, AnswerShape, Question, QuestionCancellation,
            QuestionChoice, QuestionId, QuestionRefusalReason,
        },
        sessions::{ExecutionSession, ExecutionSessionId, SessionId},
        tools::{ToolCallId, ToolCallUpdate},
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
    let span = crate::for_stores::turn_span("00000000-0000-4000-8000-000000000001", "turn-1");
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
    let told = nessa_telemetry::testing::Told::of_process();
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
    let told = nessa_telemetry::testing::Told::of_process();
    assert!(told.about("turn=unkept").is_empty());
}

fn running(turn: &str) -> (ExecutionController, ExecutionId) {
    let execution = ExecutionId::new(turn).unwrap();
    let mut controller = ExecutionController::new(ExecutionSessionId::new("provider").unwrap());
    controller.begin_execution(execution.clone()).unwrap();
    (controller, execution)
}

fn with_an_ask(turn: &str) -> (ExecutionController, ExecutionId, PermissionId) {
    let (mut controller, execution) = running(turn);
    let ask = PermissionId::new("ask-1").unwrap();
    let allow = PermissionOption::new(
        PermissionOptionId::new("allow-once").unwrap(),
        "Allow once",
        PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request()),
    );
    let options =
        PermissionOptions::new(vec![allow.unwrap()], &PermissionOfferPolicy::once_only()).unwrap();
    let tool = ToolCallId::new("tool").unwrap();
    let title = Some("Write salaries.txt".into());
    controller
        .request_permission(
            &execution,
            ask.clone(),
            ToolCallUpdate::new(tool, title, None, None, None, None),
            ToolReviewInput {
                name: "Write".into(),
                arguments_json: "{}".into(),
            },
            options,
            None,
        )
        .unwrap();
    (controller, execution, ask)
}

fn deliveries() -> [PermissionAnswerDelivery; 3] {
    [
        PermissionAnswerDelivery::Selected,
        PermissionAnswerDelivery::Written,
        PermissionAnswerDelivery::Failed(AgentError::CleanupUncertain),
    ]
}

async fn told_after_the_end(turn: &str, records: Vec<ExecutionAuditRecord>) -> Vec<String> {
    let ended = finished(turn, Ok(ExecutionOutcome::Cancelled));
    let told = told_during(turn, [vec![ended], records].concat()).await;
    assert_eq!(told[0], "turn.stopped cause=cancelled");
    told[1..].to_vec()
}

async fn told_during(turn: &str, records: Vec<ExecutionAuditRecord>) -> Vec<String> {
    let all = [vec![admitted(turn)], records].concat();
    let told = told_in_one_run(all, &format!("turn={turn}")).await;
    let of = format!(" turn={turn} conversation={CONVERSATION}");
    let after = told.into_iter().skip(1);
    after
        .map(|line| line.strip_suffix(&of).unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn spec_devrun_010_an_answered_and_a_withdrawn_ask_are_told_in_the_run_of_their_turn() {
    let (mut controller, execution, ask) = with_an_ask("asks-1");
    let actor = ActionContext::new("owner", "credential", "request").unwrap();
    let answer = controller
        .answer_permission(PermissionAnswer {
            key: None,
            execution_id: execution,
            id: ask,
            option_id: PermissionOptionId::new("allow-once").unwrap(),
            attribution: ApprovalAttribution::new(actor, ApprovalBasis::Explicit),
        })
        .unwrap();
    let answers = deliveries().map(|delivery| {
        ExecutionAuditRecord::Answered(PermissionAnswerRecord::new(answer.clone(), delivery))
    });
    assert_eq!(
        told_during("asks-1", answers.to_vec()).await,
        [
            "ask.answered answer=allow by=person ask=ask-1",
            "ask.answer_given answer=allow by=person ask=ask-1",
            "ask.answer_not_given answer=allow by=person ask=ask-1",
        ]
    );
    let (mut controller, execution, ask) = with_an_ask("asks-2");
    let withdrawn = controller
        .cancel_permission(
            &execution,
            &ask,
            PermissionCancellationReason::provider_withdrawal(),
            CancellationOrigin::Provider,
        )
        .unwrap()
        .unwrap();
    assert_eq!(
        told_after_the_end("asks-2", vec![ExecutionAuditRecord::Cancelled(withdrawn)]).await,
        ["ask.withdrawn ask=ask-1 cause=provider_withdrawal"]
    );
}

#[tokio::test]
async fn spec_devrun_010_an_ask_nobody_saw_is_told_with_why() {
    let (controller, execution) = running("asks-3");
    let declined = controller
        .decline_review(
            &execution,
            ReviewDeclineId::new("3").unwrap(),
            ReviewDecline::new(
                Some("salaries"),
                ReviewDeclineReason::UnreadableRequest,
                RefusalOutcome::Continue,
            ),
            None,
        )
        .unwrap();
    let refused = |delivery| {
        QuestionRefusalRecord::new(
            ExecutionSessionId::new("provider").unwrap(),
            ExecutionId::new("asks-3").unwrap(),
            QuestionId::new("question-3").unwrap(),
            QuestionRefusalReason::Unsupported,
            delivery,
        )
        .unwrap()
    };
    let asks = deliveries().map(|delivery| {
        ExecutionAuditRecord::ReviewDeclined(declined.clone().with_delivery(delivery))
    });
    let questions =
        deliveries().map(|delivery| ExecutionAuditRecord::QuestionRefused(refused(delivery)));
    assert_eq!(
        told_during("asks-3", [asks, questions].concat()).await,
        [
            "ask.not_shown cause=unreadable_request ask=3",
            "ask.refusal_given cause=unreadable_request ask=3",
            "ask.refusal_not_given cause=unreadable_request ask=3",
            "question.not_shown cause=unsupported question=question-3",
            "question.refusal_given cause=unsupported question=question-3",
            "question.refusal_not_given cause=unsupported question=question-3",
        ]
    );
}

#[tokio::test]
async fn spec_devrun_010_a_question_is_told_with_how_it_ended_and_never_the_answer() {
    let (mut controller, execution) = running("asks-4");
    let question = Question::new(
        "place",
        "Where to?",
        None,
        AnswerShape::One,
        vec![AnswerOption::new("staging", "Staging", None).unwrap()],
        None,
        true,
    );
    let admitted = controller
        .ask_question(
            &execution,
            QuestionId::new("question-4").unwrap(),
            AgentQuestion::new("Where to?", vec![question.unwrap()]).unwrap(),
        )
        .unwrap();
    let actor = ActionContext::new("owner", "credential", "request").unwrap();
    let choice = QuestionChoice::new("place", vec!["staging".into()], None).unwrap();
    let ended = |choices, delivery| {
        QuestionAnswerRecord::chosen(admitted.clone(), choices, actor.clone(), delivery).unwrap()
    };
    let [selected, written, failed] = deliveries();
    let withdrawn = QuestionAnswerRecord::ended(
        admitted.clone(),
        QuestionCancellation::ExecutionFinished,
        PermissionAnswerDelivery::Written,
    );
    let records = vec![
        ended(Some(vec![choice]), selected),
        ended(None, written),
        ended(None, failed),
        withdrawn,
    ];
    let records = records
        .into_iter()
        .map(ExecutionAuditRecord::QuestionAnswered);
    assert_eq!(
        told_during("asks-4", records.collect()).await,
        [
            "question.ended outcome=answered question=question-4",
            "question.end_given outcome=declined question=question-4",
            "question.end_not_given outcome=declined question=question-4",
            "question.end_given outcome=withdrawn cause=execution_finished question=question-4",
        ]
    );
}

#[tokio::test]
async fn spec_devrun_010_what_the_agent_does_beside_its_turns_is_told() {
    let actor = || ActionContext::new("owner", "credential", "request").unwrap();
    let conversation = || SessionId::new(CONVERSATION).unwrap();
    let mut session = ExecutionSession::new(ExecutionSessionId::new("provider").unwrap());
    let closed = session
        .close(PermissionCancellationReason::session_closed())
        .unwrap()
        .into_parts()
        .0
        .unwrap();
    let turn = |turn| ExecutionId::new(turn).unwrap();
    let reordered = QueueOrderChange::new(
        vec![
            (turn("first"), InvocationKind::Queued),
            (turn("second"), InvocationKind::Queued),
        ],
        vec![turn("second"), turn("first")],
    );
    let of = Some(CONVERSATION.to_owned());
    let records = [
        ExecutionAuditRecord::SessionClosed(
            SessionClosureRecord::new(closed, CancellationOrigin::Client(actor())).unwrap(),
        ),
        ExecutionAuditRecord::QueueReordered(QueueOrderRecord::caller_requested(
            conversation(),
            reordered.unwrap(),
            actor(),
        )),
        ExecutionAuditRecord::NativeHooksLaunch(NativeHooksLaunchRecord::new(
            of.clone(),
            7,
            "codex",
            true,
            NativeHooksLaunchCause::Open,
            false,
        )),
        ExecutionAuditRecord::UntestedVersionLaunch(UntestedVersionLaunchRecord::new(
            of,
            4,
            "opencode".into(),
            "1.19.0".into(),
            "1.18.31".into(),
            NativeHooksLaunchCause::Restart,
        )),
    ];
    let (audit, ..) = observed(true);
    let told = nessa_telemetry::testing::told_lines_in(async {
        for record in records {
            audit.record(record).await.unwrap();
        }
    })
    .await;
    assert_eq!(
        told,
        [
            "conversation.agent_closed cause=session_closed".to_owned(),
            format!("conversation.queue_reorder_requested conversation={CONVERSATION} request=request"),
            format!("agent.launching agent=codex hooks=on cause=open conversation={CONVERSATION}"),
            format!("agent.launching_untested_version agent=opencode cause=restart conversation={CONVERSATION}"),
        ]
    );
}

#[tokio::test]
async fn spec_devrun_010_a_result_after_the_end_is_told_as_late() {
    let late = |result| {
        ExecutionAuditRecord::LateProviderResult(LateProviderResultRecord::new(
            ExecutionSessionId::new("provider").unwrap(),
            ExecutionId::new("late-1").unwrap(),
            result,
        ))
    };
    let records = vec![
        late(Ok(ExecutionOutcome::Completed)),
        late(Err(AgentError::CleanupUncertain)),
    ];
    assert_eq!(
        told_after_the_end("late-1", records).await,
        [
            "turn.result_came_late outcome=completed",
            "turn.result_came_late outcome=failed",
        ]
    );
}

#[test]
fn an_ended_turn_is_kept_for_its_last_events_unless_two_conversations_used_its_id() {
    let mut admitted = Admitted::default();
    let run = || Run::of_work("turn");
    admitted.remember("a", "same", run());
    admitted.finished("same").unwrap();
    assert_eq!(admitted.running_or_ended("same").unwrap().0, "a");
    admitted.remember("a", "same", run());
    assert_eq!(admitted.running_or_ended("same").unwrap().0, "a");
    admitted.remember("b", "same", run());
    assert!(admitted.running_or_ended("same").is_none());
    for turn in 0..=MOST_ENDED {
        let turn = format!("turn-{turn}");
        admitted.remember("a", &turn, run());
        admitted.finished(&turn).unwrap();
    }
    assert_eq!(admitted.ended.len(), MOST_ENDED);
    assert!(admitted.running_or_ended("turn-0").is_none());
}
