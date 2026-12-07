use std::collections::{BTreeMap, BTreeSet};

use nessa_agent_launch::spec::{launch_spec, LaunchAgent};
use nessa_protocol::sandbox_runner::{
    Ack, Adopt, Cleanup, Data, EgressPolicy, Input, Launch, LaunchRefusal, LeaderFrame, Refused,
    RefusedReason, RunKind, RunnerFrame, Secret, Snapshot, SnapshotFailure, StartTask, Stop,
    WorkloadCertificatePem,
};
use nessa_sandbox_runner::domain::runner::{
    BootFacts, ConnectionId, Effect, Event, Phase, Runner, SnapshotRequest, SnapshotTaken, UidPool,
    MAX_UNACKED_BYTES,
};

const BOOT: &str = "0f1e2d3c-4b5a-4968-8776-655443322110";
const FOREIGN: &str = "11111111-2222-4333-8444-555555555555";
const A: ConnectionId = ConnectionId(1);
const B: ConnectionId = ConnectionId(2);
const BIG: usize = 3 * 1024 * 1024;

fn boot() -> BootFacts {
    BootFacts {
        sandbox: "sbx-00000000-0000-4000-8000-000000000001".to_owned(),
        store_incarnation: BOOT.to_owned(),
        generation: 1,
        instance: "00112233445566778899aabbccddeeff".to_owned(),
        bootstrap: Secret("nsb1.x.y".to_owned()),
        protocol: "p".to_owned(),
        build: "b".to_owned(),
        setup_ms: 40,
        restore_ms: 30,
    }
}

fn adopt(epoch: u64, store: &str) -> LeaderFrame {
    LeaderFrame::Adopt(Adopt {
        epoch,
        store_incarnation: store.to_owned(),
        session: Secret(format!("nss1.{epoch}")),
        proxy: "https://egress.example".to_owned(),
        workload_certificate: WorkloadCertificatePem {
            cert_pem: String::new(),
            key_pem: Secret(String::new()),
            chain_pem: String::new(),
            subject: String::new(),
            expires_at_ms: 0,
        },
        egress_policy: EgressPolicy {
            revision: epoch,
            hosts: Vec::new(),
            git_hosts: Vec::new(),
        },
        idle_report_ms: 0,
    })
}

fn launch(run: &str, epoch: u64) -> LeaderFrame {
    LeaderFrame::Launch(Box::new(Launch {
        run: run.to_owned(),
        cmd_epoch: epoch,
        conversation: "c".to_owned(),
        agent: launch_spec(LaunchAgent::named("claude").unwrap()),
        binding: BTreeMap::new(),
    }))
}

fn task(run: &str, epoch: u64) -> LeaderFrame {
    LeaderFrame::StartTask(StartTask {
        run: run.to_owned(),
        cmd_epoch: epoch,
        argv: vec!["true".to_owned()],
        cwd: "/workspace".to_owned(),
        timeout_ms: 1000,
    })
}

fn cleanup() -> Cleanup {
    Cleanup {
        confirmed: true,
        forced: true,
    }
}

fn alphabet() -> Vec<Event> {
    let mut events = vec![
        Event::Connected(A),
        Event::Connected(B),
        Event::Disconnected(A),
        Event::Frame(A, adopt(1, BOOT)),
        Event::Frame(B, adopt(2, BOOT)),
        Event::Frame(B, adopt(2, FOREIGN)),
        Event::Frame(A, launch("r1", 1)),
        Event::Frame(B, launch("r2", 2)),
        Event::Frame(A, launch("r2", 1)),
        Event::Frame(A, task("t1", 1)),
        Event::Frame(
            A,
            LeaderFrame::Stop(Stop {
                run: "r1".to_owned(),
                cmd_epoch: 1,
                grace_ms: 0,
                kill_ms: 0,
            }),
        ),
        Event::Frame(
            A,
            LeaderFrame::Ack(Ack {
                run: "r1".to_owned(),
                cmd_epoch: 1,
                channel: "acp".to_owned(),
                seq: 0,
            }),
        ),
        Event::Frame(
            A,
            LeaderFrame::Input(Input {
                run: "r1".to_owned(),
                cmd_epoch: 1,
                channel: "acp".to_owned(),
                seq: 0,
                data: Data(b"x".to_vec()),
            }),
        ),
        Event::Frame(
            A,
            LeaderFrame::Snapshot(Snapshot {
                request: "s".to_owned(),
                cmd_epoch: 1,
                upload: None,
            }),
        ),
        Event::Frame(
            A,
            LeaderFrame::Refused(Refused {
                reason: RefusedReason::Superseded,
            }),
        ),
        Event::SnapshotFinished {
            request: SnapshotRequest::Leader {
                request: "s".to_owned(),
                cmd_epoch: 1,
            },
            outcome: Ok(SnapshotTaken {
                bytes: 1,
                sha256: "00".to_owned(),
                tree: "00".to_owned(),
                head: None,
            }),
        },
        Event::Tick { disk_bytes: 0 },
    ];
    for run in ["r1", "r2", "t1"] {
        events.push(Event::RunStarted {
            run: run.to_owned(),
        });
        events.push(Event::ProcessOutput {
            run: run.to_owned(),
            channel: "acp".to_owned(),
            data: vec![0; BIG],
        });
        events.push(Event::RunGone {
            run: run.to_owned(),
            cleanup: cleanup(),
            workspace_changed: false,
        });
    }
    for run in ["r1", "t1"] {
        events.push(Event::RunGone {
            run: run.to_owned(),
            cleanup: Cleanup {
                confirmed: false,
                forced: true,
            },
            workspace_changed: false,
        });
    }
    events.push(Event::Swept {
        uid: 20000,
        confirmed: true,
    });
    events.push(Event::RunNotStarted {
        run: "r1".to_owned(),
        reason: LaunchRefusal::AgentUnavailable,
    });
    events
}

