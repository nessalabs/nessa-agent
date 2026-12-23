//! What every agent program keeps to, run on the stand-in and on each real one.
//!
//! ```text
//! agent_program_contract ──program(Conduct)──▶ StandInAgent            (this crate)
//!                                          └─▶ every AcpProgram        (nessa-acp)
//! ```
#![deny(missing_docs)]

use super::{
    stand_in::{Conduct, WORKING},
    AgentProvider, CleanupReport, ExecutionReport, InputFileFuture, InputFileResolver,
    NativeExecutionHandoff, ObservationFailureCause, OpenedProviderSession, ProviderExecutionReply,
    ProviderOpenRequest, ProviderSession, ProviderSessionState, SessionCloseRequest,
};
use crate::agent_execution::{
    agents::AgentError,
    executions::{ExecutionRequest, ExecutionUpdate},
    permissions::ActionContext,
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, ExecutionOutcome, MessageChunk},
    prompts::{PromptText, UploadedFileReference, UserMessage},
    sessions::ExecutionSessionId,
};
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use std::{
    future::Future,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

/// Makes one agent program that does `conduct` with every turn.
pub trait ProgramHarness: Sync {
    /// A fresh program. The harness keeps what it needs to run.
    fn program(&self, conduct: Conduct) -> Arc<dyn AgentProvider>;
}

/// Every case an agent program keeps to.
///
/// # Panics
/// When the program breaks one of them.
pub async fn agent_program_contract(harness: &dyn ProgramHarness) {
    turns_are_answered_in_order(harness).await;
    a_refused_handoff_sends_nothing(harness).await;
    a_turn_still_being_prepared_is_given_up(harness).await;
    a_closed_context_comes_back(harness).await;
    a_running_turn_ends_with_the_close(harness).await;
    a_cancelled_turn_leaves_the_session_running(harness).await;
    an_idle_failure_is_told_once(harness).await;
    a_turn_given_up_tells_the_next_one(harness).await;
    a_dropped_end_ends_the_agent(harness).await;
    a_broken_agent_never_looks_finished(harness).await;
}

const PATIENCE: Duration = Duration::from_secs(20);

async fn promptly<T>(what: &str, future: impl Future<Output = T>) -> T {
    nessa_timer::clock::timeout(PATIENCE, future)
        .await
        .unwrap_or_else(|_| panic!("{what} did not happen"))
}

fn turn(program: &dyn AgentProvider, text: &str) -> ExecutionRequest {
    ExecutionRequest {
        execution_id: ExecutionId::new(text).expect("a valid execution id"),
        user_message: UserMessage::text_only(PromptText::new(text).expect("a valid prompt")),
        estimated_input_tokens: 10,
        reserved_output_tokens: program.capabilities().limits().max_output(),
    }
}

fn close() -> SessionCloseRequest {
    SessionCloseRequest::Explicit(
        ActionContext::new("contract", "contract", "close").expect("a valid action"),
    )
}

fn accepted() -> NativeExecutionHandoff {
    Arc::new(|| Ok(()))
}

async fn open(
    program: &dyn AgentProvider,
    restore: Option<ExecutionSessionId>,
) -> OpenedProviderSession {
    promptly(
        "the opening",
        program.open(ProviderOpenRequest::without_startup_control(restore)),
    )
    .await
    .unwrap_or_else(|error| panic!("the program opens: {:?}", error.cause()))
}

async fn next(opened: &mut OpenedProviderSession) -> (ExecutionId, ExecutionUpdate) {
    let event = promptly("the next event", opened.events.next())
        .await
        .expect("the events can be read")
        .expect("another event");
    (event.execution_id().clone(), event.into_update())
}

async fn answers(program: &dyn AgentProvider, opened: &mut OpenedProviderSession, text: &str) {
    let input = turn(program, text);
    let id = input.execution_id.clone();
    let handed_over = Arc::new(AtomicUsize::new(0));
    let counted = handed_over.clone();
    let reply = promptly(
        "the answer",
        opened.session.execute(
            input,
            Arc::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }),
        ),
    )
    .await;
    let ProviderExecutionReply::Finished(report) = reply else {
        panic!("the turn ran, got {reply:?}");
    };
    assert_eq!(report.session_state(), &ProviderSessionState::Usable);
    assert_eq!(
        report.provider_result(),
        Some(&Ok(ExecutionOutcome::Completed))
    );
    assert!(handed_over.load(Ordering::SeqCst) > 0);
    assert_eq!(
        next(opened).await,
        (
            id.clone(),
            ExecutionUpdate::Message(MessageChunk::text(text))
        )
    );
    assert_eq!(
        next(opened).await,
        (id, ExecutionUpdate::Finished(ExecutionOutcome::Completed))
    );
}

