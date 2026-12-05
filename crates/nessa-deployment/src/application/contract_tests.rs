use super::{DeploymentLease, Held, LeaderRoute, Published};
use crate::{LeaseTerm, SlotId};
use async_trait::async_trait;
use std::time::Duration;

#[async_trait]
pub trait RestoreWriter: Send + Sync {
    async fn write_fresh_store(&self);
}

pub async fn lease_contract(
    lease: &dyn DeploymentLease,
    ttl: Duration,
    restore: &dyn RestoreWriter,
) {
    let a = SlotId::new("a").unwrap();
    let b = SlotId::new("b").unwrap();

    let first = lease.join(&a).await.unwrap();
    let restarted = lease.join(&a).await.unwrap();
    assert_eq!(first.slot(), restarted.slot());
    assert!(restarted.incarnation() > first.incarnation());
    let other = lease.join(&b).await.unwrap();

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

    let forged = super::LeaseGrant {
        replica: other.clone(),
        ..grant.clone()
    };
    assert_eq!(lease.keep_alive(&forged).await.unwrap(), Held::Lost);
    lease.release(&forged).await.unwrap();
    assert!(lease.acquire(&other).await.unwrap().is_none());

    for _ in 0..3 {
        nessa_timer::clock::sleep(ttl / 2).await;
        assert_eq!(lease.keep_alive(&grant).await.unwrap(), Held::Yours);
    }
    assert!(lease.acquire(&other).await.unwrap().is_none());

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

    lease.release(&next).await.unwrap();
    let again = lease
        .acquire(&other)
        .await
        .unwrap()
        .expect("a released lease is granted");
    assert!(again.epoch > next.epoch);
    assert_eq!(lease.keep_alive(&next).await.unwrap(), Held::Lost);
    assert_eq!(lease.keep_alive(&again).await.unwrap(), Held::Yours);
    assert_eq!(
        [next.store, again.store],
        [grant.store, grant.store],
        "acquiring never changes the store incarnation"
    );
    assert_eq!(
        again.term(),
        LeaseTerm {
            store: grant.store,
            epoch: again.epoch
        }
    );
    lease.release(&again).await.unwrap();

    restore.write_fresh_store().await;
    let restored = lease
        .acquire(&other)
        .await
        .unwrap()
        .expect("a restored lease is granted");
    assert_ne!(
        restored.store, grant.store,
        "a restore writer gives the store a new incarnation"
    );
    lease.release(&restored).await.unwrap();
    let after = lease
        .acquire(&first)
        .await
        .unwrap()
        .expect("a released lease is granted");
    assert_eq!(after.store, restored.store);
    assert!(after.epoch > restored.epoch);
    lease.release(&after).await.unwrap();
}

pub fn registry_contract(store: &dyn super::RegistryStore, notify: &dyn super::ChangeNotify) {
    use super::{Applied, RegistryError, RegistryScope, Revision};
    use crate::Epoch;
    let one = Epoch::new(1).unwrap();
    let two = Epoch::new(2).unwrap();
    let scope = RegistryScope::new("credentials");
    let other = RegistryScope::new("other");

    store.raise(one).unwrap();
    assert_eq!(store.load(&scope).unwrap(), None);
    let changes = notify.subscribe(&scope);
    let first = match store.apply(one, &scope, None, b"first").unwrap() {
        Applied::Committed(revision) => revision,
        other => panic!("a first write to an empty scope commits, not {other:?}"),
    };
    assert_eq!(
        changes
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap(),
        first
    );
    assert_eq!(
        store.apply(one, &scope, None, b"again").unwrap(),
        Applied::Conflict,
        "a write that expects an empty scope loses once it has a document"
    );
    assert_eq!(
        store
            .apply(one, &scope, Some(Revision::new(first.get() + 7)), b"stale")
            .unwrap(),
        Applied::Conflict
    );
    let second = match store.apply(one, &scope, Some(first), b"second").unwrap() {
        Applied::Committed(revision) => revision,
        other => panic!("a write at the current revision commits, not {other:?}"),
    };
    assert!(second > first);
    let loaded = store.load(&scope).unwrap().unwrap();
    assert_eq!(
        (loaded.revision, loaded.body.as_slice()),
        (second, &b"second"[..])
    );
    assert_eq!(store.load(&other).unwrap(), None, "scopes are separate");

    store.raise(two).unwrap();
    assert_eq!(
        store.apply(one, &scope, Some(second), b"zombie").unwrap(),
        Applied::Deposed,
        "an older epoch's write is refused once a newer one raised the fence"
    );
    assert_eq!(store.load(&scope).unwrap().unwrap().body, b"second");
    assert_eq!(store.raise(one), Err(RegistryError::Deposed));
    assert!(matches!(
        store.apply(two, &scope, Some(second), b"third").unwrap(),
        Applied::Committed(_)
    ));
}

pub async fn route_contract(lease: &dyn DeploymentLease, route: &dyn LeaderRoute, ttl: Duration) {
    let a = lease.join(&SlotId::new("a").unwrap()).await.unwrap();
    let b = lease.join(&SlotId::new("b").unwrap()).await.unwrap();
    let here = crate::RelayAddress::new("127.0.0.1:7001").unwrap();
    let there = crate::RelayAddress::new("127.0.0.1:7002").unwrap();
    assert_eq!(route.route().await.unwrap(), None);

    let first = lease.acquire(&a).await.unwrap().expect("a free lease");
    assert_eq!(
        route.publish(&first, &here).await.unwrap(),
        Published::Landed
    );
    let published = route.route().await.unwrap().expect("a landed route");
    assert_eq!(
        (published.slot.as_str(), &published.address, published.epoch),
        ("a", &here, first.epoch)
    );

    let forged = super::LeaseGrant {
        replica: b.clone(),
        ..first.clone()
    };
    assert_eq!(
        route.publish(&forged, &there).await.unwrap(),
        Published::Refused,
        "only the holder publishes"
    );

    nessa_timer::clock::sleep(ttl + ttl / 2).await;
    assert_eq!(
        route.publish(&first, &here).await.unwrap(),
        Published::Refused,
        "an expired holder does not publish"
    );
    let second = lease.acquire(&b).await.unwrap().expect("an expired lease");
    assert_eq!(
        route.publish(&first, &here).await.unwrap(),
        Published::Refused,
        "a deposed holder does not publish"
    );
    assert_eq!(route.route().await.unwrap().unwrap().epoch, first.epoch);
    assert_eq!(
        route.publish(&second, &there).await.unwrap(),
        Published::Landed
    );
    let moved = route.route().await.unwrap().unwrap();
    assert_eq!(
        (moved.slot.as_str(), &moved.address, moved.epoch),
        ("b", &there, second.epoch)
    );
    assert_eq!(
        route.publish(&first, &here).await.unwrap(),
        Published::Refused,
        "a late publish never replaces its successor's route"
    );
    assert_eq!(route.route().await.unwrap().unwrap(), moved);
    lease.release(&second).await.unwrap();
}
