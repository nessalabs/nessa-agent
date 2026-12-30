//! What every [`SessionStorage`] promises, run by each adapter's own tests.
//!
//! [`session_storage_contract`] is for any store. [`saved_session_contract`] is
//! for a store whose sessions outlive it, and breaks its writes on the way.

use super::{
    ProviderContext, SessionChange, SessionLoad, SessionLoadState, SessionSaveGeneration,
    SessionSaveUnit, SessionSnapshot, SessionStorage, SessionStorageLease, StorageError,
};
use crate::agent_execution::providers::ProviderIdentity;
use nessa_agent_domain::agent_execution::sessions::{ExecutionSessionId, SessionId};
use nessa_timer::clock;
use std::{
    any::Any,
    future::Future,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll, Waker},
    time::Duration,
};

const PATIENCE: Duration = Duration::from_secs(30);
const UNITS: usize = 3;
const MOST_RECORDS: u64 = 64;
const LONG_CONTEXT: usize = 4000;
const LONG_CHANGES: usize = 12;

/// A step of a harness, which may wait for its database.
pub type HarnessFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Makes the store under test.
pub trait StorageHarness: Send + Sync {
    /// The store on the harness's data. Once an earlier one is shut down, a new
    /// one holds what was saved through it.
    fn open(&self) -> HarnessFuture<'_, Arc<dyn SessionStorage>>;
}

/// Breaks the medium under an open store.
pub trait StorageFaults: Send + Sync {
    /// Take `count` more records, then refuse each one.
    fn refuse_after(&self, count: u64) -> HarnessFuture<'_, ()>;
    /// Take records again.
    fn accept(&self) -> HarnessFuture<'_, ()>;
    /// Keep every write waiting until the answer is dropped.
    fn hold(&self) -> HarnessFuture<'_, Box<dyn Any + Send>>;
    /// Overwrite the last record kept with bytes that are no record.
    fn damage_last(&self) -> HarnessFuture<'_, ()>;
}

fn session(name: &str) -> SessionId {
    SessionId::new(name).expect("a contract session")
}

fn unit(change: SessionChange) -> SessionSaveUnit {
    SessionSaveUnit::new(vec![change]).expect("one change")
}

fn opened(id: &SessionId, provider: &str) -> (SessionSaveUnit, SessionSnapshot) {
    let provider = ProviderIdentity::new(provider, "model", "workspace").expect("a provider");
    let snapshot = SessionSnapshot {
        model_change: None,
        current_configuration: None,
        id: id.clone(),
        provider: provider.clone(),
        provider_context: ProviderContext::Absent,
        invocations: Vec::new(),
        queue_history: Vec::new(),
        lease: None,
        handoffs: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        views: Vec::new(),
        turn_outcomes: Vec::new(),
        posts: None,
        notes: Vec::new(),
    };
    let opening = SessionChange::Opened {
        id: id.clone(),
        provider,
        context: ProviderContext::Absent,
    };
    (unit(opening), snapshot)
}

fn moved(before: &SessionSnapshot, name: &str) -> (SessionSaveUnit, SessionSnapshot) {
    let after = ProviderContext::recorded_after(
        ExecutionSessionId::new(name).expect("a provider session"),
        0,
    );
    let change = SessionChange::ProviderContext {
        before: before.provider_context.clone(),
        after: after.clone(),
    };
    let snapshot = SessionSnapshot {
        provider_context: after,
        ..before.clone()
    };
    (unit(change), snapshot)
}

fn long_unit(before: &SessionSnapshot, name: &str) -> (SessionSaveUnit, SessionSnapshot) {
    let mut provider = before.provider.clone();
    let changes = (0..LONG_CHANGES)
        .map(|step| {
            let context = format!("{name}-{step}-{}", "x".repeat(LONG_CONTEXT));
            let after = ProviderIdentity::new(provider.name(), provider.model_id(), context)
                .expect("a provider");
            SessionChange::ProviderIdentityChanged {
                before: std::mem::replace(&mut provider, after.clone()),
                after,
            }
        })
        .collect();
    let unit = SessionSaveUnit::new(changes).expect("a long unit");
    let snapshot = SessionSnapshot {
        provider,
        ..before.clone()
    };
    (unit, snapshot)
}