#[derive(Clone)]
struct Walk {
    runner: Runner,
    now: u64,
    exited: bool,
    seen_adopts: BTreeSet<u64>,
}

fn ends(frame: &RunnerFrame, run: &str) -> bool {
    match frame {
        RunnerFrame::Exited(exited) => exited.run == run,
        RunnerFrame::TaskEnded(ended) => ended.run == run,
        RunnerFrame::LaunchRefused(refused) => refused.run == run,
        _ => false,
    }
}

fn connection_of(event: &Event) -> Option<ConnectionId> {
    match event {
        Event::Frame(connection, _) => Some(*connection),
        _ => None,
    }
}

fn check(walk: &mut Walk, event: &Event, trace: &[Event]) {
    let before = walk.runner.clone();
    walk.now += 20_000;
    let effects = walk.runner.handle(walk.now, event.clone());
    let after = &walk.runner;
    let at = || format!("after {trace:#?}\nthen {event:#?}\neffects {effects:#?}");

    assert!(
        after.adopted() >= before.adopted(),
        "AdoptionNeverFalls {}",
        at()
    );
    if after.adopted() != before.adopted() {
        let Event::Frame(_, LeaderFrame::Adopt(adopt)) = event else {
            panic!("the adopted epoch moved without an adopt {}", at());
        };
        assert_eq!(adopt.store_incarnation, BOOT, "AdoptOnlyBoot {}", at());
        walk.seen_adopts.insert(adopt.epoch);
    }
    for (name, run) in after.runs() {
        if run.cmd_epoch < after.adopted() {
            assert_eq!(
                run.phase,
                Phase::Killing,
                "NoLiveRunBelowAdopted {name} {}",
                at()
            );
        }
        if run.phase != Phase::Killing {
            assert!(
                run.unacked_bytes <= MAX_UNACKED_BYTES,
                "UnackedBounded {}",
                at()
            );
        }
    }
    let live_turns = after
        .runs()
        .values()
        .filter(|run| run.kind == RunKind::Turn && run.phase != Phase::Killing)
        .count();
    assert!(live_turns <= 1, "AtMostOneLiveRun {}", at());
    let uids: BTreeSet<u32> = after.runs().values().map(|run| run.uid).collect();
    assert_eq!(uids.len(), after.runs().len(), "UidNeverShared {}", at());
    assert!(
        after.sweeping().is_subset(after.quarantined()),
        "SweepOnlyKillsTheGone (a uid left quarantine with a sweep under way) {}",
        at()
    );

    for effect in &effects {
        assert!(
            !walk.exited || matches!(effect, Effect::Close(_)),
            "an effect after exit {}",
            at()
        );
        match effect {
            Effect::Launch { launch, uid, .. } => {
                assert!(
                    !before.runs().values().any(|run| run.kind == RunKind::Turn),
                    "HomeNeverShared {}",
                    at()
                );
                assert!(
                    !before.quarantined().contains(uid)
                        && !before.runs().values().any(|run| run.uid == *uid),
                    "UidNeverShared (launch) {}",
                    at()
                );
                assert_eq!(
                    launch.cmd_epoch,
                    after.adopted(),
                    "LaunchOnlyAtAdopted {}",
                    at()
                );
                assert_eq!(
                    connection_of(event),
                    after.adopter(),
                    "a launch from another connection {}",
                    at()
                );
                assert!(
                    !before.is_snapshotting(),
                    "a launch during a snapshot {}",
                    at()
                );
            }
            Effect::StartTask { task, uid, .. } => {
                assert!(
                    !before.quarantined().contains(uid)
                        && !before.runs().values().any(|run| run.uid == *uid),
                    "UidNeverShared (task) {}",
                    at()
                );
                assert_eq!(
                    task.cmd_epoch,
                    after.adopted(),
                    "LaunchOnlyAtAdopted {}",
                    at()
                );
                assert!(
                    !before.is_snapshotting(),
                    "a task during a snapshot {}",
                    at()
                );
            }
            Effect::Send(connection, RunnerFrame::Output(output)) => {
                assert_eq!(
                    output.cmd_epoch,
                    after.adopted(),
                    "OutputOnlyAtAdopted {}",
                    at()
                );
                assert_eq!(
                    Some(*connection),
                    after.adopter(),
                    "output to another connection {}",
                    at()
                );
            }
            Effect::Sweep { uid } => {
                assert!(
                    !before.sweeping().contains(uid),
                    "SweepOnlyKillsTheGone (a second sweep of a uid) {}",
                    at()
                );
            }
            Effect::Send(connection, RunnerFrame::Adopted(adopted))
                if adopted.epoch == before.adopted() =>
            {
                for (run, epoch) in before.owed() {
                    if epoch != adopted.epoch {
                        continue;
                    }
                    assert!(
                        effects.iter().any(|effect| matches!(
                            effect,
                            Effect::Send(to, frame) if to == connection && ends(frame, run)
                        )),
                        "ResultsSurviveReconnect: {run} not replayed {}",
                        at()
                    );
                }
            }
            Effect::TakeSnapshot { .. } => {
                assert!(
                    after.runs().is_empty() && after.quarantined().is_empty(),
                    "SnapshotQuiet {}",
                    at()
                );
            }
            Effect::Exit(_) => {
                assert!(after.runs().is_empty(), "exit with runs left {}", at());
                walk.exited = true;
            }
            _ => {}
        }
    }
}