async fn closes(session: &ProviderSession) {
    closes_for(session, close()).await;
}

async fn closes_for(session: &ProviderSession, request: SessionCloseRequest) {
    let failure = match request {
        SessionCloseRequest::DeadlineExceeded => Some(AgentError::Deadline),
        SessionCloseRequest::ExecutionFailed | SessionCloseRequest::SessionFailed => {
            Some(AgentError::Closed)
        }
        _ => None,
    };
    let first = promptly("the close", session.shutdown(request)).await;
    has_cleaned_up(&first, failure.as_ref(), "the close");
    let again = promptly("the second close", session.shutdown(close())).await;
    assert_eq!(again, first);
}

fn has_cleaned_up(report: &CleanupReport, failure: Option<&AgentError>, case: &str) {
    assert!(report.is_confirmed(), "{case}: {report:?}");
    assert_eq!(report.audit(), &Ok(()), "{case}");
    assert_eq!(report.operation_failure(), failure, "{case}");
}

fn cleanup(report: &ExecutionReport) -> &CleanupReport {
    match report.session_state() {
        ProviderSessionState::CleanupReported(cleanup) => cleanup,
        state => panic!("the turn says its agent was cleaned up, got {state:?}"),
    }
}

async fn fails_with(
    opened: &mut OpenedProviderSession,
    error: &AgentError,
    cause: ObservationFailureCause,
) {
    let failure = promptly("the failure of the events", opened.events.next())
        .await
        .expect_err("the events say why the turn failed");
    assert_eq!((failure.error(), failure.cause()), (error, cause));
}

async fn says_nothing_more(opened: &mut OpenedProviderSession) {
    for _ in 0..2 {
        let end = promptly("the end of the events", opened.events.next()).await;
        assert_eq!(end, Ok(None));
    }
}

async fn turns_are_answered_in_order(harness: &dyn ProgramHarness) {
    let program = harness.program(Conduct::Answers);
    let mut opened = open(program.as_ref(), None).await;
    assert_eq!(&opened.session.capabilities(), program.capabilities());
    answers(program.as_ref(), &mut opened, "first").await;
    answers(program.as_ref(), &mut opened, "second").await;
    closes(&opened.session).await;
}

async fn a_refused_handoff_sends_nothing(harness: &dyn ProgramHarness) {
    let program = harness.program(Conduct::Answers);
    let mut opened = open(program.as_ref(), None).await;
    let reply = promptly(
        "the refusal",
        opened.session.execute(
            turn(program.as_ref(), "refused"),
            Arc::new(|| Err(AgentError::StalePermission)),
        ),
    )
    .await;
    assert_eq!(
        reply,
        ProviderExecutionReply::Rejected(AgentError::StalePermission)
    );
    answers(program.as_ref(), &mut opened, "after a refusal").await;
    closes(&opened.session).await;
}

/// Files that never arrive.
struct NeverReady(tokio::sync::Notify);

impl InputFileResolver for NeverReady {
    fn resolve(&self, _: ExecutionId, _: Vec<UploadedFileReference>) -> InputFileFuture<'_> {
        self.0.notify_one();
        Box::pin(std::future::pending())
    }
}

fn turn_with_a_file(program: &dyn AgentProvider, text: &str) -> ExecutionRequest {
    let file = UploadedFileReference::new(
        Sha256Digest::from_bytes([9; 32]),
        MediaType::parse("text/plain").expect("a valid type"),
        4,
        "notes.txt".into(),
    )
    .expect("a valid file");
    ExecutionRequest {
        user_message: UserMessage::new(
            Some(PromptText::new(text).expect("a valid prompt")),
            Vec::new(),
            Vec::new(),
            vec![file],
        )
        .expect("a valid message"),
        ..turn(program, text)
    }
}