struct Plan {
    units: Vec<SessionSaveUnit>,
    states: Vec<SessionSnapshot>,
}

fn plan(before: &SessionSnapshot, name: &str) -> Plan {
    let (first, one) = moved(before, &format!("{name}-first"));
    let (long, two) = long_unit(&one, name);
    let (last, three) = moved(&two, &format!("{name}-last"));
    Plan {
        units: vec![first, long, last],
        states: vec![before.clone(), one, two, three],
    }
}

async fn load(lease: &dyn SessionStorageLease) -> SessionLoad {
    lease.load().await.expect("the session loads")
}

async fn binding(lease: &dyn SessionStorageLease) -> SessionSaveGeneration {
    load(lease).await.binding().clone()
}

fn refused<T: std::fmt::Debug>(answer: Result<T, StorageError>) {
    assert!(
        matches!(
            answer,
            Err(StorageError::Corrupt(_) | StorageError::IdentityMismatch)
        ),
        "the plan is refused, not failed or taken: {answer:?}"
    );
}

fn cut_off<T: std::fmt::Debug>(answer: Result<T, StorageError>) {
    assert!(
        matches!(answer, Err(StorageError::Io(_) | StorageError::Store(_))),
        "the medium failed, not the plan: {answer:?}"
    );
}

async fn published(store: &dyn SessionStorage, id: &SessionId) -> Option<SessionSnapshot> {
    let read = store.read_committed(id.clone()).await;
    let session = read.expect("a reader needs no lease")?;
    session.snapshot().cloned()
}

async fn begin(
    store: &dyn SessionStorage,
    id: &SessionId,
) -> (Box<dyn SessionStorageLease>, SessionSnapshot) {
    let lease = store.open(id.clone()).await.expect("the session opens");
    let (opening, snapshot) = opened(id, "provider");
    lease
        .save_changes(binding(&*lease).await, vec![opening])
        .await
        .expect("the opening is saved");
    (lease, snapshot)
}

async fn reopen(store: &dyn SessionStorage, id: &SessionId) -> Box<dyn SessionStorageLease> {
    clock::timeout(PATIENCE, async {
        loop {
            match store.open_existing(id.clone()).await {
                Err(StorageError::Busy) => clock::sleep(Duration::from_millis(5)).await,
                answer => return answer.expect("the session opens").expect("it was saved"),
            }
        }
    })
    .await
    .expect("the lease is given back")
}

/// What a caller relies on from any store.
///
/// # Panics
/// Panics when the store breaks a promise.
pub async fn session_storage_contract(harness: &dyn StorageHarness) {
    let store = harness.open().await;
    a_session_has_one_writer(&*store).await;
    a_saved_plan_is_answered_again_and_not_changed(&*store).await;
    a_refused_plan_leaves_nothing(&*store).await;
    an_erased_session_starts_over(&*store).await;
    store.shutdown().await.expect("the store shuts down");
}

async fn a_session_has_one_writer(store: &dyn SessionStorage) {
    let id = session("contract-writer");
    for _ in 0..2 {
        let missing = store.open_existing(id.clone()).await;
        assert!(
            matches!(missing, Ok(None)),
            "a session nobody opened does not exist"
        );
    }
    let (lease, snapshot) = begin(store, &id).await;
    assert_eq!(published(store, &id).await, Some(snapshot.clone()));
    assert!(matches!(
        store.open(id.clone()).await,
        Err(StorageError::Busy)
    ));
    assert!(matches!(
        store.open_existing(id.clone()).await,
        Err(StorageError::Busy)
    ));
    let (_other, _) = begin(store, &session("contract-writer-other")).await;
    drop(lease);
    let lease = reopen(store, &id).await;
    assert_eq!(load(&*lease).await.snapshot(), Some(&snapshot));
}

