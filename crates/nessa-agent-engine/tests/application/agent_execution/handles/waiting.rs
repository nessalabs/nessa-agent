//! Stopping one turn, and the messages that wait.
use super::{
    fixtures::{asked, Asking},
    read, stand_in, text, within, working, Host,
};
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
use nessa_agent_engine::{
    agent_execution::providers::stand_in::{Conduct, StandInAgent},
    handles::{
        Agent, Applied, Close, EvidenceFault, NewTurn, QueueError, Review, StartFault, StopError,
        Turn, TurnEvent, TurnFault,
    },
};
use std::sync::{atomic::Ordering, Arc};

/// An agent whose first turn runs until it is stopped.
async fn busy(host: &Host) -> (Agent, Arc<StandInAgent>, Turn) {
    let program = Arc::new(stand_in([Conduct::Stalls]));
    let agent = Agent::open(host.parts(program.clone())).await.unwrap();
    within(agent.start()).await.unwrap();
    let mut turn = agent.send("first").await.unwrap();
    working(&mut turn).await;
    (agent, program, turn)
}

async fn named(agent: &Agent, id: &str) -> Turn {
    agent.send(NewTurn::new(id).id(id)).await.unwrap()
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
    let agent = Agent::open(host.parts(program.clone())).await.unwrap();
    within(agent.start()).await.unwrap();
    host.storage.holding.send_replace(Some("Dispatched"));
    let turn = named(&agent, "leaving").await;
    within(host.storage.held()).await;
    assert!(agent.queue().list().await.is_empty());
    within(turn.stop()).await.unwrap();
    host.storage.holding.send_replace(None);
    cancelled(&turn).await;
    assert!(program.received().is_empty());
    let mut next = named(&agent, "next").await;
    assert_eq!(read(&mut next).await, [text("next")]);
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
    drop(agent);
    assert_eq!(within(turn.stop()).await, Err(StopError::Ended));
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
    within(queue.reorder(["c", "a", "b"])).await.unwrap();
    within(queue.reorder(queue.list().await)).await.unwrap();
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
