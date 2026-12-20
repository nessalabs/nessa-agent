use std::time::Duration;

use nessa_deployment_core::StoreIncarnation;
use nessa_sandbox::{
    domain::{
        lifecycle::{self, Decide, Hello, Wake, WakeRefusal},
        InstanceState, Listed, ProviderKind, SandboxRecord, SandboxState,
    },
    Generation, InstanceKey, InstanceNonce, ProviderInstanceId, SandboxId, SnapshotRef,
};

const CHAT: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";
fn mine() -> StoreIncarnation {
    incarnation(1)
}

fn incarnation(byte: u8) -> StoreIncarnation {
    StoreIncarnation::from_bytes([byte; 16])
}

fn at(now_ms: u64) -> Decide {
    Decide {
        store: mine(),
        now_ms,
    }
}

fn sandbox() -> SandboxId {
    SandboxId::for_conversation(CHAT).unwrap()
}

fn states() -> Vec<SandboxState> {
    vec![
        SandboxState::Asleep,
        SandboxState::Waking {
            asked_at_ms: 10,
            attempt: 1,
        },
        SandboxState::Awake {
            instance: InstanceNonce([1; 16]),
            since_ms: 10,
        },
        SandboxState::Stopping { asked_at_ms: 10 },
        SandboxState::Destroying,
    ]
}

fn snapshot(generation: u64) -> SnapshotRef {
    SnapshotRef {
        id: format!("snap-{generation}"),
        generation: Generation::new(generation).unwrap(),
        bytes: 10,
        sha256: [generation as u8; 32],
    }
}

fn records() -> Vec<SandboxRecord> {
    let mut all = Vec::new();
    for state in states() {
        for store in [mine(), incarnation(2)] {
            for generation in [1, 2] {
                for snap in [None, Some(snapshot(1))] {
                    all.push(SandboxRecord {
                        sandbox: sandbox(),
                        conversation: CHAT.to_owned(),
                        store,
                        generation: Generation::new(generation).unwrap(),
                        state,
                        snapshot: snap,
                        provider: ProviderKind::Memory,
                        spec_digest: [0; 32],
                        last_active_ms: 0,
                    });
                }
            }
        }
    }
    all
}

fn keys() -> Vec<InstanceKey> {
    let mut all = Vec::new();
    for store in [mine(), incarnation(2)] {
        for generation in 1..=3 {
            all.push(InstanceKey {
                sandbox: sandbox(),
                store,
                generation: Generation::new(generation).unwrap(),
            });
        }
    }
    all
}

#[test]
fn every_wake_asks_a_new_key_of_the_leaders_incarnation() {
    match lifecycle::wake(&sandbox(), None, ProviderKind::Memory, [0; 32], at(5)).unwrap() {
        Wake::Ask { next, restore_from } => {
            assert_eq!(next.generation, Generation::FIRST);
            assert_eq!(next.store, mine());
            assert_eq!(restore_from, None);
        }
        other => panic!("{other:?}"),
    }
    for record in records() {
        let decided = lifecycle::wake(
            &sandbox(),
            Some(&record),
            ProviderKind::Memory,
            [0; 32],
            at(5),
        );
        match (&record.state, record.store == mine(), decided) {
            (_, false, Err(WakeRefusal::RollForwardFirst)) => {}
            (SandboxState::Asleep, true, Ok(Wake::Ask { next, restore_from })) => {
                assert!(next.generation > record.generation, "{record:?}");
                assert_eq!(next.store, mine());
                assert_eq!(restore_from, record.snapshot, "work is restored");
                assert!(matches!(next.state, SandboxState::Waking { .. }));
            }
            (
                SandboxState::Waking { .. } | SandboxState::Awake { .. },
                true,
                Ok(Wake::AlreadyLive),
            ) => {}
            (SandboxState::Stopping { .. }, true, Err(WakeRefusal::Stopping)) => {}
            (SandboxState::Destroying, true, Err(WakeRefusal::Destroyed)) => {}
            (_, _, decided) => panic!("{record:?} decided {decided:?}"),
        }
    }
}

