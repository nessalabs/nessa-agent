use super::*;

#[test]
fn deterministic_fault_injection_batch_holds_all_invariants() {
    let profile = FaultProfile::default();
    let totals = run_seed_batch(0x7e4a_0001, 256, 80, profile)
        .unwrap_or_else(|failure| panic!("simulation failed: {failure:?}"));
    assert!(totals.aborted_commits > 0);
    assert!(totals.late_acks > 0);
    assert!(totals.disconnects > 0);
    assert!(totals.closing_refusals > 0);
}

#[test]
fn run_seed_batch_matches_per_seed_outcomes_with_non_zero_steps_and_faults() {
    let profile = FaultProfile::default();
    let start_seed = 0x51a0_0001;
    let count = 32_u64;
    let steps_per_seed = 60_usize;

    let batch_totals = run_seed_batch(start_seed, count, steps_per_seed, profile)
        .unwrap_or_else(|failure| panic!("batch simulation failed: {failure:?}"));

    let mut manual_totals = FaultCounts::default();
    let mut total_steps = 0_usize;
    let mut total_audits = 0_usize;
    for offset in 0..count {
        let seed = start_seed.wrapping_add(offset);
        let outcome = run_seed(seed, steps_per_seed, profile)
            .unwrap_or_else(|failure| panic!("seed {seed} failed: {failure:?}"));
        assert_eq!(outcome.seed, seed);
        assert_eq!(outcome.steps_executed, steps_per_seed);
        assert_eq!(outcome.disk_file.as_ref(), outcome.final_state.file());
        assert_eq!(outcome.disk_pending.as_ref(), outcome.final_state.pending());
        total_steps += outcome.steps_executed;
        total_audits += outcome.audit_log.len();
        manual_totals.aborted_commits += outcome.faults.aborted_commits;
        manual_totals.late_acks += outcome.faults.late_acks;
        manual_totals.disconnects += outcome.faults.disconnects;
        manual_totals.reordered_acks += outcome.faults.reordered_acks;
        manual_totals.closing_refusals += outcome.faults.closing_refusals;
    }

    assert_eq!(batch_totals, manual_totals);
    assert_eq!(total_steps, (count as usize) * steps_per_seed);
    assert!(total_steps > 0);
    assert!(total_audits > 0);
    assert!(batch_totals.aborted_commits > 0);
    assert!(batch_totals.late_acks > 0);
    assert!(batch_totals.disconnects > 0);
    assert!(batch_totals.closing_refusals > 0);
}

#[test]
fn same_seed_reproduces_identical_outcome_and_audit_log() {
    let profile = FaultProfile {
        aborted_commit_pct: 20,
        late_ack_pct: 35,
        disconnect_pct: 20,
        reorder_ack_pct: 30,
    };
    let first = run_seed(0xdead_beef_0042, 120, profile).expect("first run");
    let second = run_seed(0xdead_beef_0042, 120, profile).expect("second run");
    assert_eq!(first, second);
    assert_eq!(first.steps_executed, 120);
    assert_eq!(first.disk_file.as_ref(), first.final_state.file());
    assert_eq!(first.disk_pending.as_ref(), first.final_state.pending());
}

