use nessa_deployment::application::{
    contract_tests::{lease_contract, RestoreWriter},
    DeploymentLease, Held, Leadership, LeadershipEnd, LeaseError, LeaseGrant, Scheduler,
};
use nessa_deployment::infrastructure::{MemoryLease, TermTasks};
use nessa_deployment::{Incarnation, ReplicaId, SlotId};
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
    let ended = term.ended().await;
    assert!(
        matches!(
            ended,
            LeadershipEnd::Expired(expiry)
                if expiry.overdue.is_none() && expiry.deadline == expiry.last_renewal + TTL
        ),
        "expected proactive expired leadership end without overdue, got {ended:?}"
    );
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
async fn a_paused_leader_distinguishes_expired_lease_from_new_holder() {
    let lease = Arc::new(MemoryLease::new(TTL));
    let zombie = lease.join(&slot("a")).await.unwrap();
    let old = lease.acquire(&zombie).await.unwrap().unwrap();
    tokio::time::sleep(TTL + Duration::from_secs(5)).await;
    assert_eq!(
        lease.keep_alive(&old).await.unwrap(),
        Held::Expired {
            overdue: Duration::from_secs(5)
        }
    );

    let restarted = lease.join(&slot("a")).await.unwrap();
    let replacement = lease.acquire(&restarted).await.unwrap().unwrap();
    assert!(replacement.epoch > old.epoch);
    assert_eq!(
        lease.keep_alive(&old).await.unwrap(),
        Held::Lost {
            holder: Some(restarted)
        }
    );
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

#[tokio::test(start_paused = true)]
async fn term_reports_expired_when_keep_alive_sees_store_expiry_without_new_holder() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct RenewOnceThenExpire {
        inner: MemoryLease,
        calls: AtomicUsize,
        overdue: Duration,
    }

    #[async_trait::async_trait]
    impl DeploymentLease for RenewOnceThenExpire {
        async fn join(&self, slot: &SlotId) -> Result<ReplicaId, LeaseError> {
            self.inner.join(slot).await
        }
        async fn acquire(&self, replica: &ReplicaId) -> Result<Option<LeaseGrant>, LeaseError> {
            self.inner.acquire(replica).await
        }
        async fn keep_alive(&self, grant: &LeaseGrant) -> Result<Held, LeaseError> {
            if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
                self.inner.keep_alive(grant).await
            } else {
                Ok(Held::Expired {
                    overdue: self.overdue,
                })
            }
        }
        async fn release(&self, grant: &LeaseGrant) -> Result<(), LeaseError> {
            self.inner.release(grant).await
        }
    }

    let lease = Arc::new(RenewOnceThenExpire {
        inner: MemoryLease::new(TTL),
        calls: AtomicUsize::new(0),
        overdue: Duration::from_secs(42),
    });
    let a = Leadership::join(lease.clone(), &slot("a"), Duration::from_secs(1))
        .await
        .unwrap();
    let acquired_at = nessa_timer::clock::wall_now();
    let term = a.try_lead().await.unwrap().unwrap();
    let ended = term.ended().await;
    assert_eq!(lease.calls.load(Ordering::SeqCst), 2);
    assert!(
        matches!(
            ended,
            LeadershipEnd::Expired(expiry)
                if expiry.overdue == Some(Duration::from_secs(42))
                    && expiry.last_renewal >= acquired_at
                    && expiry.deadline == expiry.last_renewal + TTL
        ),
        "expected Expired with 42s overdue, got {ended:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn term_reports_new_holder_and_unheld_loss_from_keep_alive() {
    struct FixedLoss {
        inner: MemoryLease,
        holder: Option<ReplicaId>,
    }

    #[async_trait::async_trait]
    impl DeploymentLease for FixedLoss {
        async fn join(&self, slot: &SlotId) -> Result<ReplicaId, LeaseError> {
            self.inner.join(slot).await
        }
        async fn acquire(&self, replica: &ReplicaId) -> Result<Option<LeaseGrant>, LeaseError> {
            self.inner.acquire(replica).await
        }
        async fn keep_alive(&self, _grant: &LeaseGrant) -> Result<Held, LeaseError> {
            Ok(Held::Lost {
                holder: self.holder.clone(),
            })
        }
        async fn release(&self, grant: &LeaseGrant) -> Result<(), LeaseError> {
            self.inner.release(grant).await
        }
    }

    let holder = ReplicaId::new(slot("a"), Incarnation::new(2).unwrap());
    let lease = Arc::new(FixedLoss {
        inner: MemoryLease::new(TTL),
        holder: Some(holder.clone()),
    });
    let a = Leadership::join(lease, &slot("a"), Duration::from_secs(1))
        .await
        .unwrap();
    let term = a.try_lead().await.unwrap().unwrap();
    assert_eq!(
        term.ended().await,
        LeadershipEnd::Lost {
            holder: Some(holder)
        }
    );

    let unheld = Arc::new(FixedLoss {
        inner: MemoryLease::new(TTL),
        holder: None,
    });
    let b = Leadership::join(unheld, &slot("b"), Duration::from_secs(1))
        .await
        .unwrap();
    let term = b.try_lead().await.unwrap().unwrap();
    assert_eq!(term.ended().await, LeadershipEnd::Lost { holder: None });
}
