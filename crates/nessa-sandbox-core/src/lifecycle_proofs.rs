use std::time::Duration;

use crate::ids::{Generation, InstanceKeyCore, InstanceNonce, SandboxIdentity, SnapshotRefCore};
use crate::instance::{InstanceState, ProviderKind};
use crate::lifecycle::{
    commit_snapshot, destroy, give_up, hello, is_orphan, reset, roll_forward, runner_lost,
    serving_key, settle, wake, wake_timeout, Decide, HelloCore, HelloRefusal, ResetRefusal,
    WakeCore, WakeRefusal,
};
use crate::record::{SandboxRecordCore, SandboxState};

type Record = SandboxRecordCore<u8, u8, u8, u8, u8>;
type Key = InstanceKeyCore<u8, u8>;
type Snapshot = SnapshotRefCore<u8, u8>;

impl SandboxIdentity for u8 {
    type Conversation = u8;

    fn conversation_id(&self) -> Self::Conversation {
        *self
    }
}

fn any_duration() -> Duration {
    let secs: u64 = kani::any();
    let nanos: u32 = kani::any();
    kani::assume(nanos < 1_000_000_000);
    Duration::new(secs, nanos)
}

#[kani::proof]
fn proof_destroying_is_terminal() {
    let mut record: Record = kani::any();
    record.state = SandboxState::Destroying;
    let at: Decide<u8> = kani::any();
    let sandbox: u8 = kani::any();
    let provider: ProviderKind = kani::any();
    let spec_digest: u8 = kani::any();
    let key: Key = kani::any();
    let nonce: InstanceNonce = kani::any();
    let budget = any_duration();
    let absent = any_duration();
    let snap: Snapshot = kani::any();
    let inst_state: InstanceState = kani::any();

    let wake_res = wake(&sandbox, Some(&record), provider, spec_digest, at);
    if record.store == at.store {
        assert_eq!(wake_res, Err(WakeRefusal::Destroyed));
    } else {
        assert_eq!(wake_res, Err(WakeRefusal::RollForwardFirst));
    }
    kani::cover!(record.store == at.store);
    kani::cover!(record.store != at.store);

    assert!(matches!(
        hello(Some(&record), &key, nonce, at),
        HelloCore::Refuse(_)
    ));
    assert!(wake_timeout(&record, budget, at).is_none());
    assert!(commit_snapshot(&record, snap, at).is_none());
    assert!(give_up(&record, at).is_none());
    assert!(settle(&record, inst_state).is_none());
    assert!(matches!(
        reset(&record, at),
        Err(ResetRefusal::Destroyed | ResetRefusal::RollForwardFirst)
    ));
    assert!(roll_forward(&record, at).is_none());
    assert!(!runner_lost(&record, absent, budget, at));
    assert!(serving_key(&record).is_none());

    let destroyed = destroy(&sandbox, Some(&record), provider, at);
    assert_eq!(destroyed.discarded, record.snapshot);
    match destroyed.next {
        None => {
            assert!(record.snapshot.is_none());
        }
        Some(next) => {
            assert!(record.snapshot.is_some());
            assert_eq!(next.state, SandboxState::Destroying);
            assert!(next.snapshot.is_none());
        }
    }
    kani::cover!(record.snapshot.is_some());
    kani::cover!(record.snapshot.is_none());
}

#[kani::proof]
fn proof_serving_key_only_when_active() {
    let record: Record = kani::any();
    let key = serving_key(&record);
    let active = matches!(
        record.state,
        SandboxState::Waking { .. } | SandboxState::Awake { .. } | SandboxState::Stopping { .. }
    );
    assert_eq!(key.is_some(), active);
    if let Some(ref k) = key {
        assert_eq!(*k, record.instance_key());
    }

    let listed_key: Key = kani::any();
    let listed_state: InstanceState = kani::any();
    let orphan = is_orphan(key.as_ref(), &listed_key, listed_state);
    if listed_state == InstanceState::Gone {
        assert!(!orphan);
    }
    if key.as_ref() == Some(&listed_key) {
        assert!(!orphan);
    }

    kani::cover!(matches!(record.state, SandboxState::Asleep));
    kani::cover!(matches!(record.state, SandboxState::Waking { .. }));
    kani::cover!(matches!(record.state, SandboxState::Awake { .. }));
    kani::cover!(matches!(record.state, SandboxState::Stopping { .. }));
    kani::cover!(matches!(record.state, SandboxState::Destroying));
    kani::cover!(orphan);
    kani::cover!(!orphan && listed_state != InstanceState::Gone);
}