fn fresh() -> Walk {
    let runner = Runner::new(
        boot(),
        UidPool::Isolated {
            first: 20000,
            last: 20001,
        },
    );
    Walk {
        runner,
        now: 0,
        exited: false,
        seen_adopts: BTreeSet::new(),
    }
}

fn exhaust(walk: &Walk, alphabet: &[Event], depth: usize, trace: &mut Vec<Event>, steps: &mut u64) {
    if depth == 0 {
        return;
    }
    for event in alphabet {
        let mut next = walk.clone();
        check(&mut next, event, trace);
        *steps += 1;
        trace.push(event.clone());
        exhaust(&next, alphabet, depth - 1, trace, steps);
        trace.pop();
    }
}

#[test]
fn every_event_sequence_to_depth_four_keeps_the_runner_rules() {
    let alphabet = alphabet();
    let mut steps = 0;
    exhaust(&fresh(), &alphabet, 4, &mut Vec::new(), &mut steps);
    assert!(steps > 100_000);
}

#[test]
fn long_random_walks_keep_the_runner_rules_and_reach_the_hard_states() {
    let alphabet = alphabet();
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut reached = BTreeSet::new();
    for _ in 0..4000 {
        let mut walk = fresh();
        let mut trace = Vec::new();
        for _ in 0..40 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let event = &alphabet[(state % alphabet.len() as u64) as usize];
            check(&mut walk, event, &trace);
            trace.push(event.clone());
            if walk.seen_adopts.contains(&2) {
                reached.insert("second adoption");
            }
            if walk.exited {
                reached.insert("exit");
            }
            if walk
                .runner
                .runs()
                .values()
                .any(|run| run.unacked_bytes > MAX_UNACKED_BYTES)
            {
                reached.insert("unacked past the bound");
            }
            if walk.runner.is_snapshotting() {
                reached.insert("snapshot");
            }
            if !walk.runner.quarantined().is_empty() {
                reached.insert("quarantine");
            }
        }
    }
    assert_eq!(
        reached,
        BTreeSet::from([
            "exit",
            "quarantine",
            "second adoption",
            "snapshot",
            "unacked past the bound"
        ])
    );
}

fn frames(effects: &[Effect]) -> Vec<&RunnerFrame> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Send(_, frame) => Some(frame),
            _ => None,
        })
        .collect()
}

