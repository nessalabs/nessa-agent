use nessa_deployment::application::{
    contract_tests::{lease_contract, RestoreWriter},
    DeploymentLease, Held, Leadership, LeadershipEnd, Scheduler,
};
use nessa_deployment::infrastructure::{MemoryLease, TermTasks};
use nessa_deployment::SlotId;
use std::{sync::Arc, time::Duration};

const TTL: Duration = Duration::from_secs(10);

fn slot(name: &str) -> SlotId {
    SlotId::new(name).unwrap()
}

struct MemoryRestore(Arc<MemoryLease>);

#[async_trait::async_trait]
impl RestoreWriter for MemoryRestore {
    async fn write_fresh_store(&self) {
        self.0
            .adopt_restore(nessa_deployment::infrastructure::fresh_incarnation().unwrap());
    }
}

#[tokio::test]
async fn the_memory_lease_keeps_the_contract() {
    let lease = Arc::new(MemoryLease::new(Duration::from_millis(300)));
    lease_contract(
        lease.as_ref(),
        Duration::from_millis(300),
        &MemoryRestore(lease.clone()),
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_leader_keeps_its_lease_while_the_store_answers() {
    let lease = Arc::new(MemoryLease::new(TTL));
    let a = Leadership::join(lease.clone(), &slot("a"), Duration::from_secs(1))
        .await
        .unwrap();
    let b = Leadership::join(lease.clone(), &slot("b"), Duration::from_secs(1))
        .await
        .unwrap();
    let term = a.lead().await;
    tokio::time::sleep(TTL * 5).await;
    assert!(b.try_lead().await.unwrap().is_none());
    assert_eq!(lease.keep_alive(term.grant()).await.unwrap(), Held::Yours);
}

#[tokio::test(start_paused = true)]
async fn a_leader_that_cannot_reach_the_store_ends_before_its_deadline() {
    let lease = Arc::new(MemoryLease::new(TTL));
    let a = Leadership::join(lease.clone(), &slot("a"), Duration::from_secs(1))
        .await
        .unwrap();
    let term = a.lead().await;
    let started = nessa_timer::clock::now();
    lease.set_unavailable(true);
    assert_eq!(term.ended().await, LeadershipEnd::Expired);
    let waited = nessa_timer::clock::now() - started;
    assert!(
        waited < TTL,
        "ended after {waited:?}, the store's deadline is {TTL:?}"
    );

    lease.set_unavailable(false);
    let b = Leadership::join(lease.clone(), &slot("b"), Duration::from_secs(1))
        .await
        .unwrap();
    let next = b.lead().await;
    assert!(next.epoch() > term.epoch());
    assert!(nessa_timer::clock::now() - started >= Duration::from_secs(1));
}

#[tokio::test(start_paused = true)]
async fn a_paused_leader_learns_it_lost_on_its_next_keep_alive() {
    let lease = Arc::new(MemoryLease::new(TTL));
    let zombie = lease.join(&slot("a")).await.unwrap();
    let old = lease.acquire(&zombie).await.unwrap().unwrap();
    tokio::time::sleep(TTL * 2).await;
    let b = Leadership::join(lease.clone(), &slot("b"), Duration::from_secs(1))
        .await
        .unwrap();
    let next = b.lead().await;
    assert!(next.epoch() > old.epoch);
    assert_eq!(lease.keep_alive(&old).await.unwrap(), Held::Lost);
}

#[tokio::test(start_paused = true)]
async fn releasing_hands_the_lease_over_without_waiting() {
    let lease = Arc::new(MemoryLease::new(TTL));
    let a = Leadership::join(lease.clone(), &slot("a"), Duration::from_secs(1))
        .await
        .unwrap();
    let b = Leadership::join(lease.clone(), &slot("b"), Duration::from_secs(1))
        .await
        .unwrap();
    let term = a.lead().await;
    let epoch = term.epoch();
    term.release().await.unwrap();
    let next = b.try_lead().await.unwrap().expect("released lease is free");
    assert!(next.epoch() > epoch);
}

#[tokio::test(start_paused = true)]
async fn term_jobs_stop_when_the_term_ends() {
    let tasks = TermTasks::new();
    let (tick, mut ticks) = tokio::sync::mpsc::unbounded_channel();
    tasks.spawn(
        "loop",
        Box::pin(async move {
            loop {
                let _ = tick.send(());
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }),
    );
    ticks.recv().await.unwrap();
    assert_eq!(tasks.running(), 1);
    tasks.end();
    tasks.spawn("late", Box::pin(async {}));
    assert_eq!(tasks.running(), 0);
    tokio::time::sleep(Duration::from_secs(3)).await;
    while ticks.try_recv().is_ok() {}
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(ticks.try_recv().is_err(), "an ended term runs no job");
}

#[tokio::test(start_paused = true)]
async fn a_term_this_process_drops_ends_as_released_not_lost() {
    let lease = Arc::new(MemoryLease::new(TTL));
    let a = Leadership::join(lease.clone(), &slot("a"), Duration::from_secs(1))
        .await
        .unwrap();
    let term = a.lead().await;
    let ended = term.ended();
    drop(term);
    assert_eq!(ended.await, LeadershipEnd::Released);

    let released = a.lead().await;
    let ended = released.ended();
    released.release().await.unwrap();
    assert_eq!(ended.await, LeadershipEnd::Released);
}

#[test]
fn the_memory_registry_keeps_the_contract() {
    let registry = nessa_deployment::infrastructure::MemoryRegistry::new();
    nessa_deployment::application::contract_tests::registry_contract(&registry, &registry);
}

#[tokio::test(start_paused = true)]
async fn the_memory_route_keeps_the_contract() {
    let lease = MemoryLease::new(TTL);
    nessa_deployment::application::contract_tests::route_contract(&lease, &lease, TTL).await;
}

#[tokio::test(start_paused = true)]
async fn a_standing_ends_with_its_term() {
    let lease = Arc::new(MemoryLease::new(TTL));
    let leadership = Leadership::join(lease.clone(), &SlotId::new("a").unwrap(), TTL / 4)
        .await
        .unwrap();
    let term = leadership.try_lead().await.unwrap().unwrap();
    let standing = term.standing();
    assert_eq!(standing.leading_at(), Some(term.epoch()));
    lease.set_unavailable(true);
    let _ = term.ended().await;
    assert_eq!(
        standing.leading_at(),
        None,
        "an expired term no longer leads"
    );

    lease.set_unavailable(false);
    nessa_timer::clock::sleep(TTL * 2).await;
    let next = leadership.try_lead().await.unwrap().unwrap();
    let released = next.standing();
    drop(next);
    assert_eq!(
        released.leading_at(),
        None,
        "a dropped term no longer leads"
    );
}
