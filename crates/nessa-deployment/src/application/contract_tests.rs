use super::{DeploymentLease, Held};
use crate::SlotId;
use std::time::Duration;

pub async fn lease_contract(lease: &dyn DeploymentLease, ttl: Duration) {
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
    lease.release(&again).await.unwrap();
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