#[kani::proof]
fn proof_timeout_and_runner_lost_no_overflow() {
    let record: Record = kani::any();
    let at: Decide<u8> = kani::any();
    let budget = any_duration();
    let absent = any_duration();

    let timed_out = wake_timeout(&record, budget, at);
    if let Some(ref next) = timed_out {
        assert!(matches!(record.state, SandboxState::Waking { .. }));
        assert_eq!(record.store, at.store);
        assert_eq!(next.state, SandboxState::Asleep);
        assert_eq!(next.generation, record.generation);
        assert_eq!(next.store, record.store);
    }

    let lost = runner_lost(&record, absent, budget, at);
    if lost {
        assert!(matches!(record.state, SandboxState::Awake { .. }));
        assert_eq!(record.store, at.store);
        assert!(absent >= budget);
    }

    kani::cover!(timed_out.is_some());
    kani::cover!(timed_out.is_none());
    kani::cover!(budget.as_millis() > u64::MAX as u128);
    kani::cover!(
        matches!(record.state, SandboxState::Waking { asked_at_ms, .. } if at.now_ms < asked_at_ms)
    );
    kani::cover!(lost);
    kani::cover!(!lost && matches!(record.state, SandboxState::Awake { .. }));
}

#[kani::proof]
fn proof_wake_generation_monotonicity_and_exhaustion() {
    let sandbox: u8 = kani::any();
    let provider: ProviderKind = kani::any();
    let spec_digest: u8 = kani::any();
    let at: Decide<u8> = kani::any();

    let fresh = wake::<u8, u8, u8, u8>(&sandbox, None, provider, spec_digest, at);
    match fresh {
        Ok(WakeCore::Ask { next, restore_from }) => {
            assert_eq!(next.generation, Generation::FIRST);
            assert_eq!(next.store, at.store);
            assert_eq!(
                next.state,
                SandboxState::Waking {
                    asked_at_ms: at.now_ms,
                    attempt: 1,
                }
            );
            assert!(restore_from.is_none());
        }
        _ => panic!("fresh wake must ask"),
    }

    let record: Record = kani::any();
    let res = wake(&sandbox, Some(&record), provider, spec_digest, at);
    match &res {
        Ok(WakeCore::Ask { next, restore_from }) => {
            assert_eq!(record.state, SandboxState::Asleep);
            assert_eq!(record.store, at.store);
            assert_eq!(next.generation.get(), record.generation.get() + 1);
            assert!(next.generation.get() <= Generation::MAX);
            assert_eq!(next.store, at.store);
            assert_eq!(
                next.state,
                SandboxState::Waking {
                    asked_at_ms: at.now_ms,
                    attempt: 1,
                }
            );
            assert_eq!(*restore_from, record.snapshot);
        }
        Ok(WakeCore::AlreadyLive) => {
            assert_eq!(record.store, at.store);
            assert!(matches!(
                record.state,
                SandboxState::Waking { .. } | SandboxState::Awake { .. }
            ));
        }
        Err(WakeRefusal::RollForwardFirst) => assert_ne!(record.store, at.store),
        Err(WakeRefusal::Stopping) => {
            assert_eq!(record.store, at.store);
            assert!(matches!(record.state, SandboxState::Stopping { .. }));
        }
        Err(WakeRefusal::Destroyed) => {
            assert_eq!(record.store, at.store);
            assert_eq!(record.state, SandboxState::Destroying);
        }
        Err(WakeRefusal::GenerationExhausted) => {
            assert_eq!(record.store, at.store);
            assert_eq!(record.state, SandboxState::Asleep);
            assert_eq!(record.generation.get(), Generation::MAX);
        }
    }

    kani::cover!(matches!(res, Ok(WakeCore::Ask { .. })));
    kani::cover!(matches!(res, Ok(WakeCore::AlreadyLive)));
    kani::cover!(matches!(res, Err(WakeRefusal::RollForwardFirst)));
    kani::cover!(matches!(res, Err(WakeRefusal::Stopping)));
    kani::cover!(matches!(res, Err(WakeRefusal::Destroyed)));
    kani::cover!(matches!(res, Err(WakeRefusal::GenerationExhausted)));
}

