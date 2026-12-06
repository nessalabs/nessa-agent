use nessa_deployment::StoreIncarnation;
use nessa_protocol::sandbox_runner::{
    Ack, Cleanup, Data, Exited, Killed, Launch, LeaderFrame, McpOpened, Output, OutputClosed,
    RunnerFrame, Started, ACP_CHANNEL,
};
use nessa_sandbox::{
    domain::runs::{Effect, EntryKind, Refused, RunTable, MAX_MCP_CHANNELS},
    Generation, InstanceKey, SandboxId,
};

const CHAT: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";
const RUN: &str = "lease-1";
const EPOCH: u64 = 7;

fn key() -> InstanceKey {
    InstanceKey {
        sandbox: SandboxId::for_conversation(CHAT).unwrap(),
        store: StoreIncarnation::from_bytes([1; 16]),
        generation: Generation::new(1).unwrap(),
    }
}

struct World {
    table: RunTable,
    connection: u64,
}

impl World {
    fn unlaunched() -> Self {
        let mut table = RunTable::new(100);
        table.open(RUN, EntryKind::Turn, key(), EPOCH).unwrap();
        let mut world = Self {
            table,
            connection: 0,
        };
        world.adopt();
        world
    }

    fn live() -> Self {
        let mut world = Self::unlaunched();
        let launch = LeaderFrame::Launch(Box::new(Launch {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
            conversation: CHAT.to_owned(),
            agent: nessa_agent_launch::spec::launch_spec(
                nessa_agent_launch::spec::LaunchAgent::Claude,
            ),
            binding: Default::default(),
        }));
        let mut effects = Vec::new();
        world.table.launch(RUN, launch, 0, &mut effects).unwrap();
        world.frame(RunnerFrame::Started(Started {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
            uid: 20_000,
        }));
        world
    }

    fn adopt(&mut self) -> Vec<Effect> {
        self.connection += 1;
        let mut effects = Vec::new();
        self.table
            .hello(self.connection, &key(), &[], 0, &mut effects);
        self.table
            .adopted(self.connection, &Vec::<Killed>::new(), &mut effects);
        effects
    }

    fn frame(&mut self, frame: RunnerFrame) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.table
            .frame(self.connection, &key(), &frame, &mut effects);
        effects
    }

    fn opened_at(&mut self, channel: &str, cmd_epoch: u64) -> Vec<Effect> {
        self.frame(RunnerFrame::McpOpened(McpOpened {
            run: RUN.to_owned(),
            cmd_epoch,
            channel: channel.to_owned(),
            server: "mcptest".to_owned(),
        }))
    }

    fn opened(&mut self, channel: &str) -> Vec<Effect> {
        self.opened_at(channel, EPOCH)
    }

    fn output(&mut self, channel: &str, seq: u64) -> Vec<Effect> {
        self.frame(RunnerFrame::Output(Output {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
            channel: channel.to_owned(),
            seq,
            data: Data(vec![seq as u8]),
        }))
    }

    fn channels(&self) -> Vec<String> {
        self.table
            .entry(RUN)
            .map(|entry| entry.channels().map(str::to_owned).collect())
            .unwrap_or_default()
    }
}

fn closes(effects: &[Effect], channel: &str) -> usize {
    effects
        .iter()
        .filter(|effect| {
            matches!(effect, Effect::Send(_, LeaderFrame::InputClosed(closed))
                if closed.run == RUN && closed.cmd_epoch == EPOCH && closed.channel == channel)
        })
        .count()
}

fn held(effects: &[Effect], channel: &str) -> bool {
    effects.iter().any(|effect| {
        matches!(effect, Effect::Opened { run, channel: named, server }
            if run == RUN && named == channel && server == "mcptest")
    })
}

fn ended(effects: &[Effect], channel: &str) -> usize {
    effects
        .iter()
        .filter(|effect| {
            matches!(effect, Effect::EndOfOutput { run, channel: named }
                if run == RUN && named == channel)
        })
        .count()
}

