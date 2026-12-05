use nessa_deployment::StoreIncarnation;
use nessa_protocol::sandbox_runner::{
    Ack, Cleanup, Data, Exited, HelloRun, Killed, Launch, LeaderFrame, Output, RunKind,
    RunnerFrame, Started, ACP_CHANNEL,
};
use nessa_sandbox::{
    domain::runs::{Effect, Ended, EntryKind, Lost, Phase, RunTable, StopAsk},
    Generation, InstanceKey, SandboxId,
};

const CHAT: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";
const RUN: &str = "lease-1";
const EPOCH: u64 = 7;
const LOST_AFTER: u64 = 100;
const OUTPUT: [&[u8]; 3] = [b"o0", b"o1", b"o2"];
const INPUT: [&[u8]; 2] = [b"i0", b"i1"];

fn key(generation: u64) -> InstanceKey {
    InstanceKey {
        sandbox: SandboxId::for_conversation(CHAT).unwrap(),
        store: StoreIncarnation::from_bytes([1; 16]),
        generation: Generation::new(generation).unwrap(),
    }
}

fn launch() -> LeaderFrame {
    LeaderFrame::Launch(Box::new(Launch {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        conversation: CHAT.to_owned(),
        agent: nessa_agent_launch::spec::launch_spec(nessa_agent_launch::spec::LaunchAgent::Claude),
        binding: Default::default(),
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Launch,
    Write,
    CloseInput,
    Stop,
    Reconnect,
    Restarted,
    OtherGeneration,
    Adopted,
    Close,
    Tick,
    Started,
    Out,
    Exit,
    Ack,
    Read,
    OldConnection,
    OtherEpoch,
    Gap,
}

const STEPS: [Step; 18] = [
    Step::Launch,
    Step::Write,
    Step::CloseInput,
    Step::Stop,
    Step::Reconnect,
    Step::Restarted,
    Step::OtherGeneration,
    Step::Adopted,
    Step::Close,
    Step::Tick,
    Step::Started,
    Step::Out,
    Step::Exit,
    Step::Ack,
    Step::Read,
    Step::OldConnection,
    Step::OtherEpoch,
    Step::Gap,
];

#[derive(Clone, Debug, Default)]
struct Runner {
    holds: bool,
    received_launch: bool,
    started: bool,
    exited: bool,
    out_next: u64,
    out_unacked_from: u64,
    in_next: u64,
    applied: Vec<u8>,
    acks_owed: Vec<u64>,
    stop_seen: bool,
}

#[derive(Clone, Debug)]
struct World {
    table: RunTable,
    runner: Runner,
    connection: u64,
    connected: Option<u64>,
    generation: u64,
    now: u64,
    written: Vec<u8>,
    writes: usize,
    delivered: Vec<u8>,
    delivered_seqs: Vec<u64>,
    read_through: usize,
    ended_effects: usize,
    eof: bool,
    trace: Vec<Step>,
}

impl World {
    fn new() -> Self {
        let mut table = RunTable::new(LOST_AFTER);
        table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
        let mut world = Self {
            table,
            runner: Runner::default(),
            connection: 0,
            connected: None,
            generation: 1,
            now: 0,
            written: Vec::new(),
            writes: 0,
            delivered: Vec::new(),
            delivered_seqs: Vec::new(),
            read_through: 0,
            ended_effects: 0,
            eof: false,
            trace: Vec::new(),
        };
        world.hello(1);
        world.adopt();
        world
    }

    fn hello(&mut self, generation: u64) {
        self.connection += 1;
        self.connected = Some(self.connection);
        self.generation = generation;
        let runs = if self.runner.holds && generation == 1 {
            vec![HelloRun {
                run: RUN.to_owned(),
                cmd_epoch: EPOCH,
                kind: RunKind::Turn,
            }]
        } else {
            Vec::new()
        };
        let mut effects = Vec::new();
        self.table.hello(
            self.connection,
            &key(generation),
            &runs,
            self.now,
            &mut effects,
        );
        self.apply(effects);
    }

    fn adopt(&mut self) {
        let Some(connection) = self.connected else {
            return;
        };
        let mut effects = Vec::new();
        if self.generation == 1 {
            if self.runner.exited {
                self.runner_frame(RunnerFrame::Exited(Exited {
                    run: RUN.to_owned(),
                    cmd_epoch: EPOCH,
                    cleanup: Cleanup {
                        confirmed: true,
                        forced: false,
                    },
                    workspace_changed: false,
                }));
            }
            for seq in self.runner.out_unacked_from..self.runner.out_next {
                self.output(seq);
            }
        }
        self.table
            .adopted(connection, &Vec::<Killed>::new(), &mut effects);
        self.apply(effects);
        if self.generation == 1
            && self.runner.holds
            && self.table.entry(RUN).unwrap().ended().is_some()
        {
            assert!(self.runner.stop_seen, "NoAbandonedRun: {:?}", self.trace);
        }
    }

    fn output(&mut self, seq: u64) {
        self.runner_frame(RunnerFrame::Output(Output {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
            channel: ACP_CHANNEL.to_owned(),
            seq,
            data: Data(OUTPUT[seq as usize].to_vec()),
        }));
    }

    fn runner_frame(&mut self, frame: RunnerFrame) {
        let Some(connection) = self.connected else {
            return;
        };
        let mut effects = Vec::new();
        self.table
            .frame(connection, &key(self.generation), &frame, &mut effects);
        self.apply(effects);
    }

    fn apply(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Send(to, frame) => {
                    assert_eq!(Some(to), self.connected, "SendsOnTheTablesConnection");
                    let entry = self.table.entry(RUN).unwrap();
                    assert_eq!(
                        self.table.adopted_key(),
                        Some(entry.key()),
                        "SendsOnlyOnAdoptedLink: {frame:?}"
                    );
                    assert!(self.connected.is_some());
                    self.send_to_runner(frame);
                }
                Effect::Deliver { seq, data, .. } => {
                    assert!(
                        self.table.entry(RUN).unwrap().ended().is_none(),
                        "EndAbsorbs: delivered after the end"
                    );
                    self.delivered.extend_from_slice(&data);
                    self.delivered_seqs.push(seq);
                }
                Effect::EndOfOutput { .. } => {
                    assert!(!self.eof, "one end of output");
                    self.eof = true;
                }
                Effect::Ended { .. } => {
                    self.ended_effects += 1;
                    self.check_end();
                }
                Effect::Report { .. } | Effect::Dropped(_) => {}
            }
        }
    }

    fn send_to_runner(&mut self, frame: LeaderFrame) {
        if self.generation != 1 {
            return;
        }
        match frame {
            LeaderFrame::Launch(_) => {
                self.runner.received_launch = true;
                self.runner.holds = true;
            }
            LeaderFrame::Input(input) => {
                assert!(
                    self.runner.started,
                    "input only after started: {:?}",
                    self.trace
                );
                if input.seq == self.runner.in_next && self.runner.holds {
                    self.runner.in_next += 1;
                    self.runner.applied.extend_from_slice(&input.data.0);
                }
                if input.seq <= self.runner.in_next {
                    self.runner.acks_owed.push(input.seq);
                }
            }
            LeaderFrame::Ack(ack) => {
                self.runner.out_unacked_from = self.runner.out_unacked_from.max(ack.seq + 1);
            }
            LeaderFrame::Stop(_) => self.runner.stop_seen = true,
            _ => {}
        }
    }

    fn step(&mut self, step: Step) {
        self.trace.push(step);
        let mut effects = Vec::new();
        match step {
            Step::Launch => {
                let _ = self.table.launch(RUN, launch(), &mut effects);
                self.apply(effects);
            }
            Step::Write => {
                if self.writes < INPUT.len() {
                    let data = INPUT[self.writes];
                    if self.table.write(RUN, data, &mut effects).is_ok() {
                        self.writes += 1;
                        self.written.extend_from_slice(data);
                    }
                    self.apply(effects);
                }
            }
            Step::CloseInput => {
                let _ = self.table.close_input(RUN, &mut effects);
                self.apply(effects);
            }
            Step::Stop => {
                self.table.stop(
                    RUN,
                    StopAsk {
                        grace_ms: 1,
                        kill_ms: 1,
                    },
                    self.now,
                    &mut effects,
                );
                self.apply(effects);
            }
            Step::Reconnect => {
                if let Some(connection) = self.connected {
                    self.table.closed(connection, self.now);
                }
                self.hello(1);
            }
            Step::Restarted => {
                if let Some(connection) = self.connected {
                    self.table.closed(connection, self.now);
                }
                self.runner = Runner::default();
                self.hello(1);
            }
            Step::OtherGeneration => {
                if let Some(connection) = self.connected {
                    self.table.closed(connection, self.now);
                }
                self.hello(2);
            }
            Step::Adopted => self.adopt(),
            Step::Close => {
                if let Some(connection) = self.connected.take() {
                    self.table.closed(connection, self.now);
                }
            }
            Step::Tick => {
                self.now += LOST_AFTER;
                self.table.tick(self.now, &mut effects);
                self.apply(effects);
            }
            Step::Started => {
                if self.runner.holds && !self.runner.started && self.generation == 1 {
                    self.runner.started = true;
                    self.runner_frame(RunnerFrame::Started(Started {
                        run: RUN.to_owned(),
                        cmd_epoch: EPOCH,
                        uid: 20_000,
                    }));
                }
            }
            Step::Out => {
                if self.runner.holds
                    && self.runner.started
                    && (self.runner.out_next as usize) < OUTPUT.len()
                    && self.generation == 1
                {
                    let seq = self.runner.out_next;
                    self.runner.out_next += 1;
                    self.output(seq);
                }
            }
            Step::Exit => {
                if self.runner.holds && self.generation == 1 {
                    self.runner.holds = false;
                    self.runner.exited = true;
                    self.runner_frame(RunnerFrame::Exited(Exited {
                        run: RUN.to_owned(),
                        cmd_epoch: EPOCH,
                        cleanup: Cleanup {
                            confirmed: true,
                            forced: false,
                        },
                        workspace_changed: false,
                    }));
                }
            }
            Step::Ack => {
                if let Some(seq) = self.runner.acks_owed.pop() {
                    self.runner_frame(RunnerFrame::Ack(Ack {
                        run: RUN.to_owned(),
                        cmd_epoch: EPOCH,
                        channel: ACP_CHANNEL.to_owned(),
                        seq,
                    }));
                }
            }
            Step::Read => {
                if let Some(seq) = self.delivered_seqs.get(self.read_through).copied() {
                    self.read_through += 1;
                    self.table.read(RUN, seq, &mut effects);
                    self.apply(effects);
                }
            }
            Step::OldConnection => {
                let before = self.table.clone();
                self.table.frame(
                    self.connection.saturating_sub(1),
                    &key(1),
                    &RunnerFrame::Output(Output {
                        run: RUN.to_owned(),
                        cmd_epoch: EPOCH,
                        channel: ACP_CHANNEL.to_owned(),
                        seq: 0,
                        data: Data(b"zz".to_vec()),
                    }),
                    &mut effects,
                );
                assert!(effects
                    .iter()
                    .all(|effect| matches!(effect, Effect::Dropped(_))));
                assert_eq!(
                    before, self.table,
                    "a frame of an old connection changes nothing"
                );
            }
            Step::OtherEpoch => {
                if let Some(connection) = self.connected {
                    let before = self.table.clone();
                    self.table.frame(
                        connection,
                        &key(self.generation),
                        &RunnerFrame::Exited(Exited {
                            run: RUN.to_owned(),
                            cmd_epoch: EPOCH - 1,
                            cleanup: Cleanup {
                                confirmed: true,
                                forced: false,
                            },
                            workspace_changed: false,
                        }),
                        &mut effects,
                    );
                    assert!(effects
                        .iter()
                        .all(|effect| matches!(effect, Effect::Dropped(_))));
                    assert_eq!(before, self.table, "OutputEpochChecked");
                }
            }
            Step::Gap => {
                if self.runner.holds && self.runner.started && self.generation == 1 {
                    let seq = self.runner.out_next + 1;
                    self.runner_frame(RunnerFrame::Output(Output {
                        run: RUN.to_owned(),
                        cmd_epoch: EPOCH,
                        channel: ACP_CHANNEL.to_owned(),
                        seq,
                        data: Data(b"gap".to_vec()),
                    }));
                }
            }
        }
        self.check(step);
    }

    fn check_end(&self) {
        let entry = self.table.entry(RUN).unwrap();
        if let Phase::Ended(Ended::Lost(lost)) = entry.phase() {
            match lost {
                Lost::NotHeld => assert!(
                    !(self.runner.holds && self.generation == 1),
                    "LostOnlyWhenUnheld: {:?}",
                    self.trace
                ),
                Lost::Unreachable => assert!(
                    self.table.unlinked_since().is_some()
                        || self.table.adopted_key() != Some(entry.key()),
                    "Unreachable only without the run's link: {:?}",
                    self.trace
                ),
                Lost::Superseded => assert_eq!(self.generation, 2),
                Lost::Unanswered => assert!(
                    self.trace.contains(&Step::Stop),
                    "Unanswered only after a stop: {:?}",
                    self.trace
                ),
                Lost::OutputGap | Lost::Killed(_) | Lost::NotSent => {}
            }
        }
    }

    fn check(&self, step: Step) {
        let output: Vec<u8> = OUTPUT.concat();
        assert!(
            output.starts_with(&self.delivered),
            "DeliveredIsPrefix after {step:?}: {:?}",
            String::from_utf8_lossy(&self.delivered)
        );
        assert!(
            self.written.starts_with(&self.runner.applied) || self.runner.applied.is_empty(),
            "InputAppliedOnce after {step:?}"
        );
        let entry = self.table.entry(RUN).unwrap();
        assert!(
            entry.unacked_input_bytes() <= nessa_sandbox::domain::runs::MAX_UNACKED_INPUT_BYTES
        );
        assert!(self.ended_effects <= 1, "EndAbsorbs: one end");
        assert_eq!(self.ended_effects == 1, entry.ended().is_some());
    }
}

fn walk(world: &World, depth: usize, visited: &mut u64) {
    *visited += 1;
    if depth == 0 {
        return;
    }
    for step in STEPS {
        let mut next = world.clone();
        next.step(step);
        walk(&next, depth - 1, visited);
    }
}

#[test]
fn every_sequence_of_runner_and_leader_events_keeps_the_run_rules() {
    let mut visited = 0;
    walk(&World::new(), 5, &mut visited);
    assert!(visited > 1_000_000);
}

#[test]
fn an_honest_turn_delivers_every_byte_once_and_applies_every_input_once() {
    let mut world = World::new();
    for step in [
        Step::Launch,
        Step::Write,
        Step::Started,
        Step::Write,
        Step::Out,
        Step::Reconnect,
        Step::Adopted,
        Step::Out,
        Step::Read,
        Step::Read,
        Step::Out,
        Step::Exit,
    ] {
        world.step(step);
    }
    assert_eq!(world.delivered, OUTPUT.concat());
    assert_eq!(world.runner.applied, INPUT.concat());
    assert!(matches!(
        world.table.entry(RUN).unwrap().ended(),
        Some(Ended::Exited { .. })
    ));
}

#[test]
fn a_restarted_runner_ends_the_run_lost_at_adoption() {
    let mut world = World::new();
    for step in [Step::Launch, Step::Started, Step::Restarted, Step::Adopted] {
        world.step(step);
    }
    assert_eq!(
        world.table.entry(RUN).unwrap().ended(),
        Some(&Ended::Lost(Lost::NotHeld))
    );
}

#[test]
fn an_end_replayed_before_adoption_is_taken_as_the_result() {
    let mut world = World::new();
    for step in [Step::Launch, Step::Started, Step::Close] {
        world.step(step);
    }
    world.runner.holds = false;
    world.runner.exited = true;
    world.step(Step::Reconnect);
    world.step(Step::Adopted);
    assert!(matches!(
        world.table.entry(RUN).unwrap().ended(),
        Some(Ended::Exited { .. })
    ));
}

#[test]
fn a_link_gone_past_the_budget_loses_the_run_and_not_before() {
    let mut world = World::new();
    for step in [Step::Launch, Step::Started, Step::Close] {
        world.step(step);
    }
    let mut effects = Vec::new();
    world.table.tick(LOST_AFTER - 1, &mut effects);
    assert!(world.table.entry(RUN).unwrap().ended().is_none());
    world.step(Step::Tick);
    assert_eq!(
        world.table.entry(RUN).unwrap().ended(),
        Some(&Ended::Lost(Lost::Unreachable))
    );
}

fn adopted_table(connection: u64, runs: &[HelloRun]) -> RunTable {
    let mut table = RunTable::new(LOST_AFTER);
    let mut effects = Vec::new();
    table.hello(connection, &key(1), runs, 0, &mut effects);
    table.adopted(connection, &[], &mut effects);
    table
}

fn listed() -> Vec<HelloRun> {
    vec![HelloRun {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        kind: RunKind::Turn,
    }]
}

fn sends(effects: &[Effect]) -> Vec<(u64, &LeaderFrame)> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Send(to, frame) => Some((*to, frame)),
            _ => None,
        })
        .collect()
}