async fn a_saved_plan_is_answered_again_and_not_changed(store: &dyn SessionStorage) {
    let id = session("contract-retry");
    let lease = store.open(id.clone()).await.expect("the session opens");
    let first = binding(&*lease).await;
    let (opening, snapshot) = opened(&id, "provider");
    let receipt = lease
        .save_changes(first.clone(), vec![opening.clone()])
        .await
        .expect("the opening is saved");
    assert_eq!(binding(&*lease).await, *receipt.next());
    let again = lease
        .save_changes(first.clone(), vec![opening.clone()])
        .await;
    assert_eq!(again.expect("a lost answer is given again"), receipt);

    let (changed, _) = opened(&id, "another-provider");
    refused(lease.save_changes(first.clone(), vec![changed]).await);
    let replaced = receipt.next().clone();
    let (next, extended) = moved(&snapshot, "extended");
    let receipt = lease
        .save_changes(first, vec![opening, next])
        .await
        .expect("a retry may add to what is saved");
    assert_eq!(receipt.units(), 2);
    let (late, _) = moved(&extended, "late");
    refused(lease.save_changes(replaced, vec![late]).await);
    let after = load(&*lease).await;
    assert_eq!(after.state(), SessionLoadState::Published);
    assert_eq!(after.snapshot(), Some(&extended));
    assert_eq!(after.binding(), receipt.next());
    assert_eq!(published(store, &id).await, Some(extended));
}

async fn a_refused_plan_leaves_nothing(store: &dyn SessionStorage) {
    let id = session("contract-refused");
    let (lease, snapshot) = begin(store, &id).await;
    let before = binding(&*lease).await;
    let (next, _) = moved(&snapshot, "valid");
    let (opened_twice, _) = opened(&id, "provider");
    let (other, _) = begin(store, &session("contract-refused-other")).await;
    let foreign = binding(&*other).await;

    let invalid_later = vec![next.clone(), opened_twice];
    refused(lease.save_changes(before.clone(), invalid_later).await);
    refused(lease.save_changes(before.clone(), Vec::new()).await);
    refused(lease.save_changes(foreign, vec![next]).await);
    let after = load(&*lease).await;
    assert_eq!(after.snapshot(), Some(&snapshot));
    assert_eq!(*after.binding(), before);
    assert_eq!(after.state(), SessionLoadState::Published);
    let (another, moved_on) = moved(&snapshot, "another");
    lease
        .save_changes(before, vec![another])
        .await
        .expect("nothing of the refused plan is in the way");
    assert_eq!(load(&*lease).await.snapshot(), Some(&moved_on));
}

async fn an_erased_session_starts_over(store: &dyn SessionStorage) {
    let id = session("contract-erased");
    let lease = store.open(id.clone()).await.expect("the session opens");
    let old = binding(&*lease).await;
    let (opening, _) = opened(&id, "provider");
    lease
        .save_changes(old.clone(), vec![opening.clone()])
        .await
        .expect("the opening is saved");
    lease.erase().await.expect("the history is erased");
    let empty = load(&*lease).await;
    assert!(empty.snapshot().is_none());
    assert_eq!(published(store, &id).await, None);
    refused(lease.save_changes(old, vec![opening]).await);
    let still_empty = load(&*lease).await;
    assert!(still_empty.snapshot().is_none());
    assert_eq!(still_empty.state(), SessionLoadState::Published);
    assert_eq!(still_empty.binding(), empty.binding());
    let (opening, snapshot) = opened(&id, "provider-after-erase");
    lease
        .save_changes(empty.binding().clone(), vec![opening])
        .await
        .expect("a new history begins");
    assert_eq!(load(&*lease).await.snapshot(), Some(&snapshot));
}

/// What a caller relies on from a store whose sessions outlive it.
///
/// # Panics
/// Panics when the store breaks a promise.
pub async fn saved_session_contract(harness: &dyn StorageHarness, faults: &dyn StorageFaults) {
    a_session_outlives_its_store(harness).await;
    a_refused_plan_is_not_found_later(harness).await;
    an_erased_history_stays_erased(harness).await;
    an_interrupted_save_shows_the_state_before_it(harness, faults).await;
    a_store_opened_after_an_interrupted_save_goes_on(harness, faults).await;
    a_forgotten_save_keeps_the_lease_until_it_ends(harness, faults).await;
    a_damaged_record_fails_its_own_session(harness, faults).await;
}