#[test]
fn a_hello_is_accepted_only_for_the_live_records_key() {
    for record in records() {
        for key in keys() {
            for nonce in [InstanceNonce([1; 16]), InstanceNonce([2; 16])] {
                let decided = lifecycle::hello(Some(&record), &key, nonce, at(50));
                let live = match record.state {
                    SandboxState::Waking { .. } => true,
                    SandboxState::Awake { instance, .. } => instance == nonce,
                    _ => false,
                };
                let expected = key == record.instance_key() && key.store == mine() && live;
                match decided {
                    Hello::Accept { next } => {
                        assert!(expected, "{record:?} accepted {key} {nonce}");
                        assert_eq!(next.instance_key(), key);
                        assert_eq!(
                            next.last_active_ms, 50,
                            "every accepted hello writes the record"
                        );
                        match record.state {
                            SandboxState::Waking { .. } => assert_eq!(
                                next.state,
                                SandboxState::Awake {
                                    instance: nonce,
                                    since_ms: 50
                                }
                            ),
                            _ => assert_eq!(next.state, record.state),
                        }
                    }
                    Hello::Refuse(_) => assert!(!expected, "{record:?} refused {key} {nonce}"),
                }
            }
        }
    }
}

#[test]
fn a_reset_sleeps_with_no_snapshot_and_retires_the_generation() {
    for record in records() {
        match lifecycle::reset(&record, at(9)) {
            Ok(reset) => {
                assert_eq!(record.store, mine());
                assert!(!matches!(
                    record.state,
                    SandboxState::Stopping { .. } | SandboxState::Destroying
                ));
                assert_eq!(reset.next.state, SandboxState::Asleep);
                assert_eq!(reset.next.snapshot, None);
                assert_eq!(reset.next.generation, record.generation);
                assert_eq!(reset.retire, record.instance_key());
                assert_eq!(reset.discarded, record.snapshot);
                assert!(
                    lifecycle::serving_key(&reset.next).is_none(),
                    "no instance serves a reset sandbox, so the sweep collects the old one"
                );
            }
            Err(_) => assert!(
                record.store != mine()
                    || matches!(
                        record.state,
                        SandboxState::Stopping { .. } | SandboxState::Destroying
                    )
            ),
        }
    }
}

#[test]
fn a_destroyed_sandbox_never_wakes_and_serves_nothing() {
    for record in records() {
        let destroyed = lifecycle::destroy(&sandbox(), Some(&record), ProviderKind::Memory, at(1));
        let after = destroyed.next.clone().unwrap_or(record.clone());
        assert_eq!(after.state, SandboxState::Destroying);
        assert_eq!(after.snapshot, None);
        assert_eq!(destroyed.discarded, record.snapshot);
        assert!(lifecycle::serving_key(&after).is_none());
        let at_store = Decide {
            store: after.store,
            now_ms: 1,
        };
        assert_eq!(
            lifecycle::wake(
                &sandbox(),
                Some(&after),
                ProviderKind::Memory,
                [0; 32],
                at_store
            ),
            Err(WakeRefusal::Destroyed)
        );
        assert_eq!(lifecycle::roll_forward(&after, at(1)), None);
    }
}

#[test]
fn a_foreign_record_rolls_forward_asleep_keeping_its_work() {
    for record in records() {
        match lifecycle::roll_forward(&record, at(1)) {
            Some(next) => {
                assert_ne!(record.store, mine());
                assert_eq!(next.store, mine());
                assert_eq!(next.state, SandboxState::Asleep);
                assert_eq!(next.snapshot, record.snapshot);
                assert_eq!(next.generation, record.generation);
            }
            None => assert!(record.store == mine() || record.state == SandboxState::Destroying),
        }
    }
}

#[test]
fn only_an_awake_generation_of_this_store_is_given_up_and_its_snapshot_is_kept() {
    for record in records() {
        let given_up = lifecycle::give_up(&record, at(3));
        let expected = matches!(record.state, SandboxState::Awake { .. }) && record.store == mine();
        assert_eq!(given_up.is_some(), expected, "{record:?}");
        if let Some(next) = given_up {
            assert_eq!(next.state, SandboxState::Stopping { asked_at_ms: 3 });
            assert_eq!(next.snapshot, record.snapshot);
            assert_eq!(next.generation, record.generation);
        }
    }
}