#[test]
fn every_hello_says_where_the_runners_time_went() {
    let timings = |effects: &[Effect]| match &frames(effects)[..] {
        [RunnerFrame::Hello(hello)] => hello.timings,
        other => panic!("expected a hello, got {other:?}"),
    };
    let mut walk = fresh();
    let first = timings(&walk.runner.handle(120, Event::Connected(A)));
    assert_eq!(
        (first.setup_ms, first.restore_ms, first.dial_ms),
        (40, 30, 120)
    );
    walk.runner.handle(130, Event::Frame(A, adopt(1, BOOT)));
    walk.runner.handle(500, Event::Disconnected(A));
    let again = timings(&walk.runner.handle(560, Event::Connected(B)));
    assert_eq!(again.dial_ms, 60);
}

#[test]
fn a_launch_below_the_adopted_epoch_is_refused_stale() {
    let mut walk = fresh();
    walk.runner.handle(1, Event::Connected(A));
    walk.runner.handle(2, Event::Frame(A, adopt(2, BOOT)));
    let effects = walk.runner.handle(3, Event::Frame(A, launch("r1", 1)));
    assert!(matches!(
        frames(&effects)[..],
        [RunnerFrame::LaunchRefused(refused)] if refused.reason == LaunchRefusal::StaleEpoch
    ));
}

#[test]
fn a_foreign_incarnation_kills_every_run_and_exits_zero() {
    let mut walk = fresh();
    walk.runner.handle(1, Event::Connected(A));
    walk.runner.handle(2, Event::Frame(A, adopt(1, BOOT)));
    walk.runner.handle(3, Event::Frame(A, launch("r1", 1)));
    walk.runner.handle(
        4,
        Event::RunStarted {
            run: "r1".to_owned(),
        },
    );
    walk.runner.handle(5, Event::Disconnected(A));
    walk.runner.handle(6, Event::Connected(B));
    let effects = walk.runner.handle(7, Event::Frame(B, adopt(5, FOREIGN)));
    assert!(effects.contains(&Effect::Kill {
        run: "r1".to_owned()
    }));
    assert!(!effects
        .iter()
        .any(|effect| matches!(effect, Effect::Exit(_))));
    let effects = walk.runner.handle(
        8,
        Event::RunGone {
            run: "r1".to_owned(),
            cleanup: cleanup(),
            workspace_changed: false,
        },
    );
    assert_eq!(effects, vec![Effect::Exit(0)]);
}

#[test]
fn a_run_past_the_unacked_bound_is_killed_and_sends_no_more() {
    let mut walk = fresh();
    walk.runner.handle(1, Event::Connected(A));
    walk.runner.handle(2, Event::Frame(A, adopt(1, BOOT)));
    walk.runner.handle(3, Event::Frame(A, launch("r1", 1)));
    walk.runner.handle(
        4,
        Event::RunStarted {
            run: "r1".to_owned(),
        },
    );
    let output = |at| {
        Event::ProcessOutput {
            run: "r1".to_owned(),
            channel: "acp".to_owned(),
            data: vec![7; BIG],
        }
        .clone()
        .with_time(at)
    };
    let first = walk.runner.handle(5, output(5).1);
    assert_eq!(frames(&first).len(), BIG.div_ceil(65536));
    let second = walk.runner.handle(6, output(6).1);
    assert_eq!(
        second,
        vec![Effect::Kill {
            run: "r1".to_owned()
        }]
    );
    let third = walk.runner.handle(7, output(7).1);
    assert!(third.is_empty());
}

#[test]
fn an_input_resent_after_a_reconnect_is_acked_but_written_once() {
    let mut walk = fresh();
    walk.runner.handle(1, Event::Connected(A));
    walk.runner.handle(2, Event::Frame(A, adopt(1, BOOT)));
    walk.runner.handle(3, Event::Frame(A, launch("r1", 1)));
    walk.runner.handle(
        4,
        Event::RunStarted {
            run: "r1".to_owned(),
        },
    );
    let input = |seq| {
        LeaderFrame::Input(Input {
            run: "r1".to_owned(),
            cmd_epoch: 1,
            channel: "acp".to_owned(),
            seq,
            data: Data(b"hi".to_vec()),
        })
    };
    let first = walk.runner.handle(5, Event::Frame(A, input(0)));
    assert_eq!(
        first
            .iter()
            .filter(|e| matches!(e, Effect::WriteInput { .. }))
            .count(),
        1
    );
    let again = walk.runner.handle(6, Event::Frame(A, input(0)));
    assert!(again
        .iter()
        .all(|e| !matches!(e, Effect::WriteInput { .. })));
    assert!(matches!(frames(&again)[..], [RunnerFrame::Ack(_)]));
    let gap = walk.runner.handle(7, Event::Frame(A, input(5)));
    assert!(gap.is_empty());
}