#[test]
fn a_live_turn_holds_the_channel_its_runner_opens() {
    let mut world = World::live();
    let effects = world.opened("mcp:0");
    assert!(held(&effects, "mcp:0"));
    assert_eq!(closes(&effects, "mcp:0"), 0);
    assert_eq!(world.channels(), ["mcp:0"]);
    assert!(!held(&world.opened("mcp:0"), "mcp:0"));
    assert_eq!(world.channels(), ["mcp:0"]);
}

#[test]
fn a_channel_is_held_only_for_a_run_that_is_live_at_its_epoch() {
    let mut world = World::unlaunched();
    let effects = world.opened("mcp:0");
    assert!(!held(&effects, "mcp:0"));
    assert!(world.channels().is_empty());

    let mut world = World::live();
    let effects = world.opened_at("mcp:0", EPOCH + 1);
    assert!(!held(&effects, "mcp:0"));
    assert_eq!(closes(&effects, "mcp:0"), 0);

    let stale = world.connection;
    world.adopt();
    let mut effects = Vec::new();
    world.table.frame(
        stale,
        &key(),
        &RunnerFrame::McpOpened(McpOpened {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
            channel: "mcp:0".to_owned(),
            server: "mcptest".to_owned(),
        }),
        &mut effects,
    );
    assert!(!held(&effects, "mcp:0"));

    world.frame(RunnerFrame::Exited(Exited {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        cleanup: Cleanup {
            confirmed: true,
            forced: false,
        },
        workspace_changed: false,
    }));
    let effects = world.opened("mcp:0");
    assert!(!held(&effects, "mcp:0"));
    assert!(world.channels().is_empty());
}

#[test]
fn only_a_stand_in_channel_can_be_opened_and_the_agents_stream_is_left_alone() {
    let mut world = World::live();
    for channel in [ACP_CHANNEL, "git:0", ""] {
        let effects = world.opened(channel);
        assert!(!held(&effects, channel), "{channel}");
        assert_eq!(closes(&effects, channel), 0, "{channel}");
        if channel != ACP_CHANNEL {
            assert_eq!(closes(&world.output(channel, 5), channel), 0, "{channel}");
        }
    }
    assert!(world.channels().is_empty());
}

#[test]
fn a_run_holds_a_bounded_number_of_channels() {
    let mut world = World::live();
    for index in 0..MAX_MCP_CHANNELS {
        assert!(held(
            &world.opened(&format!("mcp:{index}")),
            &format!("mcp:{index}")
        ));
    }
    let over = format!("mcp:{MAX_MCP_CHANNELS}");
    let effects = world.opened(&over);
    assert!(!held(&effects, &over));
    assert_eq!(closes(&effects, &over), 1);
    assert_eq!(world.channels().len(), MAX_MCP_CHANNELS);

    world.frame(RunnerFrame::OutputClosed(OutputClosed {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        channel: "mcp:3".to_owned(),
    }));
    assert!(held(&world.opened(&over), &over));
}

#[test]
fn bytes_on_a_channel_the_table_does_not_hold_are_answered_with_a_close() {
    let mut world = World::live();
    let effects = world.output("mcp:0", 0);
    assert_eq!(closes(&effects, "mcp:0"), 1);
    assert!(!effects
        .iter()
        .any(|effect| matches!(effect, Effect::Deliver { .. })));
    assert!(world.table.entry(RUN).unwrap().ended().is_none());
}

#[test]
fn each_channel_numbers_and_delivers_its_own_bytes() {
    let mut world = World::live();
    world.opened("mcp:0");
    world.opened("mcp:1");
    for (channel, seq) in [("mcp:0", 0), ("mcp:1", 0), (ACP_CHANNEL, 0), ("mcp:0", 1)] {
        let effects = world.output(channel, seq);
        assert!(
            effects.iter().any(|effect| matches!(effect,
                Effect::Deliver { channel: named, seq: at, data, .. }
                    if named == channel && *at == seq && data == &[seq as u8])),
            "{channel} {seq}: {effects:?}"
        );
    }
    let repeat = world.output("mcp:0", 1);
    assert!(!repeat
        .iter()
        .any(|effect| matches!(effect, Effect::Deliver { .. })));

    let mut effects = Vec::new();
    world.table.read(RUN, "mcp:0", 1, &mut effects);
    assert!(effects.iter().any(|effect| matches!(effect,
        Effect::Send(_, LeaderFrame::Ack(ack)) if ack.channel == "mcp:0" && ack.seq == 1)));
}