async fn a_turn_still_being_prepared_is_given_up(harness: &dyn ProgramHarness) {
    let program = harness.program(Conduct::Answers);
    let mut opened = open(program.as_ref(), None).await;
    let files = Arc::new(NeverReady(tokio::sync::Notify::new()));
    let waiting = opened.session.clone().with_input_files(files.clone());
    let begin = |text: &'static str| {
        let (session, input) = (waiting.clone(), turn_with_a_file(program.as_ref(), text));
        tokio::spawn(async move {
            session
                .execute(input, Arc::new(|| panic!("nothing was ready to hand over")))
                .await
        })
    };

    let mut dropped = begin("dropped");
    promptly("the preparation", async {
        tokio::select! {
            () = files.0.notified() => {}
            reply = &mut dropped => panic!("the turn did not wait for its file: {reply:?}"),
        }
    })
    .await;
    dropped.abort();
    assert!(promptly("the drop", dropped).await.is_err());
    answers(program.as_ref(), &mut opened, "after a dropped turn").await;

    let mut closed = begin("closed");
    promptly("the preparation", async {
        tokio::select! {
            () = files.0.notified() => {}
            reply = &mut closed => panic!("the turn did not wait for its file: {reply:?}"),
        }
    })
    .await;
    closes(&opened.session).await;
    let reply = promptly("the end of the turn", closed)
        .await
        .expect("the turn does not panic");
    assert_eq!(reply, ProviderExecutionReply::Rejected(AgentError::Closed));
    says_nothing_more(&mut opened).await;
}

async fn a_closed_context_comes_back(harness: &dyn ProgramHarness) {
    let program = harness.program(Conduct::Answers);
    let mut opened = open(program.as_ref(), None).await;
    let id = opened.session.id().clone();
    answers(program.as_ref(), &mut opened, "before").await;
    closes(&opened.session).await;
    says_nothing_more(&mut opened).await;
    answers(program.as_ref(), &mut opened, "on the same session").await;
    closes(&opened.session).await;
    drop(opened);

    let mut again = open(program.as_ref(), Some(id.clone())).await;
    assert_eq!(again.session.id(), &id);
    answers(program.as_ref(), &mut again, "after").await;
    closes(&again.session).await;
}

async fn a_running_turn_ends_with_the_close(harness: &dyn ProgramHarness) {
    for (request, failure) in [
        (close(), None),
        (SessionCloseRequest::PolicyRefusal, None),
        (SessionCloseRequest::EventConsumerDropped, None),
        (SessionCloseRequest::SessionHandlesDropped, None),
        (
            SessionCloseRequest::ExecutionFailed,
            Some((AgentError::Closed, ObservationFailureCause::ExecutionFailed)),
        ),
        (
            SessionCloseRequest::SessionFailed,
            Some((AgentError::Closed, ObservationFailureCause::ExecutionFailed)),
        ),
        (
            SessionCloseRequest::DeadlineExceeded,
            Some((
                AgentError::Deadline,
                ObservationFailureCause::DeadlineExceeded,
            )),
        ),
    ] {
        let program = harness.program(Conduct::Stalls);
        let mut opened = open(program.as_ref(), None).await;
        let session = opened.session.clone();
        let input = turn(program.as_ref(), "running");
        let id = input.execution_id.clone();
        let running = tokio::spawn(async move { session.execute(input, accepted()).await });
        assert_eq!(
            next(&mut opened).await,
            (
                id.clone(),
                ExecutionUpdate::Message(MessageChunk::text(WORKING))
            )
        );

        let second = promptly(
            "the refusal of a second turn",
            opened
                .session
                .execute(turn(program.as_ref(), "second"), accepted()),
        )
        .await;
        assert_eq!(second, ProviderExecutionReply::Rejected(AgentError::Busy));

        closes_for(&opened.session, request.clone()).await;
        let reply = promptly("the end of the turn", running)
            .await
            .expect("the turn does not panic");
        let ProviderExecutionReply::Finished(report) = reply else {
            panic!("{request:?}: the turn had started, got {reply:?}");
        };
        let told = failure.as_ref().map(|(error, _)| error);
        assert_eq!(
            report.provider_result(),
            Some(&Ok(ExecutionOutcome::Cancelled)),
            "{request:?}"
        );
        assert_eq!(report.failure(), told, "{request:?}");
        has_cleaned_up(cleanup(&report), told, &format!("{request:?}"));
        let Some((error, cause)) = failure else {
            assert_eq!(report.into_result(), Ok(ExecutionOutcome::Cancelled));
            assert_eq!(
                next(&mut opened).await,
                (id, ExecutionUpdate::Finished(ExecutionOutcome::Cancelled)),
                "{request:?}"
            );
            says_nothing_more(&mut opened).await;
            continue;
        };
        let error = AgentError::ExecutionObservation {
            error: Box::new(error),
            execution_result: Some(Box::new(Ok(ExecutionOutcome::Cancelled))),
        };
        assert_eq!(report.into_result(), Err(error.clone()), "{request:?}");
        fails_with(&mut opened, &error, cause).await;
        says_nothing_more(&mut opened).await;
    }
}

