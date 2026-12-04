//! The guarantees every [`DeploymentLease`] adapter gives, as one suite.
//!
//! An adapter's tests call [`lease_contract`] with a fresh, empty store and the
//! store's time to live. The suite waits in real time (a little over one time
//! to live, twice), so give it a short one.
use super::{DeploymentLease, Held};
use crate::SlotId;
use std::time::Duration;

/// Run every lease rule against `lease`, which must be empty and whose grants
/// last `ttl`.
pub async fn lease_contract(lease: &dyn DeploymentLease, ttl: Duration) {
    let a = SlotId::new("a").unwrap();
    let b = SlotId::new("b").unwrap();

    // Each start of a slot is a new incarnation.
    let first = lease.join(&a).await.unwrap();
    let restarted = lease.join(&a).await.unwrap();
    assert_eq!(first.slot(), restarted.slot());
    assert!(restarted.incarnation() > first.incarnation());
    let other = lease.join(&b).await.unwrap();

    // One holder at a time.
    let grant = lease
        .acquire(&first)
        .await
        .unwrap()
        .expect("a free lease is granted");
    assert_eq!(grant.replica, first);
    assert!(lease.acquire(&other).await.unwrap().is_none());
    assert!(
        lease.acquire(&restarted).await.unwrap().is_none(),
        "a restarted incarnation waits like anyone else"
    );
    assert_eq!(lease.keep_alive(&grant).await.unwrap(), Held::Yours);

    // A grant names its replica: someone else's keep-alive keeps nothing.
    let forged = super::LeaseGrant {
        replica: other.clone(),
        ..grant.clone()
    };
    assert_eq!(lease.keep_alive(&forged).await.unwrap(), Held::Lost);
    lease.release(&forged).await.unwrap();
    assert!(lease.acquire(&other).await.unwrap().is_none());

    // Keep-alives hold it past the time to live.
    for _ in 0..3 {
        nessa_timer::clock::sleep(ttl / 2).await;
        assert_eq!(lease.keep_alive(&grant).await.unwrap(), Held::Yours);
    }
    assert!(lease.acquire(&other).await.unwrap().is_none());

    // Without them the deadline passes, the next holder gets a higher epoch,
    // and the old grant is lost for good.
    nessa_timer::clock::sleep(ttl + ttl / 2).await;
    let next = lease
        .acquire(&other)
        .await
        .unwrap()
        .expect("an expired lease is granted");
    assert!(next.epoch > grant.epoch);
    assert_eq!(lease.keep_alive(&grant).await.unwrap(), Held::Lost);
    lease.release(&grant).await.unwrap();
    assert!(
        lease.acquire(&first).await.unwrap().is_none(),
        "releasing a lost grant does not free the lease"
    );

    // Releasing frees it at once, and the same replica leads again only at a
    // new epoch.
    lease.release(&next).await.unwrap();
    let again = lease
        .acquire(&other)
        .await
        .unwrap()
        .expect("a released lease is granted");
    assert!(again.epoch > next.epoch);
    assert_eq!(lease.keep_alive(&next).await.unwrap(), Held::Lost);
    assert_eq!(lease.keep_alive(&again).await.unwrap(), Held::Yours);
    lease.release(&again).await.unwrap();
}
