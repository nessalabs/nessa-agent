//! A stop that waits for the queue while the turn leaves it.
use super::*;
use crate::agent_execution::{
    agents::{lifecycle::TurnStop, AttachmentRequest, StoppedTurn},
    hooks::{AfterInvocation, AfterInvocationEvent, HookError},
};
use nessa_agent_ports::agent_execution::providers::stand_in::{Conduct, StandInAgent};

async fn attached(provider: Arc<StandInAgent>) -> Agent {
    let clock = Arc::new(RuntimeMessageCommitClock::new());
    let manager = SessionManager::open(None, Arc::new(InMemoryStorage::new()), clock);
    let audit = Arc::new(SettlementPanickingAudit::default());
    let agent = Agent::prepare(provider, manager.await.unwrap(), audit);
    let agent = agent.await.unwrap();
    let authorized = agent.authorize_attachment(AttachmentRequest::CallerRequested(actor()));
    let attached = agent.start_attachment(authorized.unwrap()).unwrap();
    attached.wait().await.unwrap();
    agent
}

#[tokio::test]
async fn a_turn_that_finished_after_a_stop_ends_as_it_finished_when_a_hook_then_fails() {
    let provider = StandInAgent::new(capabilities().clone()).then([Conduct::Stalls]);
    let provider = provider.finishing_when_stopped();
    let agent = attached(Arc::new(provider)).await;
    agent.add_hook(AfterInvocation, |_: &AfterInvocationEvent<'_>| {
        Err(HookError::Failed("no".into()))
    });
    let send = agent.enqueue(request("finishes"), Submitter::owner(actor()));
    let receipt = send.await.unwrap();
    let id = ExecutionId::new("finishes").unwrap();
    while agent.inner.lifecycle.active().as_ref() != Some(&id) {
        tokio::task::yield_now().await;
    }
    while agent.stop_turn(id.clone(), actor()).await.is_err() {
        tokio::task::yield_now().await;
    }
    let ended = receipt.wait().await;
    assert!(
        matches!(&ended, Err(AgentError::AfterInvocationHooks { .. })),
        "{ended:?}"
    );
    let saved = agent.session_manager().snapshot().await.unwrap();
    let ending = saved.invocations[0].ending().unwrap();
    assert_eq!(ending.cause, SchedulingCause::ExecutionSettled);
    assert!(agent.owed_turns().await.is_empty());
}

#[tokio::test]
async fn a_stop_that_a_close_kept_counts_although_the_agent_then_refuses_it() {
    let provider = Arc::new(StandInAgent::new(capabilities().clone()));
    let agent = attached(provider.clone()).await;
    let lifecycle = &agent.inner.lifecycle;
    let work = lifecycle.accept_preparation().unwrap();
    let id = ExecutionId::new("refused").unwrap();
    lifecycle
        .start_execution(id.clone(), provider, &work)
        .unwrap();
    work.native_handoff()().unwrap();
    let TurnStop::Ask { permit, turn, .. } = lifecycle.stop_turn(&id, Some(&actor())) else {
        panic!("the agent is asked")
    };
    let _close = lifecycle.start_stop(SessionCloseRequest::ExecutionFailed);
    lifecycle.turn_stop_answered(turn, &permit, true);
    assert!(matches!(
        lifecycle.stop_turn(&id, Some(&actor())),
        TurnStop::Stopped { .. }
    ));
    let stop = work.end_turn().unwrap();
    assert_eq!(stop.cause, SchedulingCause::TurnStopped);
    assert_eq!(stop.actor, Some(actor()));
}

#[tokio::test]
async fn the_stop_that_a_close_kept_is_named_although_another_is_answered_first() {
    let provider = Arc::new(StandInAgent::new(capabilities().clone()));
    let agent = attached(provider.clone()).await;
    let lifecycle = &agent.inner.lifecycle;
    let work = lifecycle.accept_preparation().unwrap();
    let id = ExecutionId::new("twice").unwrap();
    let execution = lifecycle.start_execution(id.clone(), provider, &work);
    execution.unwrap();
    work.native_handoff()().unwrap();
    let (first, second) = (
        actor(),
        ActionContext::new("other", "test", "second").unwrap(),
    );
    let TurnStop::Ask { .. } = lifecycle.stop_turn(&id, Some(&first)) else {
        panic!("the agent is asked")
    };
    let TurnStop::Ask { permit, turn, .. } = lifecycle.stop_turn(&id, Some(&second)) else {
        panic!("the agent is asked again")
    };
    let _close = lifecycle.start_stop(SessionCloseRequest::ExecutionFailed);
    lifecycle.turn_stop_answered(turn, &permit, false);
    assert_eq!(work.cancellation().unwrap().actor, Some(first.clone()));
    assert_eq!(work.end_turn().unwrap().actor, Some(first));
}

#[tokio::test]
async fn a_turn_selected_while_its_stop_waits_for_the_queue_is_found_again() {
    let provider = Arc::new(StandInAgent::new(capabilities().clone()));
    let agent = attached(provider.clone()).await;

    let running = agent.inner.invocation.lock().await;
    let send = agent.enqueue(request("selected"), Submitter::owner(actor()));
    let _receipt = send.await.unwrap();
    let id = ExecutionId::new("selected").unwrap();
    let mut scheduler = agent.inner.scheduler.lock().await;
    assert!(matches!(
        agent.inner.lifecycle.stop_turn(&id, None),
        TurnStop::Absent
    ));
    let mut stop = std::pin::pin!(agent.stop_turn(id.clone(), actor()));
    for _ in 0..100 {
        let waits = std::future::poll_fn(|context| Poll::Ready(stop.as_mut().poll(context)));
        assert!(waits.await.is_pending());
        tokio::task::yield_now().await;
    }
    scheduler.queue.pop_next().unwrap();
    let selected = scheduler.pending.remove(&id).unwrap();
    selected._work.select(id).unwrap();
    drop(scheduler);
    assert_eq!(stop.await, Ok(StoppedTurn::Cut));
    let first = selected._work.cancellation().unwrap();
    assert_eq!(first.cause, SchedulingCause::TurnStopped);
    assert_eq!(first.actor, Some(actor()));
    drop(running);
    assert!(provider.received().is_empty());
}
