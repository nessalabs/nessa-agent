use super::*;
use nessa_agent_domain::agent_execution::questions::QuestionId;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_engine::agent_execution::agents::owed_turn_ids;
use nessa_agent_engine::agent_execution::providers::ApprovalMode;
use tokio::task::yield_now;

type Closing = JoinHandle<Result<AgentCloseReport, AgentError>>;

fn closer(request: &str) -> ActionContext {
    ActionContext::new("closer", "test", request).unwrap()
}

async fn closing(agent: &Agent, how: Close, who: &str) -> Closing {
    let (agent, who) = (agent.clone(), closer(who));
    let closing = tokio::spawn(async move { agent.close_report(how, who).await });
    for _ in 0..8 {
        yield_now().await;
    }
    closing
}

async fn released(closing: Closing) {
    let report = bounded(closing).await.unwrap().unwrap();
    assert!(report.cleanup().is_confirmed());
    assert_eq!(report.into_result(), Ok(CloseOutcome { forced: false }));
}

async fn takes_no_new_work(agent: &Agent) {
    let owner = || Submitter::owner(actor());
    let queued = bounded(agent.enqueue(request("late"), owner())).await;
    assert!(matches!(queued, Err(AgentError::Closed)));
    let boundary = bounded(agent.enqueue_steering(request("late"), owner())).await;
    assert!(matches!(boundary, Err(AgentError::Closed)));
    let steered = bounded(agent.steer(request("late"), owner())).await;
    assert!(matches!(steered, Err(AgentError::Closed)));
    let mode = bounded(agent.set_approval_mode(ApprovalMode::Ask, actor())).await;
    assert_eq!(mode.unwrap_err().error(), &AgentError::Closed);
    let effort =
        bounded(agent.set_effort_level(EffortLevel::new("high".into()).unwrap(), actor())).await;
    assert_eq!(effort.unwrap_err().error(), &AgentError::Busy);
    let model = Arc::new(WorkflowProvider(workflow_backend()));
    let model = bounded(agent.set_model(model, actor())).await;
    assert_eq!(model.unwrap_err().error(), &AgentError::Closed);
}

type Turn = JoinHandle<Result<ExecutionOutcome, AgentError>>;

async fn running(agent: &Agent, backend: &WorkflowBackend) -> (Turn, oneshot::Sender<()>) {
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let turn = Mode::Queued.start(agent.clone(), request("running"));
    bounded(backend.dispatched.notified()).await;
    (turn, release)
}

async fn waiting(agent: &Agent) -> Turn {
    waiting_as(agent, "waiting").await
}

async fn waiting_as(agent: &Agent, id: &str) -> Turn {
    let turn = Mode::Queued.start(agent.clone(), request(id));
    bounded(async {
        while agent.queued_ids().await.is_empty() {
            yield_now().await;
        }
    })
    .await;
    turn
}