#[test]
fn every_send_names_the_connection_the_table_adopted() {
    let mut table = adopted_table(3, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), &mut effects).unwrap();
    assert!(matches!(sends(&effects)[..], [(3, LeaderFrame::Launch(_))]));
}

#[test]
fn a_stop_left_unanswered_ends_the_run_past_its_deadline_and_is_owed_on_the_next_adopt() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), &mut effects).unwrap();
    let ask = StopAsk {
        grace_ms: 10,
        kill_ms: 20,
    };
    table.stop(RUN, ask, 1_000, &mut effects);
    effects.clear();
    table.tick(1_000 + 30 + LOST_AFTER - 1, &mut effects);
    assert!(table.entry(RUN).unwrap().ended().is_none());
    table.tick(1_000 + 30 + LOST_AFTER, &mut effects);
    assert_eq!(
        table.entry(RUN).unwrap().ended(),
        Some(&Ended::Lost(Lost::Unanswered))
    );
    assert!(!table.busy());
    table.closed(1, 2_000);
    effects.clear();
    table.hello(2, &key(1), &listed(), 2_000, &mut effects);
    table.adopted(2, &[], &mut effects);
    assert!(matches!(
        sends(&effects)[..],
        [(2, LeaderFrame::Stop(stop))] if stop.grace_ms == 0 && stop.kill_ms == 0
    ));
}

