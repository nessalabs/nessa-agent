use nessa_deployment_core::StoreIncarnation;
use nessa_protocol::sandbox_runner::{
    Ack, Cleanup, Data, Exited, HelloRun, Killed, Launch, LeaderFrame, Output, RunKind,
    RunnerFrame, Started, ACP_CHANNEL,
};
use nessa_sandbox::{
    domain::runs::{Effect, Ended, EntryKind, Lost, Phase, Refused, RunTable, StopAsk},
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
        agent: nessa_agent_launch::spec::launch_spec(
            nessa_agent_launch::spec::LaunchAgent::named("claude").unwrap(),
        ),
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
    LetGo,
    Gate,
    LaunchRefused,
    Bind,
    BindRefused,
    Rebind,
    Revoked,
    RevokeFailed,
}

const STEPS: [Step; 26] = [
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
    Step::LetGo,
    Step::Gate,
    Step::LaunchRefused,
    Step::Bind,
    Step::BindRefused,
    Step::Rebind,
    Step::Revoked,
    Step::RevokeFailed,
];

const EXECUTION: &str = "turn-1";
const NEXT_EXECUTION: &str = "turn-2";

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
    bound: Option<String>,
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
    ended: Option<Ended>,
    forgot: bool,
    eof: bool,
    trace: Vec<Step>,
    revokes_asked: Vec<String>,
    revoked: Vec<String>,
    refreshes_held: bool,
    refreshes_asked: Vec<String>,
    written_before_rebind: Option<usize>,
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
            ended: None,
            forgot: false,
            eof: false,
            trace: Vec::new(),
            revokes_asked: Vec::new(),
            refreshes_held: false,
            refreshes_asked: Vec::new(),
            revoked: Vec::new(),
            written_before_rebind: None,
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
        if self.generation == 1 && self.runner.holds && self.ended.is_some() {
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
                    assert_eq!(
                        self.table.adopted_key(),
                        Some(&key(1)),
                        "SendsOnlyOnAdoptedLink: {frame:?}"
                    );
                    assert!(self.connected.is_some());
                    self.send_to_runner(frame);
                }
                Effect::Opened { .. } => unreachable!("this runner opens no channel"),
                Effect::Deliver {
                    channel, seq, data, ..
                } => {
                    assert_eq!(channel, ACP_CHANNEL);
                    assert!(self.ended.is_none(), "EndAbsorbs: delivered after the end");
                    self.delivered.extend_from_slice(&data);
                    self.delivered_seqs.push(seq);
                }
                Effect::EndOfOutput { .. } => {
                    assert!(!self.eof, "one end of output");
                    self.eof = true;
                }
                Effect::Ended { ended, .. } => {
                    self.ended_effects += 1;
                    self.ended = Some(ended);
                    self.check_end();
                }
                Effect::Forgot { .. } => {
                    assert!(self.ended.is_some(), "only an ended run is forgotten");
                    assert!(self.table.entry(RUN).is_none());
                    self.forgot = true;
                }
                Effect::Revoke {
                    execution,
                    cmd_epoch,
                    ..
                } => {
                    assert_eq!(cmd_epoch, EPOCH);
                    self.revokes_asked.push(execution);
                }
                Effect::Refresh {
                    execution,
                    key,
                    connection,
                    ..
                } => {
                    assert_eq!(key, self::key(1));
                    assert_eq!(Some(connection), self.connected);
                    if self.refreshes_held {
                        self.refreshes_asked.push(execution);
                    } else {
                        let mut released = Vec::new();
                        self.table
                            .refreshed(RUN, &execution, connection, &mut released);
                        self.apply(released);
                    }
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
                    if let Some(before) = self.written_before_rebind {
                        assert!(
                            self.runner.applied.len() <= before
                                || self.revoked.iter().any(|done| done == EXECUTION),
                            "NoInputPastAnUnrevokedTurn: {:?}",
                            self.trace
                        );
                    }
                }
                if input.seq <= self.runner.in_next {
                    self.runner.acks_owed.push(input.seq);
                }
            }
            LeaderFrame::Ack(ack) => {
                self.runner.out_unacked_from = self.runner.out_unacked_from.max(ack.seq + 1);
            }
            LeaderFrame::Stop(_) => self.runner.stop_seen = true,
            LeaderFrame::RunBound(bound) => {
                assert_eq!(bound.cmd_epoch, EPOCH);
                if self.runner.holds && self.runner.received_launch {
                    self.runner.bound = Some(bound.execution_id);
                }
            }
            _ => {}
        }
    }

    fn step(&mut self, step: Step) {
        self.trace.push(step);
        let adopted_before = self.table.adopted_key().is_some();
        let mut effects = Vec::new();
        match step {
            Step::Launch => {
                let _ = self.table.launch(RUN, launch(), 0, &mut effects);
                self.apply(effects);
            }
            Step::Write => {
                if self.writes < INPUT.len() {
                    let data = INPUT[self.writes];
                    if self
                        .table
                        .write(RUN, ACP_CHANNEL, data, &mut effects)
                        .is_ok()
                    {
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
                    self.table.read(RUN, ACP_CHANNEL, seq, &mut effects);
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
            Step::LetGo => {
                self.table.let_go(RUN, self.now, &mut effects);
                self.apply(effects);
                if self.ended.is_some() {
                    assert!(
                        self.table.entry(RUN).is_none(),
                        "an ended run let go is forgotten"
                    );
                }
            }
            Step::Gate => {
                let open = self
                    .table
                    .entry(RUN)
                    .filter(|entry| entry.ended().is_none());
                let expected = match open {
                    None => Ok(()),
                    Some(entry) if entry.let_go() => Err(Refused::Draining),
                    Some(_) => Err(Refused::Busy),
                };
                let before = self.table.clone();
                let closed = self.table.close();
                assert_eq!(closed, expected, "the gate: {:?}", self.trace);
                if closed.is_ok() {
                    assert_eq!(
                        self.table.open("other", EntryKind::Task, key(1), EPOCH),
                        Err(Refused::Closing)
                    );
                    self.table.reopen();
                    assert_eq!(self.table.closings(), before.closings() + 1);
                } else {
                    assert_eq!(before, self.table, "a refused close changes nothing");
                }
            }
            Step::LaunchRefused => {
                if self.runner.received_launch && !self.runner.started && self.generation == 1 {
                    self.runner.received_launch = false;
                    self.runner.holds = false;
                    self.table.not_sent(RUN, self.now);
                }
            }
            Step::Bind => {
                let before = self.table.clone();
                let bound = self.table.bind(RUN, EXECUTION, &mut effects);
                if bound.is_err() {
                    assert_eq!(before, self.table, "a refused bind changes nothing");
                }
                self.apply(effects);
            }
            Step::Rebind => {
                let bound_before = self
                    .table
                    .entry(RUN)
                    .and_then(|entry| entry.execution().map(str::to_owned));
                if self.table.bind(RUN, NEXT_EXECUTION, &mut effects).is_ok()
                    && bound_before.as_deref() == Some(EXECUTION)
                {
                    self.written_before_rebind = Some(self.written.len());
                    assert!(
                        effects.iter().any(|effect| matches!(
                            effect,
                            Effect::Revoke { execution, .. } if execution == EXECUTION
                        )),
                        "a rebind revokes the turn it leaves"
                    );
                }
                self.apply(effects);
            }
            Step::Revoked => {
                if let Some(execution) = self.revokes_asked.pop() {
                    self.revoked.push(execution.clone());
                    self.table.revoked(RUN, &execution, &mut effects);
                    self.apply(effects);
                }
            }
            Step::RevokeFailed => {
                if let Some(execution) = self.revokes_asked.pop() {
                    self.table.revoke_failed(RUN, &execution);
                }
            }
            Step::BindRefused => {
                if self.runner.bound.take().is_some() {
                    self.table.bind_not_sent(RUN);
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
        self.check(step, adopted_before);
    }

    fn check_end(&self) {
        if let Some(Ended::Lost(lost)) = &self.ended {
            match lost {
                Lost::NotHeld => assert!(
                    !(self.runner.holds && self.generation == 1),
                    "LostOnlyWhenUnheld: {:?}",
                    self.trace
                ),
                Lost::Unreachable => assert!(
                    self.table.unlinked_since().is_some()
                        || self.table.adopted_key() != Some(&key(1)),
                    "Unreachable only without the run's link: {:?}",
                    self.trace
                ),
                Lost::Superseded => assert_eq!(self.generation, 2),
                Lost::Unanswered => assert!(
                    self.trace.contains(&Step::Stop) || self.trace.contains(&Step::LetGo),
                    "Unanswered only after a stop: {:?}",
                    self.trace
                ),
                Lost::OutputGap | Lost::Killed(_) | Lost::NotSent => {}
            }
        }
    }

    fn check(&self, step: Step, adopted_before: bool) {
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
        assert!(self.ended_effects <= 1, "EndAbsorbs: one end");
        assert_eq!(self.ended_effects == 1, self.ended.is_some());
        let Some(entry) = self.table.entry(RUN) else {
            assert!(self.forgot, "only a forgotten run leaves the table");
            return;
        };
        assert!(
            entry.unacked_input_bytes() <= nessa_sandbox::domain::runs::MAX_UNACKED_INPUT_BYTES
        );
        assert_eq!(self.ended.as_ref(), entry.ended());
        let settled = step == Step::Tick || (step == Step::Adopted && !adopted_before);
        let linked = self.table.adopted_key() == Some(&key(1)) && self.generation == 1;
        if settled
            && linked
            && self.runner.holds
            && self.runner.received_launch
            && entry.ended().is_none()
        {
            assert_eq!(
                self.runner.bound.as_deref(),
                entry.execution(),
                "BoundReachesRunner after {step:?}: {:?}",
                self.trace
            );
        }
        if step == Step::Tick {
            for execution in entry.revoking() {
                assert!(
                    self.revokes_asked.iter().any(|asked| asked == execution),
                    "RevokeRetried after a tick: {:?}",
                    self.trace
                );
            }
        }
        if entry.let_go() {
            assert!(
                matches!(entry.phase(), Phase::Stopping),
                "a run let go is being stopped: {:?}",
                self.trace
            );
        }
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
fn spec_ttoken_007_the_next_turn_reaches_the_sandbox_only_after_the_last_turn_is_revoked() {
    let mut world = World::new();
    for step in [
        Step::Launch,
        Step::Started,
        Step::Bind,
        Step::Write,
        Step::Rebind,
        Step::Write,
    ] {
        world.step(step);
    }
    assert_eq!(world.runner.applied, INPUT[0]);
    assert_eq!(world.revokes_asked, [EXECUTION]);
    world.step(Step::RevokeFailed);
    world.step(Step::Write);
    assert_eq!(world.runner.applied, INPUT[0]);
    world.step(Step::Tick);
    assert_eq!(world.revokes_asked, [EXECUTION]);
    world.step(Step::Revoked);
    assert_eq!(world.runner.applied, INPUT.concat());
    assert_eq!(world.runner.bound.as_deref(), Some(NEXT_EXECUTION));
}

#[test]
fn a_turns_input_waits_until_its_allow_set_was_sent() {
    let mut world = World::new();
    world.refreshes_held = true;
    for step in [Step::Launch, Step::Started, Step::Bind, Step::Write] {
        world.step(step);
    }
    assert_eq!(world.refreshes_asked, [EXECUTION]);
    assert!(world.runner.applied.is_empty());
    assert_eq!(world.runner.bound.as_deref(), Some(EXECUTION));

    let mut effects = Vec::new();
    world.table.refresh_failed(RUN, EXECUTION, world.connection);
    world.refreshes_asked.clear();
    world.step(Step::Write);
    assert!(world.runner.applied.is_empty());
    world.step(Step::Tick);
    assert_eq!(world.refreshes_asked, [EXECUTION]);
    world.step(Step::Tick);
    assert_eq!(world.refreshes_asked, [EXECUTION]);

    world.step(Step::Rebind);
    assert_eq!(world.refreshes_asked, [EXECUTION, NEXT_EXECUTION]);
    world
        .table
        .refreshed(RUN, EXECUTION, world.connection, &mut effects);
    world.apply(std::mem::take(&mut effects));
    assert!(world.runner.applied.is_empty());
    world.step(Step::Revoked);
    assert!(world.runner.applied.is_empty());

    world
        .table
        .refreshed(RUN, NEXT_EXECUTION, world.connection, &mut effects);
    world.apply(effects);
    assert_eq!(world.runner.applied, INPUT.concat());
}

#[test]
fn a_turns_input_waits_for_the_allow_set_of_the_connection_it_goes_out_on() {
    let mut world = World::new();
    world.refreshes_held = true;
    for step in [Step::Launch, Step::Started, Step::Bind, Step::Write] {
        world.step(step);
    }
    let first = world.connection;
    world.step(Step::Reconnect);
    world.step(Step::Adopted);
    let second = world.connection;
    assert_ne!(first, second);
    assert_eq!(world.refreshes_asked, [EXECUTION, EXECUTION]);

    let mut effects = Vec::new();
    world.table.refreshed(RUN, EXECUTION, first, &mut effects);
    world.apply(std::mem::take(&mut effects));
    assert!(
        world.runner.applied.is_empty(),
        "the replaced connection's refresh releases nothing"
    );
    world.table.refreshed(RUN, EXECUTION, second, &mut effects);
    world.apply(std::mem::take(&mut effects));
    assert_eq!(world.runner.applied, INPUT[0]);

    world.refreshes_asked.clear();
    world.step(Step::Reconnect);
    world.step(Step::Adopted);
    world.step(Step::Write);
    assert_eq!(world.refreshes_asked, [EXECUTION]);
    assert_eq!(
        world.runner.applied, INPUT[0],
        "a turn already refreshed waits again on a new connection"
    );
    world
        .table
        .refreshed(RUN, EXECUTION, world.connection, &mut effects);
    world.apply(effects);
    assert_eq!(world.runner.applied, INPUT.concat());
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
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    assert!(matches!(sends(&effects)[..], [(3, LeaderFrame::Launch(_))]));
}

#[test]
fn a_stop_left_unanswered_ends_the_run_past_its_deadline_and_is_owed_on_the_next_adopt() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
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
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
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
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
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
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    assert_eq!(table.holds(&key(1), RUN), None);
}

#[test]
fn a_launch_while_the_runner_redials_waits_for_the_adopt_instead_of_failing() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.hello(2, &key(1), &[], 10, &mut effects);
    table.launch(RUN, launch(), 10, &mut effects).unwrap();
    assert_eq!(table.entry(RUN).unwrap().phase(), &Phase::Queued);
    assert!(sends(&effects).is_empty());
    table.adopted(2, &[], &mut effects);
    assert!(matches!(sends(&effects)[..], [(2, LeaderFrame::Launch(_))]));
    assert_eq!(table.entry(RUN).unwrap().phase(), &Phase::Launching);
}

#[test]
fn a_queued_launch_with_no_runner_past_the_budget_ends_unsent_and_owes_nothing() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    table.closed(1, 10);
    let mut effects = Vec::new();
    table.launch(RUN, launch(), 20, &mut effects).unwrap();
    table.tick(10 + LOST_AFTER, &mut effects);
    assert_eq!(
        table.entry(RUN).unwrap().ended(),
        Some(&Ended::Lost(Lost::NotSent))
    );
    effects.clear();
    table.hello(2, &key(1), &listed(), 500, &mut effects);
    table.adopted(2, &[], &mut effects);
    assert!(sends(&effects).is_empty());
}

#[test]
fn a_launch_the_hub_refused_is_sent_again_on_the_next_adopt() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    table.not_sent(RUN, 5);
    assert_eq!(table.entry(RUN).unwrap().phase(), &Phase::Queued);
    effects.clear();
    table.hello(2, &key(1), &[], 6, &mut effects);
    table.adopted(2, &[], &mut effects);
    assert!(matches!(sends(&effects)[..], [(2, LeaderFrame::Launch(_))]));
}

#[test]
fn an_owed_stop_stays_owed_until_a_hello_no_longer_lists_the_run() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    table.closed(1, 0);
    table.tick(LOST_AFTER, &mut effects);
    table.let_go(RUN, LOST_AFTER, &mut effects);
    assert!(table.entry(RUN).is_none());
    assert_eq!(table.holds(&key(1), RUN), None);
    for connection in [2, 3] {
        effects.clear();
        table.hello(connection, &key(1), &listed(), 200, &mut effects);
        table.adopted(connection, &[], &mut effects);
        assert!(matches!(
            sends(&effects)[..],
            [(c, LeaderFrame::Stop(_))] if c == connection
        ));
        table.closed(connection, 300);
    }
    effects.clear();
    table.hello(4, &key(1), &[], 400, &mut effects);
    table.adopted(4, &[], &mut effects);
    assert!(sends(&effects).is_empty());
    assert_eq!(table.holds(&key(1), RUN), Some(false));
}

#[test]
fn redials_that_are_never_adopted_do_not_restart_the_lost_clock() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    table.closed(1, 0);
    table.hello(2, &key(1), &listed(), 60, &mut effects);
    table.closed(2, 80);
    table.hello(3, &key(1), &listed(), 90, &mut effects);
    table.tick(LOST_AFTER, &mut effects);
    assert_eq!(
        table.entry(RUN).unwrap().ended(),
        Some(&Ended::Lost(Lost::Unreachable))
    );
}

#[test]
fn a_run_let_go_is_stopped_at_once_and_forgotten_when_it_ends() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    effects.clear();
    table.let_go(RUN, 0, &mut effects);
    assert!(matches!(
        sends(&effects)[..],
        [(1, LeaderFrame::Stop(stop))] if stop.grace_ms == 0 && stop.kill_ms == 0
    ));
    assert_eq!(table.close(), Err(Refused::Draining));
    effects.clear();
    table.frame(
        1,
        &key(1),
        &RunnerFrame::Exited(Exited {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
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
        .any(|effect| matches!(effect, Effect::Forgot { run } if run == RUN)));
    assert!(table.is_empty());
    assert_eq!(table.close(), Ok(()));
    assert_eq!(
        table.open(RUN, EntryKind::Turn, key(1), EPOCH),
        Err(Refused::Closing)
    );
}

#[test]
fn a_launch_refused_on_a_healthy_link_is_sent_again_into_its_awake_instance_and_nothing_else_is_lost(
) {
    let mut table = adopted_table(1, &[]);
    table.open("other", EntryKind::Task, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch("other", launch(), 0, &mut effects).unwrap();
    table.refreshed("other", "other", 1, &mut effects);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    table.not_sent(RUN, 10);
    assert_eq!(table.entry(RUN).unwrap().phase(), &Phase::Queued);
    assert_eq!(table.unlinked_since(), None);
    effects.clear();
    table.tick(20, &mut effects);
    assert!(sends(&effects).is_empty());
    table.launch_queued(&key(2), &mut effects);
    assert!(sends(&effects).is_empty(), "never into another instance");
    table.launch_queued(&key(1), &mut effects);
    assert!(matches!(sends(&effects)[..], [(1, LeaderFrame::Launch(_))]));
    assert_eq!(table.entry(RUN).unwrap().phase(), &Phase::Launching);
    table.not_sent(RUN, 30);
    effects.clear();
    table.tick(10 + LOST_AFTER, &mut effects);
    assert_eq!(
        table.entry(RUN).unwrap().ended(),
        Some(&Ended::Lost(Lost::NotSent))
    );
    assert!(table.entry("other").unwrap().ended().is_none());
}

#[test]
fn a_task_is_launched_only_after_the_allow_set_of_its_connection_was_sent() {
    let refreshes = |effects: &[Effect]| -> Vec<u64> {
        effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Refresh {
                    run,
                    execution,
                    connection,
                    ..
                } if run == "task" && execution == "task" => Some(*connection),
                _ => None,
            })
            .collect()
    };
    let mut table = adopted_table(1, &[]);
    table.open("task", EntryKind::Task, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch("task", launch(), 0, &mut effects).unwrap();
    assert_eq!(refreshes(&effects), [1]);
    assert!(sends(&effects).is_empty(), "the launch waits");
    assert_eq!(table.entry("task").unwrap().phase(), &Phase::Queued);

    effects.clear();
    table.launch_queued(&key(1), &mut effects);
    table.tick(1, &mut effects);
    assert!(sends(&effects).is_empty());
    assert!(refreshes(&effects).is_empty(), "asked once on a connection");

    table.closed(1, 2);
    table.hello(2, &key(1), &[], 2, &mut effects);
    table.adopted(2, &[], &mut effects);
    assert_eq!(refreshes(&effects), [2]);
    assert!(sends(&effects).is_empty());

    effects.clear();
    table.refreshed("task", "task", 1, &mut effects);
    assert!(
        sends(&effects).is_empty(),
        "the replaced connection's refresh launches nothing"
    );
    table.refresh_failed("task", "task", 2);
    table.tick(3, &mut effects);
    assert_eq!(refreshes(&effects), [2]);
    effects.clear();
    table.refreshed("task", "task", 2, &mut effects);
    assert!(matches!(sends(&effects)[..], [(2, LeaderFrame::Launch(_))]));
    assert_eq!(table.entry("task").unwrap().phase(), &Phase::Launching);
}

#[test]
fn a_launch_while_another_generation_says_hello_is_superseded_at_once() {
    let mut table = adopted_table(1, &[]);
    let mut effects = Vec::new();
    table.hello(2, &key(2), &[], 5, &mut effects);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    table.launch(RUN, launch(), 5, &mut effects).unwrap();
    assert_eq!(
        table.entry(RUN).unwrap().ended(),
        Some(&Ended::Lost(Lost::Superseded))
    );
}

#[test]
fn an_adopt_ends_every_open_run_of_another_generation() {
    let mut table = adopted_table(1, &[]);
    let mut effects = Vec::new();
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    table.hello(2, &key(2), &[], 5, &mut effects);
    table.open("late", EntryKind::Turn, key(1), EPOCH).unwrap();
    table.adopted(2, &[], &mut effects);
    assert_eq!(
        table.entry("late").unwrap().ended(),
        Some(&Ended::Lost(Lost::Superseded))
    );
    assert!(!table.busy());
}

#[test]
fn owed_stops_are_kept_only_for_the_instance_the_record_says_is_live() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    table.closed(1, 0);
    table.tick(LOST_AFTER, &mut effects);
    table.let_go(RUN, LOST_AFTER, &mut effects);
    table.owed_only_to(Some(&key(1)));
    assert_eq!(table.holds(&key(1), RUN), None);
    assert!(!table.unused());
    table.owed_only_to(Some(&key(2)));
    assert!(table.unused());
}

#[test]
fn a_run_whose_cleanup_the_runner_could_not_confirm_is_held_until_its_instance_is_gone() {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    table.frame(
        1,
        &key(1),
        &RunnerFrame::Exited(Exited {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
            cleanup: Cleanup {
                confirmed: false,
                forced: true,
            },
            workspace_changed: false,
        }),
        &mut effects,
    );
    table.let_go(RUN, 0, &mut effects);
    assert!(table.entry(RUN).is_none());
    assert_eq!(table.holds(&key(1), RUN), None);
    table.closed(1, 0);
    table.hello(2, &key(1), &[], 10, &mut effects);
    table.adopted(2, &[], &mut effects);
    assert_eq!(table.holds(&key(1), RUN), None);
    assert!(table.needs_record());
    table.owed_only_to(Some(&key(1)));
    assert_eq!(table.holds(&key(1), RUN), None);
    table.owed_only_to(None);
    assert!(!table.needs_record());
}

fn exited(confirmed: bool) -> RunnerFrame {
    RunnerFrame::Exited(Exited {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        cleanup: Cleanup {
            confirmed,
            forced: true,
        },
        workspace_changed: false,
    })
}

fn given_up_and_listed_again() -> (RunTable, Vec<Effect>) {
    let mut table = adopted_table(1, &[]);
    table.open(RUN, EntryKind::Turn, key(1), EPOCH).unwrap();
    let mut effects = Vec::new();
    table.launch(RUN, launch(), 0, &mut effects).unwrap();
    table.closed(1, 0);
    table.tick(LOST_AFTER, &mut effects);
    table.let_go(RUN, LOST_AFTER, &mut effects);
    table.hello(2, &key(1), &listed(), LOST_AFTER, &mut effects);
    table.adopted(2, &[], &mut effects);
    assert_eq!(table.holds(&key(1), RUN), None);
    (table, effects)
}

#[test]
fn a_confirmed_exit_settles_the_stop_owed_to_a_run_given_up_on() {
    let (mut table, mut effects) = given_up_and_listed_again();
    table.frame(2, &key(1), &exited(true), &mut effects);
    assert_eq!(table.holds(&key(1), RUN), Some(false));
    assert!(!table.needs_record());
}

#[test]
fn an_unconfirmed_exit_of_a_run_given_up_on_stays_unknown_past_the_next_hello() {
    let (mut table, mut effects) = given_up_and_listed_again();
    table.frame(2, &key(1), &exited(false), &mut effects);
    assert_eq!(table.holds(&key(1), RUN), None);
    table.closed(2, LOST_AFTER);
    table.hello(3, &key(1), &[], LOST_AFTER, &mut effects);
    table.adopted(3, &[], &mut effects);
    assert_eq!(table.holds(&key(1), RUN), None);
    table.owed_only_to(None);
    assert!(!table.needs_record());
}

#[test]
fn spec_ttoken_002_the_run_learns_its_turn_on_launch_adopt_and_after_a_refused_send() {
    let mut world = World::new();
    for step in [Step::Bind, Step::Launch] {
        world.step(step);
    }
    assert_eq!(world.runner.bound.as_deref(), Some(EXECUTION));
    world.step(Step::Started);
    world.runner.bound = None;
    world.step(Step::Reconnect);
    world.step(Step::Adopted);
    assert_eq!(
        world.runner.bound.as_deref(),
        Some(EXECUTION),
        "a binding lost with its connection is sent again on the next adopt"
    );
    world.step(Step::BindRefused);
    assert_eq!(world.runner.bound, None);
    world.step(Step::Tick);
    assert_eq!(world.runner.bound.as_deref(), Some(EXECUTION));
}