#[test]
fn a_snapshot_with_a_task_running_is_refused_busy_and_launches_wait_for_one() {
    let mut walk = fresh();
    walk.runner.handle(1, Event::Connected(A));
    walk.runner.handle(2, Event::Frame(A, adopt(1, BOOT)));
    walk.runner.handle(3, Event::Frame(A, task("t1", 1)));
    let snapshot = LeaderFrame::Snapshot(Snapshot {
        request: "s".to_owned(),
        cmd_epoch: 1,
        upload: None,
    });
    let busy = walk.runner.handle(4, Event::Frame(A, snapshot.clone()));
    assert!(matches!(
        frames(&busy)[..],
        [RunnerFrame::SnapshotFailed(failed)] if failed.reason == SnapshotFailure::Busy
    ));
    walk.runner.handle(
        5,
        Event::TaskGone {
            run: "t1".to_owned(),
            end: nessa_protocol::lease::CommandEnd::Exited { code: 0 },
            stdout: Vec::new(),
            stderr: Vec::new(),
            cleanup: cleanup(),
        },
    );
    let taken = walk.runner.handle(6, Event::Frame(A, snapshot));
    assert!(matches!(taken[..], [Effect::TakeSnapshot { .. }]));
    let refused = walk.runner.handle(7, Event::Frame(A, launch("r1", 1)));
    assert!(matches!(
        frames(&refused)[..],
        [RunnerFrame::LaunchRefused(refused)] if refused.reason == LaunchRefusal::Busy
    ));
}

#[test]
fn commands_on_a_connection_that_did_not_adopt_are_dropped() {
    let mut walk = fresh();
    walk.runner.handle(1, Event::Connected(A));
    walk.runner.handle(2, Event::Frame(A, adopt(1, BOOT)));
    walk.runner.handle(3, Event::Connected(B));
    let dropped = walk.runner.handle(4, Event::Frame(A, launch("r1", 1)));
    assert!(dropped.is_empty());
    let unadopted = walk.runner.handle(5, Event::Frame(B, launch("r1", 1)));
    assert!(unadopted.is_empty());
}

#[test]
fn silence_past_the_grace_kills_every_run() {
    let mut walk = fresh();
    walk.runner.handle(1, Event::Connected(A));
    walk.runner.handle(2, Event::Frame(A, adopt(1, BOOT)));
    walk.runner.handle(3, Event::Frame(A, launch("r1", 1)));
    walk.runner.handle(
        4,
        Event::RunStarted {
            run: "r1".to_owned(),
        },
    );
    let closed = walk.runner.handle(45_004, Event::Tick { disk_bytes: 0 });
    assert!(closed.contains(&Effect::Close(A)) && closed.contains(&Effect::Dial));
    let kept = walk.runner.handle(100_000, Event::Tick { disk_bytes: 0 });
    assert!(!kept.contains(&Effect::Kill {
        run: "r1".to_owned()
    }));
    let killed = walk.runner.handle(135_004, Event::Tick { disk_bytes: 0 });
    assert!(killed.contains(&Effect::Kill {
        run: "r1".to_owned()
    }));
}

fn live_turn(walk: &mut Walk) {
    walk.runner.handle(1, Event::Connected(A));
    walk.runner.handle(2, Event::Frame(A, adopt(1, BOOT)));
    walk.runner.handle(3, Event::Frame(A, launch("r1", 1)));
    walk.runner.handle(
        4,
        Event::RunStarted {
            run: "r1".to_owned(),
        },
    );
}

fn refused_busy(effects: &[Effect]) -> bool {
    matches!(
        frames(effects)[..],
        [RunnerFrame::LaunchRefused(refused)] if refused.reason == LaunchRefusal::Busy
    )
}

#[test]
fn a_turn_waits_until_the_last_turn_is_gone_not_only_killed() {
    let mut walk = fresh();
    live_turn(&mut walk);
    for at in [5, 6] {
        walk.runner.handle(
            at,
            Event::ProcessOutput {
                run: "r1".to_owned(),
                channel: "acp".to_owned(),
                data: vec![0; BIG],
            },
        );
    }
    assert_eq!(walk.runner.runs()["r1"].phase, Phase::Killing);
    assert!(refused_busy(
        &walk.runner.handle(7, Event::Frame(A, launch("r2", 1)))
    ));
    walk.runner.handle(
        8,
        Event::RunGone {
            run: "r1".to_owned(),
            cleanup: cleanup(),
            workspace_changed: false,
        },
    );
    let effects = walk.runner.handle(9, Event::Frame(A, launch("r2", 1)));
    assert!(effects
        .iter()
        .any(|effect| matches!(effect, Effect::Launch { run, .. } if run == "r2")));
}