async fn a_session_outlives_its_store(harness: &dyn StorageHarness) {
    let id = session("contract-outlives");
    let store = harness.open().await;
    let (lease, snapshot) = begin(&*store, &id).await;
    let saved = binding(&*lease).await;
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
    drop(store);
    let store = harness.open().await;
    let lease = reopen(&*store, &id).await;
    let loaded = load(&*lease).await;
    assert_eq!(loaded.snapshot(), Some(&snapshot));
    assert_eq!(loaded.binding().base(), saved.base());
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
}

async fn a_refused_plan_is_not_found_later(harness: &dyn StorageHarness) {
    let id = session("contract-refused-later");
    let store = harness.open().await;
    let (lease, snapshot) = begin(&*store, &id).await;
    let (next, _) = moved(&snapshot, "valid");
    let (opened_twice, _) = opened(&id, "provider");
    let plan = vec![next, opened_twice];
    refused(lease.save_changes(binding(&*lease).await, plan).await);
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
    drop(store);

    let store = harness.open().await;
    let lease = reopen(&*store, &id).await;
    assert_eq!(load(&*lease).await.snapshot(), Some(&snapshot));
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
}

async fn an_erased_history_stays_erased(harness: &dyn StorageHarness) {
    let id = session("contract-stays-erased");
    let store = harness.open().await;
    let (lease, _) = begin(&*store, &id).await;
    lease.erase().await.expect("the history is erased");
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
    drop(store);

    let store = harness.open().await;
    let lease = store.open(id.clone()).await.expect("the session opens");
    let empty = load(&*lease).await;
    assert!(empty.snapshot().is_none());
    let (opening, snapshot) = opened(&id, "provider-after-erase");
    lease
        .save_changes(empty.binding().clone(), vec![opening])
        .await
        .expect("a new history begins");
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
    drop(store);

    let store = harness.open().await;
    let lease = reopen(&*store, &id).await;
    assert_eq!(load(&*lease).await.snapshot(), Some(&snapshot));
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
}

async fn an_interrupted_save_shows_the_state_before_it(
    harness: &dyn StorageHarness,
    faults: &dyn StorageFaults,
) {
    let store = harness.open().await;
    for kept in 0..=MOST_RECORDS {
        assert!(kept < MOST_RECORDS, "the save never got through");
        let id = session(&format!("contract-interrupted-{kept}"));
        let (lease, before) = begin(&*store, &id).await;
        let original = binding(&*lease).await;
        let Plan { units, states } = plan(&before, "interrupted");
        faults.refuse_after(kept).await;
        let answer = lease.save_changes(original.clone(), units.clone()).await;
        if answer.is_ok() {
            faults.accept().await;
            assert!(kept > UNITS as u64 + 1, "one unit takes several records");
            break;
        }
        cut_off(answer);
        let seen = load(&*lease).await;
        assert_eq!(seen.snapshot(), Some(&before), "{kept} records were kept");
        assert_eq!(seen.state(), SessionLoadState::Unfinished);
        assert_eq!(*seen.binding(), original);
        assert_eq!(published(&*store, &id).await, Some(before.clone()));
        faults.accept().await;

        if kept > 0 {
            let changed = plan(&before, "changed").units;
            refused(lease.save_changes(original.clone(), changed).await);
            assert_eq!(load(&*lease).await.snapshot(), Some(&before));
        }
        let receipt = lease
            .save_changes(original.clone(), units.clone())
            .await
            .expect("the same save goes on");
        assert_eq!(receipt.units(), UNITS as u64);
        let done = load(&*lease).await;
        assert_eq!(done.snapshot(), states.last());
        assert_eq!(done.state(), SessionLoadState::Published);
        assert_eq!(published(&*store, &id).await.as_ref(), states.last());
        let again = lease.save_changes(original, units).await;
        assert_eq!(again.expect("a lost answer is given again"), receipt);
    }
    store.shutdown().await.expect("the store shuts down");
}