#[test]
fn only_an_awake_generations_snapshot_commits() {
    for record in records() {
        for generation in [1, 2] {
            let committed = lifecycle::commit_snapshot(&record, snapshot(generation), at(3));
            let expected = matches!(record.state, SandboxState::Awake { .. })
                && record.store == mine()
                && record.generation.get() == generation;
            assert_eq!(committed.is_some(), expected, "{record:?} g{generation}");
            if let Some(stopping) = committed {
                assert_eq!(stopping.next.snapshot, Some(snapshot(generation)));
                assert_eq!(stopping.replaced, record.snapshot);
                assert!(matches!(stopping.next.state, SandboxState::Stopping { .. }));
            }
        }
    }
}

#[test]
fn a_waking_record_times_out_only_past_the_budget() {
    let budget = Duration::from_secs(1);
    for record in records() {
        assert_eq!(lifecycle::wake_timeout(&record, budget, at(500)), None);
        let late = lifecycle::wake_timeout(&record, budget, at(10 + 1000));
        let expected =
            matches!(record.state, SandboxState::Waking { .. }) && record.store == mine();
        assert_eq!(late.is_some(), expected, "{record:?}");
    }
}

#[test]
fn the_sweep_spares_only_the_serving_key() {
    let instances: Vec<Listed> = keys()
        .into_iter()
        .flat_map(|key| {
            [
                InstanceState::Running,
                InstanceState::Stopped,
                InstanceState::Gone,
            ]
            .into_iter()
            .map(move |state| Listed {
                key: key.clone(),
                instance: ProviderInstanceId(key.name()),
                state,
            })
        })
        .collect();
    for record in records().into_iter().map(Some).chain([None]) {
        let serving = record.as_ref().and_then(lifecycle::serving_key);
        let orphans = lifecycle::orphans(record.as_ref(), &instances);
        for listed in &instances {
            let collected = orphans.iter().any(|orphan| orphan == &listed);
            let expected =
                Some(&listed.key) != serving.as_ref() && listed.state != InstanceState::Gone;
            assert_eq!(collected, expected, "{record:?} {listed:?}");
        }
    }
}

#[test]
fn destroying_a_sandbox_with_no_record_leaves_a_tombstone() {
    let destroyed = lifecycle::destroy(&sandbox(), None, ProviderKind::Memory, at(5));
    let tombstone = destroyed.next.unwrap();
    assert_eq!(tombstone.state, SandboxState::Destroying);
    assert_eq!(tombstone.store, mine());
    assert_eq!(destroyed.discarded, None);
    assert_eq!(
        lifecycle::wake(
            &sandbox(),
            Some(&tombstone),
            ProviderKind::Memory,
            [0; 32],
            at(6)
        ),
        Err(WakeRefusal::Destroyed)
    );
}

#[test]
fn a_runner_is_lost_only_when_absent_and_quiet_past_the_budget() {
    let budget = Duration::from_secs(90);
    for record in records() {
        for absent in [Duration::ZERO, budget - Duration::from_millis(1), budget] {
            for now_ms in [
                record.last_active_ms,
                record.last_active_ms + 89_999,
                record.last_active_ms + 90_000,
            ] {
                let decide = Decide {
                    store: mine(),
                    now_ms,
                };
                let expected = matches!(record.state, SandboxState::Awake { .. })
                    && record.store == mine()
                    && absent >= budget
                    && now_ms - record.last_active_ms >= 90_000;
                assert_eq!(
                    lifecycle::runner_lost(&record, absent, budget, decide),
                    expected,
                    "{record:?} {absent:?} {now_ms}"
                );
            }
        }
    }
}

#[test]
fn settle_sleeps_a_stopping_or_lost_record_only_at_rest() {
    for record in records() {
        for state in [
            InstanceState::Absent,
            InstanceState::Starting,
            InstanceState::Running,
            InstanceState::Stopping,
            InstanceState::Stopped,
            InstanceState::Gone,
        ] {
            let settled = lifecycle::settle(&record, state);
            let expected = match record.state {
                SandboxState::Stopping { .. } => state.at_rest(),
                SandboxState::Awake { .. } => state == InstanceState::Gone,
                _ => false,
            };
            assert_eq!(settled.is_some(), expected);
        }
    }
}