#[test]
fn a_gap_on_a_channel_closes_that_channel_and_leaves_the_run() {
    let mut world = World::live();
    world.opened("mcp:0");
    let effects = world.output("mcp:0", 2);
    assert_eq!(closes(&effects, "mcp:0"), 1);
    assert_eq!(ended(&effects, "mcp:0"), 1);
    assert!(world.table.entry(RUN).unwrap().ended().is_none());
    assert!(!world
        .output("mcp:0", 0)
        .iter()
        .any(|effect| matches!(effect, Effect::Deliver { .. })));
}

#[test]
fn input_goes_out_on_its_channel_and_is_sent_again_after_a_re_adopt() {
    let mut world = World::live();
    world.opened("mcp:0");
    let mut effects = Vec::new();
    world
        .table
        .write(RUN, "mcp:0", b"answer", &mut effects)
        .unwrap();
    world
        .table
        .write(RUN, ACP_CHANNEL, b"prompt", &mut effects)
        .unwrap();
    let sent = |effects: &[Effect], channel: &str, data: &[u8]| {
        effects.iter().any(|effect| {
            matches!(effect, Effect::Send(_, LeaderFrame::Input(input))
                if input.channel == channel && input.seq == 0 && input.data.0 == data)
        })
    };
    assert!(sent(&effects, "mcp:0", b"answer"));
    assert!(sent(&effects, ACP_CHANNEL, b"prompt"));
    assert_eq!(
        world.table.write(RUN, "mcp:9", b"x", &mut effects),
        Err(Refused::Closed)
    );

    world.frame(RunnerFrame::Ack(Ack {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        channel: ACP_CHANNEL.to_owned(),
        seq: 0,
    }));
    world.connection += 1;
    let mut effects = Vec::new();
    world.table.hello(
        world.connection,
        &key(),
        &[nessa_protocol::sandbox_runner::HelloRun {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
            kind: nessa_protocol::sandbox_runner::RunKind::Turn,
        }],
        0,
        &mut effects,
    );
    world
        .table
        .adopted(world.connection, &Vec::<Killed>::new(), &mut effects);
    assert!(sent(&effects, "mcp:0", b"answer"));
    assert!(!sent(&effects, ACP_CHANNEL, b"prompt"));
}

#[test]
fn closing_a_channel_tells_the_runner_once_and_refuses_more() {
    let mut world = World::live();
    world.opened("mcp:0");
    let mut effects = Vec::new();
    world.table.close_channel(RUN, "mcp:0", &mut effects);
    world.table.close_channel(RUN, "mcp:0", &mut effects);
    assert_eq!(closes(&effects, "mcp:0"), 1);
    assert_eq!(ended(&effects, "mcp:0"), 1);
    assert_eq!(
        world.table.write(RUN, "mcp:0", b"x", &mut effects),
        Err(Refused::Closed)
    );
    assert!(!world
        .output("mcp:0", 0)
        .iter()
        .any(|effect| matches!(effect, Effect::Deliver { .. })));
    assert_eq!(world.channels(), ["mcp:0"]);

    world.frame(RunnerFrame::OutputClosed(OutputClosed {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        channel: "mcp:0".to_owned(),
    }));
    assert!(world.channels().is_empty());
}

#[test]
fn a_stand_in_that_leaves_ends_its_channel() {
    let mut world = World::live();
    world.opened("mcp:0");
    let effects = world.frame(RunnerFrame::OutputClosed(OutputClosed {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        channel: "mcp:0".to_owned(),
    }));
    assert_eq!(ended(&effects, "mcp:0"), 1);
    assert_eq!(ended(&effects, ACP_CHANNEL), 0);
    assert!(world.channels().is_empty());
}

#[test]
fn the_runs_end_ends_every_channel_it_held() {
    let mut world = World::live();
    world.opened("mcp:0");
    world.opened("mcp:1");
    let effects = world.frame(RunnerFrame::Exited(Exited {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        cleanup: Cleanup {
            confirmed: true,
            forced: false,
        },
        workspace_changed: false,
    }));
    for channel in ["mcp:0", "mcp:1", ACP_CHANNEL] {
        assert_eq!(ended(&effects, channel), 1, "{channel}");
    }
    assert!(world.channels().is_empty());
    let mut effects = Vec::new();
    assert_eq!(
        world.table.write(RUN, "mcp:0", b"x", &mut effects),
        Err(Refused::Closed)
    );
}