async fn a_store_opened_after_an_interrupted_save_goes_on(
    harness: &dyn StorageHarness,
    faults: &dyn StorageFaults,
) {
    let mut whole_units = Vec::new();
    for kept in 0..=MOST_RECORDS {
        assert!(kept < MOST_RECORDS, "the save never got through");
        let id = session(&format!("contract-restarted-{kept}"));
        let store = harness.open().await;
        let (lease, before) = begin(&*store, &id).await;
        let Plan { units, states } = plan(&before, "lost");
        faults.refuse_after(kept).await;
        let answer = lease.save_changes(binding(&*lease).await, units).await;
        let finished = answer.is_ok();
        if !finished {
            cut_off(answer);
        }
        drop(lease);
        store.shutdown().await.expect("the store shuts down");
        drop(store);
        faults.accept().await;
        if finished {
            break;
        }

        let store = harness.open().await;
        let lease = reopen(&*store, &id).await;
        let found = load(&*lease).await;
        assert_eq!(found.state(), SessionLoadState::Published);
        let whole = states
            .iter()
            .position(|state| found.snapshot() == Some(state))
            .expect("the state after a whole number of units");
        whole_units.push(whole);
        assert_eq!(published(&*store, &id).await.as_ref(), found.snapshot());
        let (next, after) = moved(&states[whole], "next");
        lease
            .save_changes(found.binding().clone(), vec![next])
            .await
            .expect("the session goes on from there");
        assert_eq!(load(&*lease).await.snapshot(), Some(&after));
        drop(lease);
        store.shutdown().await.expect("the store shuts down");
    }
    assert!(whole_units.is_sorted(), "{whole_units:?}");
    assert!(whole_units.len() > UNITS + 1, "a cut inside a unit");
    whole_units.dedup();
    assert_eq!(whole_units, [0, 1, 2, 3], "no whole unit is lost");
}

async fn a_forgotten_save_keeps_the_lease_until_it_ends(
    harness: &dyn StorageHarness,
    faults: &dyn StorageFaults,
) {
    let id = session("contract-forgotten");
    let store = harness.open().await;
    let (lease, before) = begin(&*store, &id).await;
    let original = binding(&*lease).await;
    let Plan { units, states } = plan(&before, "forgotten");
    let after = states.last().expect("a last state");
    let held = faults.hold().await;
    let mut save = lease.save_changes(original, units);
    assert!(matches!(
        save.as_mut().poll(&mut Context::from_waker(Waker::noop())),
        Poll::Pending
    ));
    clock::sleep(Duration::from_millis(200)).await;
    drop(save);
    drop(lease);
    for _ in 0..5 {
        assert!(
            matches!(store.open(id.clone()).await, Err(StorageError::Busy)),
            "a write that has not ended still owns the session"
        );
        clock::sleep(Duration::from_millis(20)).await;
    }
    drop(held);
    let lease = reopen(&*store, &id).await;
    let found = load(&*lease).await;
    assert_eq!(
        found.snapshot(),
        Some(after),
        "a save goes on without the caller that began it"
    );
    let (next, last) = moved(after, "after-forgotten");
    lease
        .save_changes(found.binding().clone(), vec![next])
        .await
        .expect("the next writer goes on");
    assert_eq!(load(&*lease).await.snapshot(), Some(&last));
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
}

async fn a_damaged_record_fails_its_own_session(
    harness: &dyn StorageHarness,
    faults: &dyn StorageFaults,
) {
    let (sound, damaged) = (session("contract-sound"), session("contract-damaged"));
    let store = harness.open().await;
    let (lease, snapshot) = begin(&*store, &sound).await;
    drop(lease);
    let (lease, _) = begin(&*store, &damaged).await;
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
    drop(store);
    faults.damage_last().await;

    let store = harness.open().await;
    let answer = match store.open_existing(damaged.clone()).await {
        Ok(lease) => lease.expect("it was saved").load().await.map(drop),
        Err(error) => Err(error),
    };
    assert!(
        matches!(answer, Err(StorageError::Corrupt(_))),
        "a damaged record is named as such, not read: {answer:?}"
    );
    let lease = reopen(&*store, &sound).await;
    assert_eq!(load(&*lease).await.snapshot(), Some(&snapshot));
    drop(lease);
    store.shutdown().await.expect("the store shuts down");
}
