//! Stopping one turn, and the messages that wait.
use super::super::{
    hooks::request,
    support::{attached_agent, close_action, Submitter},
};
use super::{
    fixtures::{asked, Asking},
    read, stand_in, text, within, working, Host, Release, Stopping,
};
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, SchedulingCause};
use nessa_agent_engine::{
    agent_execution::{
        hooks::{BeforeInvocation, InvocationContext},
        providers::stand_in::{Conduct, StandInAgent},
    },
    handles::{
        Agent, Applied, Close, EvidenceFault, NewTurn, QueueError, Review, Stage, StartFault,
        StopError, Stopped, Turn, TurnEvent, TurnFault,
    },
};
use std::{
    future::Future,
    sync::{atomic::Ordering, Arc, Barrier},
    task::Poll,
};

/// An agent whose first turn runs until it is stopped.
async fn busy(host: &Host) -> (Agent, Arc<StandInAgent>, Turn) {
    let program = Arc::new(stand_in([Conduct::Stalls]));
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    let mut turn = agent.send("first").await.unwrap();
    working(&mut turn).await;
    (agent, program, turn)
}

async fn named(agent: &Agent, id: &str) -> Turn {
    agent.send(NewTurn::new(id).id(id)).await.unwrap()
}

/// Close the agent and see that the session says who stopped the turn.
async fn stopped_by_owner(host: &Host, agent: Agent, turn: &str) {
    within(agent.close(Close::ForRestart)).await.unwrap();
    drop(agent);
    let ending = host.saved_ending(turn).await;
    assert_eq!(ending, (SchedulingCause::TurnStopped, Some("owner".into())));
}

/// A turn the program has, which asks a question.
async fn asking(program: Asking) -> (Host, Arc<Asking>, Agent, Turn) {
    let (host, program) = (Host::new(), Arc::new(program));
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    let turn = agent.send(NewTurn::new("question").id("asks")).await;
    let mut turn = turn.unwrap();
    let asks = within(turn.next()).await;
    assert!(matches!(asks, Some(TurnEvent::Review(_))), "{asks:?}");
    (host, program, agent, turn)
}

/// Stop `turn` while the store holds a save, and let that go once the stop waits for it.
async fn stopped_while_held(host: &Host, turn: &Turn) -> Result<Stopped, StopError> {
    let mut stop = std::pin::pin!(turn.stop());
    for _ in 0..100 {
        let waits = std::future::poll_fn(|context| Poll::Ready(stop.as_mut().poll(context)));
        assert!(waits.await.is_pending(), "it waits until that is saved");
        tokio::task::yield_now().await;
    }
    host.storage.holding.send_replace(None);
    within(stop).await
}

async fn cancelled(turn: &Turn) {
    assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Cancelled));
}

#[tokio::test]
async fn spec_embed_023_a_running_turn_is_stopped_and_the_next_goes_on() {
    let host = Host::new();
    let (agent, _, first) = busy(&host).await;
    let mut second = named(&agent, "second").await;
    within(first.stop()).await.unwrap();
    cancelled(&first).await;
    assert_eq!(read(&mut second).await, [text("second")]);
    assert_eq!(within(first.stop()).await, Err(StopError::Ended));
    stopped_by_owner(&host, agent, first.id()).await;
}

#[tokio::test]
async fn spec_embed_023_a_waiting_turn_is_stopped_and_never_given() {
    let host = Host::new();
    let (agent, program, first) = busy(&host).await;
    let mut second = named(&agent, "second").await;
    let mut third = named(&agent, "third").await;
    within(second.stop()).await.unwrap();
    cancelled(&second).await;
    assert_eq!(read(&mut second).await, []);
    assert_eq!(within(second.stop()).await, Err(StopError::Ended));
    within(first.stop()).await.unwrap();
    assert_eq!(read(&mut third).await, [text("third")]);
    assert_eq!(program.received().len(), 2);
}

#[tokio::test]
async fn spec_embed_023_a_turn_that_left_the_queue_is_stopped() {
    let host = Host::new();
    let program = Arc::new(stand_in([]));
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    host.storage.holding.send_replace(Some("Dispatched"));
    let turn = named(&agent, "leaving").await;
    within(host.storage.held()).await;
    assert!(agent.queue().list().await.is_empty());
    let stopped = stopped_while_held(&host, &turn).await;
    assert_eq!(stopped, Ok(Stopped::Cut));
    cancelled(&turn).await;
    assert!(program.received().is_empty());
    let mut next = named(&agent, "next").await;
    assert_eq!(read(&mut next).await, [text("next")]);
    stopped_by_owner(&host, agent, "leaving").await;
}