#[kani::proof]
fn proof_hello_key_and_nonce_binding() {
    let current: Option<Record> = kani::any();
    let key: Key = kani::any();
    let nonce: InstanceNonce = kani::any();
    let at: Decide<u8> = kani::any();

    let res = hello(current.as_ref(), &key, nonce, at);
    let expected_accept = key.store == at.store
        && current.as_ref().is_some_and(|record| {
            record.instance_key() == key
                && match record.state {
                    SandboxState::Waking { .. } => true,
                    SandboxState::Awake { instance, .. } => instance == nonce,
                    _ => false,
                }
        });

    match &res {
        HelloCore::Accept { next } => {
            assert!(expected_accept);
            let record = current.as_ref().unwrap();
            assert_eq!(next.instance_key(), key);
            assert_eq!(next.generation, record.generation);
            assert_eq!(next.last_active_ms, at.now_ms);
            match record.state {
                SandboxState::Waking { .. } => {
                    assert_eq!(
                        next.state,
                        SandboxState::Awake {
                            instance: nonce,
                            since_ms: at.now_ms,
                        }
                    );
                }
                SandboxState::Awake { since_ms, .. } => {
                    assert_eq!(
                        next.state,
                        SandboxState::Awake {
                            instance: nonce,
                            since_ms,
                        }
                    );
                }
                _ => panic!("unreachable"),
            }
        }
        HelloCore::Refuse(_) => {
            assert!(!expected_accept);
        }
    }

    kani::cover!(
        matches!(res, HelloCore::Accept { .. })
            && matches!(
                current.as_ref().map(|r| r.state),
                Some(SandboxState::Waking { .. })
            )
    );
    kani::cover!(
        matches!(res, HelloCore::Accept { .. })
            && matches!(
                current.as_ref().map(|r| r.state),
                Some(SandboxState::Awake { .. })
            )
    );
    kani::cover!(matches!(
        res,
        HelloCore::Refuse(HelloRefusal::ForeignIncarnation)
    ));
    kani::cover!(matches!(
        res,
        HelloCore::Refuse(HelloRefusal::ForeignGeneration)
    ));
    kani::cover!(matches!(res, HelloCore::Refuse(HelloRefusal::Destroyed)));
    kani::cover!(
        matches!(res, HelloCore::Refuse(HelloRefusal::Superseded))
            && current.as_ref().is_some_and(|r| r.sandbox != key.sandbox)
    );
}

#[kani::proof]
fn proof_stopping_settle_reset_and_roll_forward_invariants() {
    let record: Record = kani::any();
    let at: Decide<u8> = kani::any();
    let snap: Snapshot = kani::any();
    let inst_state: InstanceState = kani::any();

    let committed = commit_snapshot(&record, snap.clone(), at);
    if let Some(ref stopping) = committed {
        assert!(matches!(record.state, SandboxState::Awake { .. }));
        assert_eq!(record.store, at.store);
        assert_eq!(snap.generation, record.generation);
        assert_eq!(
            stopping.next.state,
            SandboxState::Stopping {
                asked_at_ms: at.now_ms,
            }
        );
        assert_eq!(stopping.next.generation, record.generation);
        assert_eq!(stopping.next.snapshot, Some(snap));
        assert_eq!(stopping.replaced, record.snapshot);
    }

    let given_up = give_up(&record, at);
    if let Some(ref next) = given_up {
        assert!(matches!(record.state, SandboxState::Awake { .. }));
        assert_eq!(record.store, at.store);
        assert_eq!(
            next.state,
            SandboxState::Stopping {
                asked_at_ms: at.now_ms,
            }
        );
        assert_eq!(next.generation, record.generation);
        assert_eq!(next.snapshot, record.snapshot);
    }

    let settled = settle(&record, inst_state);
    if let Some(ref next) = settled {
        assert!(
            (matches!(record.state, SandboxState::Awake { .. })
                && inst_state == InstanceState::Gone)
                || (matches!(record.state, SandboxState::Stopping { .. }) && inst_state.at_rest())
        );
        assert_eq!(next.state, SandboxState::Asleep);
        assert_eq!(next.generation, record.generation);
        assert_eq!(next.snapshot, record.snapshot);
    }

    let reset_res = reset(&record, at);
    if let Ok(ref r) = reset_res {
        assert_eq!(record.store, at.store);
        assert!(matches!(
            record.state,
            SandboxState::Asleep | SandboxState::Waking { .. } | SandboxState::Awake { .. }
        ));
        assert_eq!(r.next.state, SandboxState::Asleep);
        assert!(r.next.snapshot.is_none());
        assert_eq!(r.next.generation, record.generation);
        assert_eq!(r.retire, record.instance_key());
        assert_eq!(r.discarded, record.snapshot);
        assert!(serving_key(&r.next).is_none());
    }

    let rolled = roll_forward(&record, at);
    if let Some(ref next) = rolled {
        assert_ne!(record.store, at.store);
        assert_ne!(record.state, SandboxState::Destroying);
        assert_eq!(next.store, at.store);
        assert_eq!(next.state, SandboxState::Asleep);
        assert_eq!(next.generation, record.generation);
        assert_eq!(next.snapshot, record.snapshot);
    }

    kani::cover!(committed.is_some());
    kani::cover!(given_up.is_some());
    kani::cover!(settled.is_some());
    kani::cover!(reset_res.is_ok());
    kani::cover!(rolled.is_some());
}