async fn a_cancelled_turn_leaves_the_session_running(harness: &dyn ProgramHarness) {
    let program = harness.program(Conduct::Stalls);
    let mut opened = open(program.as_ref(), None).await;
    assert!(opened.session.supports_turn_cancel());
    for text in ["one", "two"] {
        let session = opened.session.clone();
        let input = turn(program.as_ref(), text);
        let id = input.execution_id.clone();
        let running = tokio::spawn(async move { session.execute(input, accepted()).await });
        assert_eq!(
            next(&mut opened).await,
            (
                id.clone(),
                ExecutionUpdate::Message(MessageChunk::text(WORKING))
            )
        );
        let other = ExecutionId::new("another").expect("a valid execution id");
        let refused = promptly("the refusal", opened.session.cancel_turn(other))
            .await
            .expect_err("that turn is not running");
        assert_eq!(refused.session_state(), &ProviderSessionState::Usable);
        promptly("the cancel", opened.session.cancel_turn(id.clone()))
            .await
            .expect("the running turn can be cancelled");
        let reply = promptly("the end of the turn", running)
            .await
            .expect("the turn does not panic");
        let ProviderExecutionReply::Finished(report) = reply else {
            panic!("the turn had started, got {reply:?}");
        };
        assert_eq!(report.session_state(), &ProviderSessionState::Usable);
        assert_eq!(report.into_result(), Ok(ExecutionOutcome::Cancelled));
        assert_eq!(
            next(&mut opened).await,
            (id, ExecutionUpdate::Finished(ExecutionOutcome::Cancelled))
        );
    }
    closes(&opened.session).await;
}

async fn an_idle_failure_is_told_once(harness: &dyn ProgramHarness) {
    let program = harness.program(Conduct::Answers);
    for (request, error, cause) in [
        (
            SessionCloseRequest::SessionFailed,
            AgentError::Closed,
            ObservationFailureCause::ExecutionFailed,
        ),
        (
            SessionCloseRequest::DeadlineExceeded,
            AgentError::Deadline,
            ObservationFailureCause::DeadlineExceeded,
        ),
    ] {
        let mut read = open(program.as_ref(), None).await;
        closes_for(&read.session, request.clone()).await;
        fails_with(&mut read, &error, cause).await;
        says_nothing_more(&mut read).await;
        answers(program.as_ref(), &mut read, "after it was read").await;
        closes(&read.session).await;

        let mut unread = open(program.as_ref(), None).await;
        closes_for(&unread.session, request).await;
        let reply = promptly(
            "the refusal",
            unread.session.execute(
                turn(program.as_ref(), "told"),
                Arc::new(|| panic!("nothing is handed over")),
            ),
        )
        .await;
        let ProviderExecutionReply::Finished(report) = reply else {
            panic!("the turn is told of the failure, got {reply:?}");
        };
        assert_eq!(report.provider_result(), None);
        assert_eq!(report.failure(), Some(&error));
        has_cleaned_up(cleanup(&report), Some(&error), "a turn told of a failure");
        answers(program.as_ref(), &mut unread, "after it was told").await;
        closes(&unread.session).await;
    }
}