#[tokio::test]
async fn spec_embed_023_only_the_named_turn_is_stopped() {
    let (host, program) = (Host::new(), Arc::new(Asking::new()));
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    program.ready(Release::Waits);
    let mut leaving = agent.send("question").await.unwrap();
    within(program.preparing()).await;
    let waiting = named(&agent, "waiting").await;
    within(waiting.stop()).await.unwrap();
    cancelled(&waiting).await;
    program.ready(Release::Works);
    let asks = within(leaving.next()).await;
    assert!(matches!(asks, Some(TurnEvent::Review(_))), "{asks:?}");
}

#[tokio::test]
async fn spec_embed_023_a_turn_that_a_close_cuts_first_stays_owed() {
    let host = Host::new();
    let agent = host.start(stand_in([])).await;
    host.storage.holding.send_replace(Some("Dispatched"));
    let turn = named(&agent, "leaving").await;
    within(host.storage.held()).await;
    let closing = tokio::spawn({
        let agent = agent.clone();
        async move { agent.close(Close::ForRestart).await }
    });
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    let refused = within(turn.stop()).await.unwrap_err();
    assert_eq!(refused, StopError::Closed);
    assert_eq!(refused.applied(), Applied::No);
    host.storage.holding.send_replace(None);
    within(closing).await.unwrap().unwrap();
    drop((agent, turn));
    host.resume_owed().await;
}

#[tokio::test]
async fn spec_embed_023_a_stop_that_the_agent_took_is_not_owed_after_a_close() {
    let (host, _, agent, turn) = asking(Asking::new().stopping(Stopping::Agrees)).await;
    within(turn.stop()).await.unwrap();
    within(turn.stop()).await.unwrap();
    within(agent.close(Close::ForRestart)).await.unwrap();
    cancelled(&turn).await;
    stopped_by_owner(&host, agent, turn.id()).await;
}

#[tokio::test]
async fn spec_embed_023_a_stop_the_agent_may_not_have_got_says_so() {
    let (host, _, agent, turn) = asking(Asking::new().stopping(Stopping::Fails)).await;
    let lost = within(turn.stop()).await.unwrap_err();
    assert!(matches!(lost, StopError::Undelivered(_)), "{lost:?}");
    assert_eq!(lost.applied(), Applied::Unknown);
    let Review::Question(question) = agent.reviews().list().unwrap().remove(0) else {
        panic!("it asks {:?}", asked());
    };
    agent.reviews().decline(&question).await.unwrap();
    assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Completed));
    within(agent.close(Close::Now)).await.unwrap();
    drop(agent);
    let ending = host.saved_ending("asks").await;
    assert_eq!(ending, (SchedulingCause::ExecutionSettled, None));

    let (_, program, agent, turn) = asking(Asking::new().stopping(Stopping::Waits)).await;
    let close = async {
        program.asked_to_stop().await;
        agent.close(Close::Now).await
    };
    let (stopped, closed) = within(async { tokio::join!(turn.stop(), close) }).await;
    closed.unwrap();
    let lost = stopped.unwrap_err();
    assert!(matches!(lost, StopError::Undelivered(_)), "{lost:?}");
    assert_eq!(lost.applied(), Applied::Unknown);
}

#[tokio::test]
async fn spec_embed_023_a_stop_reaches_the_agent_while_another_message_is_saved() {
    let host = Host::new();
    let (agent, _, first) = busy(&host).await;
    host.storage.holding.send_replace(Some("later words"));
    let sender = agent.clone();
    let later = tokio::spawn(async move { sender.send("later words").await });
    within(host.storage.held()).await;
    let release = async {
        while agent.state().unfinished()[0].stage() != Stage::Ends {
            tokio::task::yield_now().await;
        }
        host.storage.holding.send_replace(None);
    };
    let (stopped, ()) = within(async { tokio::join!(first.stop(), release) }).await;
    assert_eq!(stopped, Ok(Stopped::Cut));
    cancelled(&first).await;
    within(later).await.unwrap().unwrap();
}

#[tokio::test]
async fn spec_embed_023_a_turn_that_is_just_ending_has_ended() {
    for saving in ["ProviderReport", "ExecutionSettled"] {
        let host = Host::new();
        let agent = host.start(stand_in([])).await;
        host.storage.holding.send_replace(Some(saving));
        let turn = agent.send("hello").await.unwrap();
        within(host.storage.held()).await;
        let stopped = stopped_while_held(&host, &turn).await;
        assert_eq!(stopped, Err(StopError::Ended));
        assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Completed));
    }
}