#[test]
fn a_stand_in_that_leaves_has_everything_it_sent_acknowledged() {
    let mut world = World::live();
    world.opened("mcp:0");
    world.output("mcp:0", 0);
    world.output("mcp:0", 1);
    let mut effects = Vec::new();
    world.table.read(RUN, "mcp:0", 0, &mut effects);
    let left = world.frame(RunnerFrame::OutputClosed(OutputClosed {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        channel: "mcp:0".to_owned(),
    }));
    let acked: Vec<u64> = left
        .iter()
        .filter_map(|effect| match effect {
            Effect::Send(_, LeaderFrame::Ack(ack)) if ack.channel == "mcp:0" => Some(ack.seq),
            _ => None,
        })
        .collect();
    assert_eq!(acked, [1]);

    world.opened("mcp:1");
    world.output("mcp:1", 0);
    let mut effects = Vec::new();
    world.table.read(RUN, "mcp:1", 0, &mut effects);
    let left = world.frame(RunnerFrame::OutputClosed(OutputClosed {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        channel: "mcp:1".to_owned(),
    }));
    assert!(!left
        .iter()
        .any(|effect| matches!(effect, Effect::Send(_, LeaderFrame::Ack(_)))));
}

#[test]
fn a_close_owed_while_the_runner_reconnects_goes_out_once_it_is_adopted() {
    let mut world = World::live();
    world.connection += 1;
    let mut effects = Vec::new();
    world.table.hello(
        world.connection,
        &key(),
        &[nessa_protocol::sandbox_runner::HelloRun {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
            kind: nessa_protocol::sandbox_runner::RunKind::Turn,
        }],
        0,
        &mut effects,
    );
    let replayed = world.output("mcp:0", 0);
    assert_eq!(closes(&replayed, "mcp:0"), 0);
    let again = world.output("mcp:0", 1);
    assert_eq!(closes(&again, "mcp:0"), 0);
    for extra in 0..=MAX_MCP_CHANNELS {
        world.opened(&format!("mcp:{}", extra + 1));
    }
    let over = format!("mcp:{}", MAX_MCP_CHANNELS + 1);
    world.output("mcp:1", 0);
    let left = world.frame(RunnerFrame::OutputClosed(OutputClosed {
        run: RUN.to_owned(),
        cmd_epoch: EPOCH,
        channel: "mcp:1".to_owned(),
    }));
    assert!(!left
        .iter()
        .any(|effect| matches!(effect, Effect::Send(_, LeaderFrame::Ack(_)))));

    let mut adopted = Vec::new();
    world
        .table
        .adopted(world.connection, &Vec::<Killed>::new(), &mut adopted);
    assert_eq!(closes(&adopted, "mcp:0"), 1);
    assert_eq!(closes(&adopted, &over), 1);
    assert_eq!(closes(&adopted, "mcp:1"), 0);
    let acks = |effects: &[Effect]| {
        effects
            .iter()
            .filter(|effect| {
                matches!(effect, Effect::Send(_, LeaderFrame::Ack(ack))
                    if ack.channel == "mcp:1" && ack.seq == 0)
            })
            .count()
    };
    assert_eq!(acks(&adopted), 1);

    world.connection += 1;
    let mut effects = Vec::new();
    world.table.hello(
        world.connection,
        &key(),
        &[nessa_protocol::sandbox_runner::HelloRun {
            run: RUN.to_owned(),
            cmd_epoch: EPOCH,
            kind: nessa_protocol::sandbox_runner::RunKind::Turn,
        }],
        0,
        &mut effects,
    );
    let mut second = Vec::new();
    world
        .table
        .adopted(world.connection, &Vec::<Killed>::new(), &mut second);
    assert_eq!(closes(&second, "mcp:0"), 0);
    assert_eq!(closes(&second, &over), 0);
    assert_eq!(acks(&second), 0);
}