async fn a_turn_given_up_tells_the_next_one(harness: &dyn ProgramHarness) {
    let program = harness.program(Conduct::Stalls);
    let mut opened = open(program.as_ref(), None).await;
    let session = opened.session.clone();
    let input = turn(program.as_ref(), "given up");
    let running = tokio::spawn(async move { session.execute(input, accepted()).await });
    next(&mut opened).await;
    running.abort();
    assert!(promptly("the drop", running).await.is_err());
    closes_for(&opened.session, SessionCloseRequest::ExecutionFailed).await;
    let reply = promptly(
        "the refusal",
        opened.session.execute(
            turn(program.as_ref(), "told"),
            Arc::new(|| panic!("nothing is handed over")),
        ),
    )
    .await;
    assert!(
        matches!(&reply, ProviderExecutionReply::Finished(report) if report.failure().is_some()),
        "{reply:?}"
    );
    closes_after_a_failure(&opened.session).await;
}

async fn closes_after_a_failure(session: &ProviderSession) {
    let closed = promptly("the close", session.shutdown(close())).await;
    assert!(closed.is_confirmed(), "{closed:?}");
    assert!(closed.operation_failure().is_some(), "{closed:?}");
}

async fn a_dropped_end_ends_the_agent(harness: &dyn ProgramHarness) {
    let program = harness.program(Conduct::Stalls);
    let OpenedProviderSession {
        session,
        mut events,
    } = open(program.as_ref(), None).await;
    drop(session);
    let end = promptly("the end of the events", events.next()).await;
    assert_eq!(end, Ok(None));

    let mut opened = open(program.as_ref(), None).await;
    let session = opened.session.clone();
    let input = turn(program.as_ref(), "unread");
    let running = tokio::spawn(async move { session.execute(input, accepted()).await });
    next(&mut opened).await;
    let OpenedProviderSession { session, events } = opened;
    drop(events);
    let reply = promptly("the end of the turn", running)
        .await
        .expect("the turn does not panic");
    let ProviderExecutionReply::Finished(report) = reply else {
        panic!("the turn had started, got {reply:?}");
    };
    assert_eq!(report.provider_result(), None);
    assert_eq!(report.failure(), Some(&AgentError::Backpressure));
    has_cleaned_up(
        cleanup(&report),
        Some(&AgentError::Backpressure),
        "an unread turn",
    );
    drop(session);
}

async fn a_broken_agent_never_looks_finished(harness: &dyn ProgramHarness) {
    for conduct in [Conduct::Dies, Conduct::Malformed, Conduct::LosesAnswer] {
        let program = harness.program(conduct);
        let mut opened = open(program.as_ref(), None).await;
        let unread = turn(program.as_ref(), "never read");
        promptly("the turn", opened.session.execute(unread, accepted())).await;
        if conduct == Conduct::LosesAnswer {
            next(&mut opened).await;
        }
        for text in ["broken", "broken again"] {
            let input = turn(program.as_ref(), text);
            let id = input.execution_id.clone();
            let reply = promptly(
                "the end of the turn",
                opened.session.execute(input, accepted()),
            )
            .await;
            let ProviderExecutionReply::Finished(report) = reply else {
                panic!("{conduct:?}: the turn had started, got {reply:?}");
            };
            assert_eq!(report.provider_result(), None, "{conduct:?}");
            let error = report.failure().expect("the turn failed").clone();
            has_cleaned_up(cleanup(&report), Some(&error), &format!("{conduct:?}"));
            assert_eq!(report.into_result(), Err(error.clone()));
            match (conduct, &error) {
                (Conduct::Malformed, AgentError::Protocol(_))
                | (Conduct::Dies | Conduct::LosesAnswer, AgentError::Transport(_)) => {}
                (_, error) => panic!("{conduct:?}: {error:?}"),
            }
            if conduct == Conduct::LosesAnswer {
                assert_eq!(
                    next(&mut opened).await,
                    (id, ExecutionUpdate::Message(MessageChunk::text(WORKING)))
                );
            }
            fails_with(
                &mut opened,
                &error,
                ObservationFailureCause::ExecutionFailed,
            )
            .await;
        }
        says_nothing_more(&mut opened).await;
        closes_after_a_failure(&opened.session).await;
    }
}