#[tokio::test]
async fn spec_embed_023_a_failure_after_a_stop_is_not_a_stop_of_the_others() {
    let (host, program) = (Host::new(), Arc::new(Asking::new()));
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    program.ready(Release::Waits);
    let turn = named(&agent, "stopped").await;
    within(program.preparing()).await;
    let behind = named(&agent, "behind").await;
    within(turn.stop()).await.unwrap();
    program.ready(Release::Fails);
    within(turn.result()).await.unwrap_err();
    let ended = within(behind.result()).await.unwrap_err();
    assert_eq!(ended.why(), &TurnFault::Stopped);
    stopped_by_owner(&host, agent, "stopped").await;
    let behind = host.saved_ending("behind").await;
    assert_eq!(behind, (SchedulingCause::RunnerStopped, None));
}

#[tokio::test]
async fn spec_embed_023_an_agent_that_cannot_stop_one_turn_says_so() {
    let agent = Host::new().start(Asking::new()).await;
    let mut turn = agent.send("question").await.unwrap();
    let Some(TurnEvent::Review(Review::Question(question))) = within(turn.next()).await else {
        panic!("it asks {:?}", asked());
    };
    let refused = within(turn.stop()).await.unwrap_err();
    assert_eq!(refused, StopError::Unsupported);
    assert_eq!(refused.applied(), Applied::No);
    agent.reviews().decline(&question).await.unwrap();
    assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Completed));
}

#[tokio::test]
async fn spec_embed_023_a_turn_without_an_agent_is_not_stopped() {
    let host = Host::new();
    let agent = host.start(stand_in([])).await;
    let turn = agent.send("hello").await.unwrap();
    within(turn.result()).await.unwrap();
    within(agent.close(Close::Now)).await.unwrap();
    assert_eq!(within(turn.stop()).await, Err(StopError::Ended));
    drop(agent);
    assert_eq!(within(turn.stop()).await, Err(StopError::Closed));
}

#[tokio::test]
async fn spec_embed_023_a_stop_without_a_record_says_so() {
    let host = Host::new();
    let (agent, _, _first) = busy(&host).await;
    let second = named(&agent, "second").await;
    host.storage.refusing.store(true, Ordering::SeqCst);
    let stopped = within(second.stop()).await.unwrap_err();
    host.storage.refusing.store(false, Ordering::SeqCst);
    assert_eq!(stopped, StopError::Unrecorded(EvidenceFault::Store));
    assert_eq!(stopped.applied(), Applied::Unknown);
    let ended = within(second.result()).await.unwrap_err();
    assert!(
        matches!(ended.why(), TurnFault::NotStarted(StartFault::Store(_))),
        "{ended:?}"
    );
}

#[tokio::test]
async fn spec_embed_024_what_waits_is_listed_put_in_order_and_taken_out() {
    let host = Host::new();
    let (agent, program, first) = busy(&host).await;
    let queue = agent.queue();
    assert!(queue.list().await.is_empty());
    let mut turns = Vec::new();
    for id in ["a", "b", "c"] {
        turns.push(named(&agent, id).await);
    }
    assert_eq!(queue.list().await, ["a", "b", "c"]);
    assert_eq!(within(queue.reorder(["c", "a", "b"])).await, Ok(true));
    assert_eq!(within(queue.reorder(queue.list().await)).await, Ok(false));
    assert_eq!(queue.list().await, ["c", "a", "b"]);
    within(queue.remove("a")).await.unwrap();
    assert_eq!(queue.list().await, ["c", "b"]);
    cancelled(&turns[0]).await;
    within(first.stop()).await.unwrap();
    within(turns[1].result()).await.unwrap();
    let received = program.received();
    let given = received[1..]
        .iter()
        .map(|input| input.execution_id.as_str());
    assert_eq!(given.collect::<Vec<_>>(), ["c", "b"]);
}

#[tokio::test]
async fn spec_embed_024_a_change_that_does_not_fit_changes_nothing() {
    let host = Host::new();
    let (agent, _, first) = busy(&host).await;
    let _waiting = (named(&agent, "a").await, named(&agent, "b").await);
    let queue = agent.queue();
    assert_eq!(within(queue.reorder(["a"])).await, Err(QueueError::Changed));
    for order in [["a", "a"], ["a", ""]] {
        let refused = within(queue.reorder(order)).await.unwrap_err();
        assert!(matches!(refused, QueueError::Invalid(_)), "{refused:?}");
        assert_eq!(refused.applied(), Applied::No);
    }
    for absent in [first.id(), "never"] {
        let refused = within(queue.remove(absent)).await;
        assert_eq!(refused, Err(QueueError::NotWaiting));
    }
    host.audit.refuse_once.store(true, Ordering::SeqCst);
    let unrecorded = within(queue.reorder(["b", "a"])).await;
    assert_eq!(
        unrecorded,
        Err(QueueError::Unrecorded(EvidenceFault::Audit))
    );
    assert_eq!(queue.list().await, ["a", "b"]);
}