#[test]
fn aborted_commit_rolls_back_and_reconcile_recovers() {
    let mut rng = SplitMix64::new(7);
    let mut world = SimWorld {
        state: RecordState::try_new(
            Some(RowState {
                title: "old".to_owned(),
                ended: false,
                saved_memory: true,
            }),
            Some(FileState {
                generation: 1,
                title: "old".to_owned(),
            }),
            None,
            Retention {
                stores_saves: true,
                retained: true,
                frozen: false,
            },
        )
        .expect("valid state"),
        disk_file: Some(FileState {
            generation: 1,
            title: "old".to_owned(),
        }),
        disk_pending: None,
        helper_title: Some("old".to_owned()),
        in_flight_renames: Vec::new(),
        in_flight_closes: Vec::new(),
        audit_log: Vec::new(),
        faults: FaultCounts::default(),
    };

    let always_abort = FaultProfile {
        aborted_commit_pct: 100,
        late_ack_pct: 0,
        disconnect_pct: 0,
        reorder_ack_pct: 0,
    };
    let rename = RecordEvent::RenameRequest {
        title: "new".to_owned(),
        initiator: "org:ana".to_owned(),
    };
    world
        .apply_step(&rename, &mut rng, always_abort)
        .expect("faulted step remains lawful");
    assert_eq!(world.faults.aborted_commits, 1);
    assert_eq!(world.state.file().unwrap().title, "old");
    assert!(world.audit_log.is_empty());

    let clean = FaultProfile {
        aborted_commit_pct: 0,
        late_ack_pct: 0,
        disconnect_pct: 0,
        reorder_ack_pct: 0,
    };
    world
        .apply_step(&rename, &mut rng, clean)
        .expect("retry succeeds");
    assert_eq!(world.state.file().unwrap().title, "new");
    assert!(matches!(
        world.state.pending(),
        Some(ResumePending::Title { generation: 1 })
    ));
    assert_eq!(world.audit_log.len(), 1);
    assert_eq!(world.audit_log[0].fact, ResumeFact::Title);

    world
        .apply_step(&RecordEvent::Reconcile, &mut rng, clean)
        .expect("reconcile retries rename ask");
    world
        .apply_step(
            &RecordEvent::TitleReconciled {
                title: "new".to_owned(),
            },
            &mut rng,
            clean,
        )
        .expect("reconcile settles title");
    assert!(world.state.pending().is_none());
    assert_eq!(world.disk_pending, None);
    assert_eq!(world.disk_file.as_ref(), world.state.file());
}

#[test]
fn concurrent_rename_close_disconnect_and_late_ack_preserve_person_audit() {
    let mut rng = SplitMix64::new(99);
    let clean = FaultProfile {
        aborted_commit_pct: 0,
        late_ack_pct: 0,
        disconnect_pct: 0,
        reorder_ack_pct: 0,
    };
    let mut world = SimWorld {
        state: RecordState::try_new(
            Some(RowState {
                title: "shell".to_owned(),
                ended: false,
                saved_memory: true,
            }),
            Some(FileState {
                generation: 2,
                title: "shell".to_owned(),
            }),
            None,
            Retention {
                stores_saves: true,
                retained: true,
                frozen: false,
            },
        )
        .expect("valid state"),
        disk_file: Some(FileState {
            generation: 2,
            title: "shell".to_owned(),
        }),
        disk_pending: None,
        helper_title: Some("shell".to_owned()),
        in_flight_renames: Vec::new(),
        in_flight_closes: Vec::new(),
        audit_log: Vec::new(),
        faults: FaultCounts::default(),
    };

    world
        .apply_step(
            &RecordEvent::RenameRequest {
                title: "logs".to_owned(),
                initiator: "org:ana".to_owned(),
            },
            &mut rng,
            clean,
        )
        .expect("rename");
    world
        .apply_step(
            &RecordEvent::CloseRequest {
                initiator: "org:ben".to_owned(),
            },
            &mut rng,
            clean,
        )
        .expect("close");
    world
        .apply_step(
            &RecordEvent::RenameRequest {
                title: "late".to_owned(),
                initiator: "org:ana".to_owned(),
            },
            &mut rng,
            clean,
        )
        .expect("refused during close");
    assert_eq!(world.faults.closing_refusals, 1);

    world
        .apply_step(
            &RecordEvent::RenameAccepted {
                title: "logs".to_owned(),
                initiator: "org:ana".to_owned(),
            },
            &mut rng,
            clean,
        )
        .expect("late rename ack ignored during close");
    world
        .apply_step(
            &RecordEvent::Reconnect { bring_back: true },
            &mut rng,
            clean,
        )
        .expect("reconnect respects person close");
    world
        .apply_step(
            &RecordEvent::CloseAck {
                outcome: Ack::Unknown,
                initiator: "org:ben".to_owned(),
            },
            &mut rng,
            clean,
        )
        .expect("unknown ack keeps close");
    world
        .apply_step(&RecordEvent::Exited, &mut rng, clean)
        .expect("exit discharges person close");

    assert!(world.state.file().is_none());
    assert!(world.state.pending().is_none());
    assert!(world.audit_log.iter().any(|entry| {
        entry.fact == ResumeFact::Forget
            && entry.cause == ResumeCause::Person
            && entry.initiator == "org:ben"
    }));
}