#[test]
fn a_survivor_keeps_its_uid_out_of_the_pool_and_blocks_snapshots_until_swept() {
    let mut walk = fresh();
    live_turn(&mut walk);
    let uid = walk.runner.runs()["r1"].uid;
    walk.runner.handle(
        5,
        Event::RunGone {
            run: "r1".to_owned(),
            cleanup: Cleanup {
                confirmed: false,
                forced: true,
            },
            workspace_changed: false,
        },
    );
    assert!(walk.runner.quarantined().contains(&uid));
    let ticked = walk.runner.handle(6, Event::Tick { disk_bytes: 0 });
    assert!(ticked.contains(&Effect::Sweep { uid }));
    let snapshot = walk.runner.handle(
        7,
        Event::Frame(
            A,
            LeaderFrame::Snapshot(Snapshot {
                request: "s".to_owned(),
                cmd_epoch: 1,
                upload: None,
            }),
        ),
    );
    assert!(matches!(
        frames(&snapshot)[..],
        [RunnerFrame::SnapshotFailed(failed)] if failed.reason == SnapshotFailure::Busy
    ));
    let effects = walk.runner.handle(8, Event::Frame(A, launch("r2", 1)));
    assert!(effects
        .iter()
        .any(|effect| matches!(effect, Effect::Launch { uid: given, .. } if *given != uid)));
    walk.runner.handle(
        9,
        Event::Swept {
            uid,
            confirmed: false,
        },
    );
    assert!(walk.runner.quarantined().contains(&uid));
    let again = walk.runner.handle(10, Event::Tick { disk_bytes: 0 });
    assert!(again.contains(&Effect::Sweep { uid }));
    let busy = walk.runner.handle(11, Event::Tick { disk_bytes: 0 });
    assert!(!busy.contains(&Effect::Sweep { uid }));
    walk.runner.handle(
        12,
        Event::Swept {
            uid,
            confirmed: true,
        },
    );
    assert!(walk.runner.quarantined().is_empty());
    assert!(walk.runner.sweeping().is_empty());
}

trait WithTime {
    fn with_time(self, at: u64) -> (u64, Event);
}

impl WithTime for Event {
    fn with_time(self, at: u64) -> (u64, Event) {
        (at, self)
    }
}

#[test]
fn a_run_that_ends_while_the_leader_is_away_is_replayed_on_the_same_epoch() {
    let mut walk = fresh();
    live_turn(&mut walk);
    walk.runner.handle(
        5,
        Event::ProcessOutput {
            run: "r1".to_owned(),
            channel: "acp".to_owned(),
            data: b"last words".to_vec(),
        },
    );
    walk.runner.handle(6, Event::Disconnected(A));
    walk.runner.handle(
        7,
        Event::RunGone {
            run: "r1".to_owned(),
            cleanup: cleanup(),
            workspace_changed: true,
        },
    );
    walk.runner.handle(8, Event::Connected(B));
    let replayed = walk.runner.handle(9, Event::Frame(B, adopt(1, BOOT)));
    let sent = frames(&replayed);
    let output = sent
        .iter()
        .position(
            |frame| matches!(frame, RunnerFrame::Output(output) if output.data.0 == b"last words"),
        )
        .expect("the unacked output is replayed");
    let exited = sent
        .iter()
        .position(|frame| matches!(frame, RunnerFrame::Exited(exited) if exited.workspace_changed))
        .expect("the run's end is replayed");
    let adopted = sent
        .iter()
        .position(|frame| matches!(frame, RunnerFrame::Adopted(_)))
        .expect("adopted");
    assert!(output < exited && exited < adopted);

    walk.runner.handle(
        10,
        Event::Frame(
            B,
            LeaderFrame::Ack(Ack {
                run: "r1".to_owned(),
                cmd_epoch: 1,
                channel: "acp".to_owned(),
                seq: 0,
            }),
        ),
    );
    walk.runner.handle(11, Event::Connected(A));
    let again = walk.runner.handle(12, Event::Frame(A, adopt(1, BOOT)));
    assert!(!frames(&again)
        .iter()
        .any(|frame| matches!(frame, RunnerFrame::Output(_))));
    assert!(frames(&again)
        .iter()
        .any(|frame| matches!(frame, RunnerFrame::Exited(_))));

    walk.runner.handle(13, Event::Connected(B));
    let risen = walk.runner.handle(14, Event::Frame(B, adopt(2, BOOT)));
    assert!(!frames(&risen)
        .iter()
        .any(|frame| matches!(frame, RunnerFrame::Exited(_))));
    assert_eq!(walk.runner.owed().count(), 0);
}