#[tokio::test]
async fn spec_embed_023_a_turn_whose_agent_dies_after_a_stop_is_not_owed() {
    let (host, program, agent, turn) = asking(Asking::new().stopping(Stopping::Agrees)).await;
    within(turn.stop()).await.unwrap();
    program.dies();
    let lost = within(turn.result()).await.unwrap_err();
    assert!(matches!(lost.why(), TurnFault::Provider(_)), "{lost:?}");
    assert!(!lost.owed());
    stopped_by_owner(&host, agent, turn.id()).await;
}

#[tokio::test]
async fn spec_embed_023_a_refused_stop_leaves_the_turn_owed_after_a_close() {
    let (host, _, agent, turn) = asking(Asking::new().stopping(Stopping::Fails)).await;
    within(turn.stop()).await.unwrap_err();
    within(agent.close(Close::ForRestart)).await.unwrap();
    drop(agent);
    let (cause, _) = host.saved_ending("asks").await;
    assert_eq!(cause, SchedulingCause::Suspended);
}

#[tokio::test]
async fn spec_embed_025_a_stop_during_a_failure_that_would_go_on_ends_the_message() {
    let (host, program) = (Host::new(), Arc::new(Asking::new()));
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    program.ready(Release::Fails);
    host.storage.holding.send_replace(Some("LocalSettlement"));
    let turn = named(&agent, "failed").await;
    within(host.storage.held()).await;
    let stopped = stopped_while_held(&host, &turn).await;
    assert_eq!(stopped, Ok(Stopped::Withdrawn));
    within(turn.result()).await.unwrap_err();
    assert_eq!(within(turn.stop()).await, Err(StopError::Ended));
    within(agent.close(Close::Now)).await.unwrap();
    drop(agent);
    let ending = host.saved_ending("failed").await;
    assert_eq!(ending, (SchedulingCause::NotResumed, Some("owner".into())));
}

#[tokio::test]
async fn spec_embed_023_a_turn_stopped_before_its_hooks_runs_none() {
    let host = Host::new();
    let parts = host.parts(Arc::new(stand_in([]))).await;
    let agent = attached_agent(parts.provider, parts.session).await;
    let agent = agent.unwrap();
    agent.add_hook(BeforeInvocation, |_: &InvocationContext<'_>| {
        panic!("the turn was stopped")
    });
    host.storage.holding.send_replace(Some("Dispatched"));
    let send = agent.enqueue(request("stopped"), Submitter::owner(close_action()));
    let turn = within(send).await.unwrap();
    within(host.storage.held()).await;
    let id = turn.id().clone();
    within(agent.cancel_turn(id)).await.unwrap();
    host.storage.holding.send_replace(None);
    assert_eq!(within(turn.wait()).await, Ok(ExecutionOutcome::Cancelled));
}

#[tokio::test]
async fn spec_embed_023_a_refused_stop_leaves_another_one_standing() {
    let program = Asking::new().stopping(Stopping::RefusesTheFirst);
    let (host, _, agent, turn) = asking(program).await;
    let (first, second) = within(async { tokio::join!(turn.stop(), turn.stop()) }).await;
    assert!(matches!(first, Err(StopError::Undelivered(_))), "{first:?}");
    second.unwrap();
    stopped_by_owner(&host, agent, turn.id()).await;
}

#[tokio::test]
async fn spec_embed_023_a_stopped_turn_is_not_owed_when_its_save_panics() {
    let host = Host::new();
    let agent = Agent::open(host.parts(Arc::new(stand_in([]))).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    host.storage.holding.send_replace(Some("Dispatched"));
    let turn = named(&agent, "panics").await;
    within(host.storage.held()).await;
    host.storage.panicking.store(true, Ordering::SeqCst);
    let stopped = stopped_while_held(&host, &turn).await;
    assert_eq!(stopped, Ok(Stopped::Cut));
    within(turn.result()).await.unwrap_err();
    stopped_by_owner(&host, agent, turn.id()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn spec_embed_023_a_turn_stopped_right_before_the_agent_takes_it_leaves_the_others() {
    let gate = Arc::new(Barrier::new(2));
    let program = Asking::new().meeting_at_handoff(gate.clone());
    let (host, program) = (Host::new(), Arc::new(program));
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    let turn = named(&agent, "taken").await;
    let mut behind = named(&agent, "behind").await;
    let meet = |gate: Arc<Barrier>| tokio::task::spawn_blocking(move || gate.wait());
    within(meet(gate.clone())).await.unwrap();
    within(turn.stop()).await.unwrap();
    within(meet(gate)).await.unwrap();
    cancelled(&turn).await;
    let asks = within(behind.next()).await;
    assert!(matches!(asks, Some(TurnEvent::Review(_))), "{asks:?}");
    within(agent.close(Close::Now)).await.unwrap();
    drop(agent);
    let (cause, _) = host.saved_ending("behind").await;
    assert_eq!(cause, SchedulingCause::SessionClosed);
}