#[tokio::test]
async fn spec_embed_007_a_waiting_close_takes_nothing_new_and_lets_the_taken_messages_finish() {
    let (agent, backend, storage) = workflow().await;
    let (first, release) = running(&agent, &backend).await;
    let second = waiting(&agent).await;
    let closing = closing(&agent, Close::WhenIdle, "idle").await;
    takes_no_new_work(&agent).await;
    assert!(backend.shutdowns.lock().unwrap().is_empty());

    release.send(()).unwrap();
    assert_eq!(
        bounded(first).await.unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    assert_eq!(
        bounded(second).await.unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    released(closing).await;
    let ids = |saved: &SessionSnapshot| {
        let ids = saved.invocations.iter();
        ids.map(|saved| saved.request.execution_id.as_str().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&storage.snapshot()), ["running", "waiting"]);
    assert_eq!(
        *backend.shutdowns.lock().unwrap(),
        [SessionCloseRequest::Explicit(closer("idle"))]
    );
}

#[tokio::test]
async fn spec_embed_007_an_idle_agent_closes_at_once() {
    let (agent, backend, _) = workflow().await;
    released(closing(&agent, Close::WhenIdle, "idle").await).await;
    assert_eq!(backend.shutdowns.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn spec_embed_007_a_review_can_be_answered_while_a_close_waits() {
    let (agent, backend, _) = workflow().await;
    let (turn, release) = running(&agent, &backend).await;
    let closing = closing(&agent, Close::WhenIdle, "idle").await;
    let answer = QuestionAnswer {
        key: None,
        actor: actor(),
        execution_id: ExecutionId::new("running").unwrap(),
        id: QuestionId::new("ask").unwrap(),
        choices: None,
    };
    let answered = bounded(agent.answer_question(answer)).await;
    assert!(matches!(answered, Err(AgentError::Unsupported(_))));
    assert_eq!(backend.question_calls.load(Ordering::SeqCst), 1);
    release.send(()).unwrap();
    assert_eq!(
        bounded(turn).await.unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    released(closing).await;
}

#[tokio::test]
async fn spec_embed_007_a_message_sent_again_is_answered_while_a_close_waits() {
    let (agent, backend, _) = workflow().await;
    let (turn, release) = running(&agent, &backend).await;
    let closing = closing(&agent, Close::WhenIdle, "idle").await;
    let again = bounded(agent.enqueue(request("running"), Submitter::owner(actor())))
        .await
        .unwrap();
    release.send(()).unwrap();
    assert_eq!(bounded(again.wait()).await, Ok(ExecutionOutcome::Completed));
    assert_eq!(
        bounded(turn).await.unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    released(closing).await;
}

#[tokio::test]
async fn spec_embed_007_a_waiting_close_goes_on_without_its_caller() {
    let (agent, backend, _) = workflow().await;
    let (turn, release) = running(&agent, &backend).await;
    let caller = closing(&agent, Close::WhenIdle, "idle").await;
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    drop(agent);
    release.send(()).unwrap();
    assert_eq!(
        bounded(turn).await.unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    let mut closed = backend.closed.subscribe();
    bounded(closed.wait_for(|closed| *closed)).await.unwrap();
    assert_eq!(
        *backend.shutdowns.lock().unwrap(),
        [SessionCloseRequest::Explicit(closer("idle"))]
    );
}

#[tokio::test]
async fn spec_embed_007_a_cutting_close_takes_over_a_waiting_one() {
    for (how, cause) in [
        (Close::Now, SchedulingCause::SessionClosed),
        (Close::ForRestart, SchedulingCause::Suspended),
    ] {
        let (agent, backend, storage) = workflow().await;
        let (_first, _release) = running(&agent, &backend).await;
        let second = waiting(&agent).await;
        let idle = closing(&agent, Close::WhenIdle, "idle").await;
        let cut = closing(&agent, how, "cut").await;
        released(cut).await;
        released(idle).await;
        assert_eq!(bounded(second).await.unwrap(), Err(AgentError::Closed));
        assert_eq!(
            *backend.shutdowns.lock().unwrap(),
            [SessionCloseRequest::Explicit(closer("cut"))]
        );
        let saved = storage.snapshot();
        let ending = saved.invocations[1].scheduling.last().unwrap();
        assert_eq!(ending.stage, InvocationStage::Cancelled);
        assert_eq!(ending.cause, cause);
        assert_eq!(ending.actor, Some(closer("cut")));

        reattach_after_explicit_close(&agent).await;
        let next = Mode::Queued.start(agent.clone(), request("next"));
        assert_eq!(
            bounded(next).await.unwrap(),
            Ok(ExecutionOutcome::Completed)
        );
        assert_eq!(backend.shutdowns.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn spec_embed_007_two_waiting_closes_are_one_close_by_the_first_caller() {
    let (agent, backend, _) = workflow().await;
    let (turn, release) = running(&agent, &backend).await;
    let first = closing(&agent, Close::WhenIdle, "first").await;
    let second = closing(&agent, Close::WhenIdle, "second").await;
    release.send(()).unwrap();
    assert_eq!(
        bounded(turn).await.unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    released(first).await;
    released(second).await;
    assert_eq!(
        *backend.shutdowns.lock().unwrap(),
        [SessionCloseRequest::Explicit(closer("first"))]
    );
}

#[tokio::test]
async fn spec_embed_007_a_waiting_close_joins_a_close_that_already_began() {
    let (agent, backend, _) = workflow().await;
    let (_release, gate) = oneshot::channel();
    *backend.steering_gate.lock().unwrap() = Some(gate);
    let (_turn, _hold) = running(&agent, &backend).await;
    let _steer = tokio::spawn({
        let agent = agent.clone();
        async move {
            let steer = agent.steer(request("steer"), Submitter::owner(actor()));
            steer.await
        }
    });
    bounded(backend.steering_admitted.notified()).await;
    let (cleaned, gate) = oneshot::channel();
    *backend.cleanup_gate.lock().unwrap() = Some(gate);
    let cut = closing(&agent, Close::Now, "cut").await;
    bounded(backend.cleanup_entered.notified()).await;
    let idle = closing(&agent, Close::WhenIdle, "idle").await;
    cleaned.send(()).unwrap();
    released(cut).await;
    released(idle).await;
    assert_eq!(
        *backend.shutdowns.lock().unwrap(),
        [SessionCloseRequest::Explicit(closer("cut"))]
    );
}

fn died(state: ProviderSessionState) -> ProviderOperationFailure {
    ProviderOperationFailure::new(AgentError::Transport("the program died".into()), state)
}

#[tokio::test]
async fn spec_embed_007_a_waiting_close_goes_on_when_the_program_dies_and_leaves_the_queue_owed() {
    let (agent, backend, storage) = workflow().await;
    let (first, release) = running(&agent, &backend).await;
    let second = waiting(&agent).await;
    let idle = closing(&agent, Close::WhenIdle, "idle").await;
    let gone = CleanupReport::confirmed(CloseOutcome { forced: false });
    *backend.execution_fault.lock().unwrap() =
        Some(died(ProviderSessionState::CleanupReported(gone)));
    release.send(()).unwrap();
    assert!(bounded(first).await.unwrap().is_err());
    assert_eq!(bounded(second).await.unwrap(), Err(AgentError::Closed));
    released(idle).await;
    let owed = owed_turn_ids(&storage.snapshot());
    assert!(owed.contains(&ExecutionId::new("waiting").unwrap()));
}

#[tokio::test]
async fn spec_embed_007_a_waiting_close_says_what_is_left_and_the_next_close_retries_it() {
    let (agent, backend, _) = workflow().await;
    let (first, release) = running(&agent, &backend).await;
    let second = waiting(&agent).await;
    let idle = closing(&agent, Close::WhenIdle, "idle").await;
    let left = CleanupReport::new(
        ResourceCleanup::Unconfirmed(AgentError::CleanupUncertain),
        Ok(()),
    );
    *backend.cleanup.lock().unwrap() = left;
    *backend.execution_fault.lock().unwrap() = Some(died(ProviderSessionState::CleanupRequired));
    release.send(()).unwrap();
    assert!(bounded(first).await.unwrap().is_err());
    assert!(bounded(second).await.unwrap().is_err());
    let report = bounded(idle).await.unwrap().unwrap();
    assert!(!report.cleanup().is_confirmed());
    assert!(report.into_result().is_err());

    *backend.cleanup.lock().unwrap() = CleanupReport::confirmed(CloseOutcome { forced: false });
    released(closing(&agent, Close::WhenIdle, "again").await).await;
}

#[tokio::test]
async fn spec_embed_007_a_message_queued_before_the_start_holds_a_waiting_close_until_it_ran() {
    let backend = workflow_backend();
    let storage = MemoryStorage::default();
    let agent = Agent::prepare(
        Arc::new(WorkflowProvider(backend.clone())),
        storage.manager().await,
        backend.audit.clone(),
    )
    .await
    .unwrap();
    let turn = waiting(&agent).await;
    let idle = closing(&agent, Close::WhenIdle, "idle").await;
    assert!(!idle.is_finished());
    takes_no_new_work(&agent).await;
    let (release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    reattach_after_explicit_close(&agent).await;
    bounded(backend.dispatched.notified()).await;
    release.send(()).unwrap();
    assert_eq!(
        bounded(turn).await.unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    released(idle).await;
}

#[tokio::test]
async fn spec_embed_007_a_waiting_close_keeps_no_agent_that_nobody_can_start() {
    let backend = workflow_backend();
    let storage = MemoryStorage::default();
    let agent = Agent::prepare(
        Arc::new(WorkflowProvider(backend.clone())),
        storage.manager().await,
        backend.audit.clone(),
    )
    .await
    .unwrap();
    let turn = agent
        .enqueue(request("waiting"), Submitter::owner(actor()))
        .await
        .unwrap();
    let mut closing = Box::pin(agent.close_report(Close::WhenIdle, closer("idle")));
    assert!(poll_fn(|context| Poll::Ready(closing.as_mut().poll(context).is_pending())).await);
    yield_now().await;
    drop(closing);
    drop(agent);
    assert!(bounded(turn.wait()).await.is_err());
}

#[tokio::test]
async fn spec_embed_007_a_waiting_close_starts_no_direct_or_owed_turn() {
    let (agent, backend, _) = workflow().await;
    let (_turn, _release) = running(&agent, &backend).await;
    let behind = waiting(&agent).await;
    bounded(agent.suspend(actor())).await.unwrap();
    assert_eq!(bounded(behind).await.unwrap(), Err(AgentError::Closed));
    let owed = agent.owed_turns().await.pop().unwrap();
    let _next = waiting_as(&agent, "next").await;
    let _idle = closing(&agent, Close::WhenIdle, "idle").await;
    let resumed = bounded(agent.resume_turn(&owed, actor())).await;
    assert!(matches!(resumed, Err(AgentError::Closed)));
    let direct = agent.invoke(request("direct"), Submitter::owner(actor()));
    assert_eq!(bounded(direct).await, Err(AgentError::Closed));
}