#[test]
fn a_stricter_stop_on_a_stopping_run_is_sent_and_a_milder_one_is_not() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), &mut effects).unwrap();
    let gentle = StopAsk {
        grace_ms: 2_000,
        kill_ms: 5_000,
    };
    table.stop(RUN, gentle, 0, &mut effects);
    effects.clear();
    table.stop(RUN, gentle, 0, &mut effects);
    assert!(sends(&effects).is_empty());
    table.stop(
        RUN,
        StopAsk {
            grace_ms: 0,
            kill_ms: 0,
        },
        0,
        &mut effects,
    );
    assert!(matches!(
        sends(&effects)[..],
        [(1, LeaderFrame::Stop(stop))] if stop.grace_ms == 0 && stop.kill_ms == 0
    ));
    effects.clear();
    table.tick(LOST_AFTER, &mut effects);
    assert_eq!(
        table.entry(RUN).unwrap().ended(),
        Some(&Ended::Lost(Lost::Unanswered))
    );
}

#[test]
fn a_hello_never_adopted_loses_the_runs_past_the_budget() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), &mut effects).unwrap();
    table.hello(2, &key(1), &listed(), 500, &mut effects);
    table.tick(500 + LOST_AFTER - 1, &mut effects);
    assert!(table.entry(RUN).unwrap().ended().is_none());
    table.tick(500 + LOST_AFTER, &mut effects);
    assert_eq!(
        table.entry(RUN).unwrap().ended(),
        Some(&Ended::Lost(Lost::Unreachable))
    );
}

#[test]
fn a_run_the_table_knows_is_not_judged_by_the_hello_listing() {
    let mut table = adopted_table(1, &[]);
    assert_eq!(table.holds(&key(1), RUN), Some(false));
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), &mut effects).unwrap();
    assert_eq!(table.holds(&key(1), RUN), None);
}