#[test]
fn reconnects_that_never_adopt_do_not_restart_the_grace() {
    let mut walk = fresh();
    live_turn(&mut walk);
    walk.runner.handle(10, Event::Disconnected(A));
    let mut now = 10;
    let mut killed = false;
    while now < 10 + 2 * nessa_sandbox_runner::domain::runner::GRACE_MS {
        now += 20_000;
        walk.runner.handle(now, Event::Connected(B));
        walk.runner.handle(
            now + 1,
            Event::Frame(
                B,
                LeaderFrame::Refused(Refused {
                    reason: RefusedReason::NotLeading,
                }),
            ),
        );
        let ticked = walk.runner.handle(now + 2, Event::Tick { disk_bytes: 0 });
        if ticked.contains(&Effect::Kill {
            run: "r1".to_owned(),
        }) {
            killed = true;
            assert!(now + 2 - 10 >= nessa_sandbox_runner::domain::runner::GRACE_MS);
            break;
        }
    }
    assert!(killed, "the grace restarted on every refused reconnect");
}

#[test]
fn reports_while_the_leader_is_away_wait_for_it_and_mcp_waits_for_a_leader() {
    use nessa_sandbox_runner::domain::runner::Ticket;
    let mut walk = fresh();
    live_turn(&mut walk);
    let uid = walk.runner.runs()["r1"].uid;
    walk.runner.handle(5, Event::Disconnected(A));
    let mcp = walk.runner.handle(
        6,
        Event::McpConnected {
            ticket: Ticket(1),
            uid,
            server: "s".to_owned(),
        },
    );
    assert!(mcp.contains(&Effect::AnswerMcp {
        ticket: Ticket(1),
        bound: None
    }));
    walk.runner.handle(
        7,
        Event::EgressAsked {
            ticket: Ticket(2),
            uid,
            host: "blocked.example".to_owned(),
            port: 443,
        },
    );
    assert_eq!(walk.runner.kept(), 1);
    walk.runner.handle(8, Event::Connected(B));
    let adopted = walk.runner.handle(9, Event::Frame(B, adopt(1, BOOT)));
    let sent = frames(&adopted);
    let report = sent
        .iter()
        .position(|frame| matches!(frame, RunnerFrame::EgressConnection(report) if !report.allowed))
        .expect("the refusal kept while away is sent");
    let done = sent
        .iter()
        .position(|frame| matches!(frame, RunnerFrame::Adopted(_)))
        .expect("adopted");
    assert!(report < done);
    assert_eq!(walk.runner.kept(), 0);
}

#[test]
fn a_stand_in_channel_the_leader_closed_no_longer_counts_against_the_run() {
    use nessa_protocol::sandbox_runner::InputClosed;
    use nessa_sandbox_runner::domain::runner::Ticket;
    let mut walk = fresh();
    live_turn(&mut walk);
    let uid = walk.runner.runs()["r1"].uid;
    let said = |channel: &str| Event::ProcessOutput {
        run: "r1".to_owned(),
        channel: channel.to_owned(),
        data: vec![7; BIG],
    };
    for (index, at) in [(0u64, 10u64), (1, 20), (2, 30)] {
        let channel = format!("mcp:{index}");
        walk.runner.handle(
            at,
            Event::McpConnected {
                ticket: Ticket(index + 1),
                uid,
                server: "s".to_owned(),
            },
        );
        let sent = walk.runner.handle(at + 1, said(&channel));
        assert_eq!(frames(&sent).len(), BIG.div_ceil(65536));
        let closed = walk.runner.handle(
            at + 2,
            Event::Frame(
                A,
                LeaderFrame::InputClosed(InputClosed {
                    run: "r1".to_owned(),
                    cmd_epoch: 1,
                    channel: channel.clone(),
                }),
            ),
        );
        assert!(closed.contains(&Effect::CloseInput {
            run: "r1".to_owned(),
            channel: channel.clone(),
        }));
        assert_eq!(walk.runner.runs()["r1"].unacked_bytes, 0);
        assert!(walk.runner.handle(at + 3, said(&channel)).is_empty());
        let left = walk.runner.handle(
            at + 4,
            Event::ChannelClosed {
                run: "r1".to_owned(),
                channel: channel.clone(),
            },
        );
        assert!(frames(&left).iter().any(
            |frame| matches!(frame, RunnerFrame::OutputClosed(closed) if closed.channel == channel)
        ));
    }
    assert_eq!(walk.runner.runs()["r1"].phase, Phase::Live);
}

