//! A stop that waits for the queue while the turn leaves it.
use super::*;
use crate::agent_execution::agents::{lifecycle::TurnStop, AttachmentRequest};
use nessa_agent_ports::agent_execution::providers::stand_in::StandInAgent;

#[tokio::test]
async fn a_turn_selected_while_its_stop_waits_for_the_queue_is_found_again() {
    let clock = Arc::new(RuntimeMessageCommitClock::new());
    let manager = SessionManager::open(None, Arc::new(InMemoryStorage::new()), clock);
    let provider = Arc::new(StandInAgent::new(capabilities().clone()));
    let audit = Arc::new(SettlementPanickingAudit::default());
    let agent = Agent::prepare(provider.clone(), manager.await.unwrap(), audit);
    let agent = agent.await.unwrap();
    let authorized = agent.authorize_attachment(AttachmentRequest::CallerRequested(actor()));
    let attached = agent.start_attachment(authorized.unwrap()).unwrap();
    attached.wait().await.unwrap();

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
    assert_eq!(stop.await, Ok(()));
    let first = selected._work.cancellation().unwrap();
    assert_eq!(first.cause, SchedulingCause::TurnStopped);
    assert_eq!(first.actor, Some(actor()));
    drop(running);
    assert!(provider.received().is_empty());
}