#[test]
fn a_stand_in_the_leader_never_answered_is_closed_when_the_runner_is_adopted_again() {
    use nessa_sandbox_runner::domain::runner::Ticket;
    let mut walk = fresh();
    live_turn(&mut walk);
    let uid = walk.runner.runs()["r1"].uid;
    for ticket in 1..=2 {
        walk.runner.handle(
            10,
            Event::McpConnected {
                ticket: Ticket(ticket),
                uid,
                server: "s".to_owned(),
            },
        );
    }
    for channel in ["mcp:0", "mcp:1"] {
        walk.runner.handle(
            11,
            Event::ProcessOutput {
                run: "r1".to_owned(),
                channel: channel.to_owned(),
                data: b"hello".to_vec(),
            },
        );
    }
    walk.runner.handle(
        12,
        Event::Frame(
            A,
            LeaderFrame::Ack(Ack {
                run: "r1".to_owned(),
                cmd_epoch: 1,
                channel: "mcp:0".to_owned(),
                seq: 0,
            }),
        ),
    );
    walk.runner.handle(13, Event::Disconnected(A));
    walk.runner.handle(14, Event::Connected(B));
    let adopted = walk.runner.handle(15, Event::Frame(B, adopt(1, BOOT)));
    let closed: Vec<&str> = adopted
        .iter()
        .filter_map(|effect| match effect {
            Effect::CloseInput { channel, .. } => Some(channel.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(closed, ["mcp:1"]);
    assert!(!frames(&adopted)
        .iter()
        .any(|frame| matches!(frame, RunnerFrame::Output(output) if output.channel == "mcp:1")));
    assert_eq!(walk.runner.runs()["r1"].unacked_bytes, 0);
    let left = walk.runner.handle(
        16,
        Event::ChannelClosed {
            run: "r1".to_owned(),
            channel: "mcp:1".to_owned(),
        },
    );
    assert!(frames(&left).iter().any(
        |frame| matches!(frame, RunnerFrame::OutputClosed(closed) if closed.channel == "mcp:1")
    ));
    let again = walk.runner.handle(17, Event::Frame(B, adopt(1, BOOT)));
    assert!(!again
        .iter()
        .any(|effect| matches!(effect, Effect::CloseInput { .. })));
    assert_eq!(walk.runner.runs()["r1"].phase, Phase::Live);
}

#[test]
fn a_stand_in_that_left_no_longer_counts_against_the_run() {
    use nessa_sandbox_runner::domain::runner::Ticket;
    let mut walk = fresh();
    live_turn(&mut walk);
    let uid = walk.runner.runs()["r1"].uid;
    for index in 0..3u64 {
        let channel = format!("mcp:{index}");
        let at = 10 + index * 10;
        walk.runner.handle(
            at,
            Event::McpConnected {
                ticket: Ticket(index + 1),
                uid,
                server: "s".to_owned(),
            },
        );
        walk.runner.handle(
            at + 1,
            Event::ProcessOutput {
                run: "r1".to_owned(),
                channel: channel.clone(),
                data: vec![7; BIG],
            },
        );
        let left = walk.runner.handle(
            at + 2,
            Event::ChannelClosed {
                run: "r1".to_owned(),
                channel: channel.clone(),
            },
        );
        assert!(frames(&left).iter().any(
            |frame| matches!(frame, RunnerFrame::OutputClosed(closed) if closed.channel == channel)
        ));
        assert_eq!(walk.runner.runs()["r1"].unacked_bytes, 0);
    }
    assert_eq!(walk.runner.runs()["r1"].phase, Phase::Live);
    walk.runner.handle(50, Event::Disconnected(A));
    walk.runner.handle(51, Event::Connected(B));
    let adopted = walk.runner.handle(52, Event::Frame(B, adopt(1, BOOT)));
    let replayed = frames(&adopted);
    assert!(!replayed
        .iter()
        .any(|frame| matches!(frame, RunnerFrame::Output(_))));
    assert_eq!(
        replayed
            .iter()
            .filter(|frame| matches!(frame, RunnerFrame::OutputClosed(_)))
            .count(),
        3
    );
}
