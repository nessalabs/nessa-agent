use std::{collections::BTreeMap, ffi::OsString, path::Path};

use nessa_agent_domain::agent_execution::leases::{LeaseEndCause, LeaseId, LeaseRefusal};
use nessa_agent_ports::agent_execution::{
    agents::AgentError,
    providers::{HarnessLaunch, HarnessProcess},
};
use nessa_conversation::{
    application::{
        LeaseRelease, OrgSandboxes, SandboxOpen, SandboxPhase, SandboxResetError, SandboxRun,
    },
    domain::{BackgroundCommand, TaskCause, TaskInitiator, TaskStop},
};
use nessa_protocol::{
    lease::Data,
    sandbox_runner::{
        Adopted, Cleanup, EgressConnection, Exited, McpOpened, Output, OutputClosed,
        SnapshotFailed, SnapshotFailure, Started, ACP_CHANNEL,
    },
};
use nessa_telemetry::testing::{told_lines_in, Told};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::watch,
};

use super::*;

const LEASE: &str = "6f1c2d3e-4a5b-4c6d-8e7f-90a1b2c3d4e5";

fn lease() -> LeaseId {
    LeaseId::new(LEASE.to_owned()).unwrap()
}

impl World {
    fn service(&self) -> OrgSandboxService {
        OrgSandboxService(self.runs.clone().unwrap())
    }

    async fn waking(&self) -> InstanceKey {
        let sandbox = nessa_sandbox::SandboxId::for_conversation(CHAT).unwrap();
        for _ in 0..200 {
            if let Some(stored) = self.store.load(&sandbox).unwrap() {
                let key = stored.record.instance_key();
                if self.provider.state(&key).await.ok() == Some(InstanceState::Running) {
                    return key;
                }
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the sandbox never woke");
    }

    async fn runner(&self) -> (InstanceKey, Client) {
        let key = self.waking().await;
        let mut client = self.adopted(&key).await;
        send(
            &mut client,
            RunnerFrame::Adopted(Adopted {
                epoch: 3,
                killed: Vec::new(),
            }),
        )
        .await;
        (key, client)
    }
}

async fn run_frame(client: &mut Client) -> Option<LeaderFrame> {
    loop {
        match next(client).await? {
            LeaderFrame::EgressPolicy(_) => continue,
            frame => return Some(frame),
        }
    }
}

async fn opened(world: &World) -> (Arc<dyn SandboxRun>, InstanceKey, Client) {
    let service = world.service();
    let opening = tokio::spawn(async move {
        let lease = lease();
        service
            .open(SandboxOpen {
                conversation: CHAT,
                lease: &lease,
                initiator: Some("user:ana"),
                agent: "claude",
            })
            .await
    });
    let (key, client) = world.runner().await;
    let run = opening
        .await
        .unwrap()
        .expect("the sandbox opened the lease");
    (run, key, client)
}

fn launch() -> HarnessLaunch {
    HarnessLaunch {
        here: None,
        environment: BTreeMap::from([(
            OsString::from("ANTHROPIC_MODEL"),
            OsString::from("claude-sonnet"),
        )]),
    }
}

#[tokio::test]
async fn stop_during_runner_startup_releases_the_task_without_sending_start_task() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let service = world.service();
    let (stop, stopping) = watch::channel(None);
    let command = BackgroundCommand::new("true", 1).unwrap();
    let mut task =
        tokio::spawn(async move { service.task(CHAT.to_owned(), command, stopping).await });
    let key = world.waking().await;
    let mut client = world.adopted(&key).await;
    stop.send(Some(TaskStop::Requested {
        execution: "exec-1".into(),
        initiator: TaskInitiator::new("user:ana".into(), "desktop".into(), "stop".into()).unwrap(),
    }))
    .unwrap();
    send(
        &mut client,
        RunnerFrame::Adopted(Adopted {
            epoch: 3,
            killed: Vec::new(),
        }),
    )
    .await;

    let outcome = tokio::select! {
        biased;
        frame = run_frame(&mut client) => panic!("unexpected runner frame: {frame:?}"),
        outcome = &mut task => outcome.unwrap(),
    };
    assert_eq!(outcome.cause, TaskCause::Cancelled);
    assert_eq!(outcome.error, None);

    world.hub.refresh_egress(&key).await.unwrap();
    let frame = next(&mut client).await;
    assert!(
        matches!(frame, Some(LeaderFrame::EgressPolicy(_))),
        "expected the policy refresh, got {frame:?}"
    );

    let reset = tokio::time::timeout(
        Duration::from_secs(10),
        world.service().reset(CHAT, "user:ana"),
    )
    .await
    .expect("reset completes after cancellation")
    .unwrap()
    .unwrap();
    assert_eq!(reset.phase, SandboxPhase::Asleep);
}

#[tokio::test]
async fn a_turn_runs_through_the_sandbox_and_ends_with_the_runners_cleanup() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let (run, _key, mut client) = opened(&world).await;
    assert_eq!(
        world.service().view(CHAT).map(|view| view.phase),
        Some(SandboxPhase::Awake)
    );
    let host = run.host();
    assert_eq!(host.workspace(), Path::new("/workspace"));
    let mut process = host.start(launch()).unwrap();
    assert!(matches!(host.start(launch()), Err(AgentError::Closed)));
    let Some(LeaderFrame::Launch(launch)) = run_frame(&mut client).await else {
        panic!("expected the launch");
    };
    assert_eq!(launch.run, LEASE);
    assert_eq!(launch.cmd_epoch, 3);
    assert_eq!(launch.conversation, CHAT);
    assert_eq!(launch.binding["ANTHROPIC_MODEL"], "claude-sonnet");
    assert_eq!(
        launch.agent.executable,
        nessa_agent_launch::spec::launch_spec(
            nessa_agent_launch::spec::LaunchAgent::named("claude").unwrap()
        )
        .executable
    );

    process.input.write_all(b"ping").await.unwrap();
    send(
        &mut client,
        RunnerFrame::Started(Started {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            uid: 20_000,
        }),
    )
    .await;
    let Some(LeaderFrame::Input(input)) = run_frame(&mut client).await else {
        panic!("expected the input held until started");
    };
    assert_eq!(
        (input.seq, input.data.0.as_slice()),
        (0, b"ping".as_slice())
    );

    for (seq, data) in [
        (0, b"hel".as_slice()),
        (0, b"hel".as_slice()),
        (1, b"lo".as_slice()),
    ] {
        send(
            &mut client,
            RunnerFrame::Output(Output {
                run: LEASE.to_owned(),
                cmd_epoch: 3,
                channel: ACP_CHANNEL.to_owned(),
                seq,
                data: Data(data.to_vec()),
            }),
        )
        .await;
    }
    let mut read = [0u8; 5];
    process.output.read_exact(&mut read).await.unwrap();
    assert_eq!(&read, b"hello");

    send(
        &mut client,
        RunnerFrame::EgressConnection(EgressConnection {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            host: "registry.npmjs.org".to_owned(),
            port: 443,
            allowed: true,
            policy_revision: 1,
            bytes_up: 10,
            bytes_down: 20,
        }),
    )
    .await;

    assert_eq!(
        world.service().reset(CHAT, "user:ana").await,
        Err(SandboxResetError::TurnRunning)
    );

    let cleanup = tokio::spawn(async move {
        process
            .control
            .cleanup(Duration::from_millis(100), Duration::from_millis(100))
            .await
    });
    loop {
        match run_frame(&mut client).await {
            Some(LeaderFrame::Stop(stop)) => {
                assert_eq!((stop.grace_ms, stop.kill_ms), (100, 100));
                break;
            }
            Some(LeaderFrame::Ack(_)) => continue,
            other => panic!("expected the stop, got {other:?}"),
        }
    }
    send(
        &mut client,
        RunnerFrame::Exited(Exited {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            cleanup: Cleanup {
                confirmed: true,
                forced: false,
            },
            workspace_changed: true,
        }),
    )
    .await;
    assert!(!cleanup.await.unwrap().unwrap().forced);
    assert_eq!(
        run.end(LeaseEndCause::Idle).await,
        LeaseRelease::Released(
            nessa_agent_domain::agent_execution::leases::LeaseCleanup::Confirmed { forced: false }
        )
    );
    let connections = world.audit.connections();
    assert_eq!(connections.len(), 1);
    assert_eq!(connections[0].report.host, "registry.npmjs.org");
}

#[tokio::test]
async fn a_run_whose_runner_never_returns_is_lost_past_the_budget_and_not_before() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let (run, _key, mut client) = opened(&world).await;
    let host = run.host();
    let mut process = host.start(launch()).unwrap();
    let Some(LeaderFrame::Launch(_)) = run_frame(&mut client).await else {
        panic!("expected the launch");
    };
    let ends = run.ends();
    drop(client);
    let runs = world.runs.clone().unwrap();
    for _ in 0..200 {
        if !matches!(world.hub.presence(&_key), Presence::Connected) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    world.clock.fetch_add(89_000, Ordering::SeqCst);
    runs.tick_once().await;
    let mut ends = Box::pin(ends);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut ends)
            .await
            .is_err(),
        "a run is not lost inside the budget"
    );
    world.clock.fetch_add(2_000, Ordering::SeqCst);
    runs.tick_once().await;
    assert_eq!(ends.await, LeaseEndCause::Lost);
    assert!(matches!(
        process
            .control
            .cleanup(Duration::from_millis(10), Duration::from_millis(10))
            .await,
        Err(AgentError::CleanupUncertain)
    ));
    let mut rest = Vec::new();
    process.output.read_to_end(&mut rest).await.unwrap();
    assert!(rest.is_empty());
}

#[tokio::test]
async fn an_agent_the_sandbox_cannot_launch_is_refused_before_waking() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let lease = lease();
    let refused = world
        .service()
        .open(SandboxOpen {
            conversation: CHAT,
            lease: &lease,
            initiator: Some("user:ana"),
            agent: "opencode",
        })
        .await
        .err();
    assert_eq!(refused, Some(LeaseRefusal::AgentUnavailable));
    assert_eq!(world.service().view(CHAT), None);
}

#[tokio::test]
async fn spec_agent_039_no_sandbox_for_standard() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let lease = lease();
    let refused = world
        .service()
        .open(SandboxOpen {
            conversation: CHAT,
            lease: &lease,
            initiator: Some("user:ana"),
            agent: "quokka",
        })
        .await
        .err();
    assert_eq!(refused, Some(LeaseRefusal::AgentUnavailable));
    assert_eq!(world.service().view(CHAT), None);
}

#[tokio::test]
async fn a_reset_waits_for_a_turn_let_go_to_end_and_then_resets() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let (run, _key, mut client) = opened(&world).await;
    let process = run.host().start(launch()).unwrap();
    let Some(LeaderFrame::Launch(_)) = run_frame(&mut client).await else {
        panic!("expected the launch");
    };
    drop(process);
    drop(run);
    let service = world.service();
    let mut reset = Box::pin(async move { service.reset(CHAT, "user:ana").await });
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut reset)
            .await
            .is_err(),
        "a reset waits while the let-go run is stopping"
    );
    let Some(LeaderFrame::Stop(stop)) = run_frame(&mut client).await else {
        panic!("expected the stop of the run let go");
    };
    assert_eq!((stop.grace_ms, stop.kill_ms), (0, 0));
    send(
        &mut client,
        RunnerFrame::Exited(Exited {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            cleanup: Cleanup {
                confirmed: true,
                forced: true,
            },
            workspace_changed: false,
        }),
    )
    .await;
    let answered = tokio::time::timeout(Duration::from_secs(10), reset)
        .await
        .expect("the reset ends once the run ended");
    assert_ne!(answered, Err(SandboxResetError::TurnRunning));
}

#[tokio::test]
async fn a_lease_let_go_after_its_run_was_lost_is_not_accounted_as_released() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let service = world.service();
    let opening = tokio::spawn(async move {
        let lease = lease();
        service
            .open(SandboxOpen {
                conversation: CHAT,
                lease: &lease,
                initiator: Some("user:ana"),
                agent: "claude",
            })
            .await
    });
    let key = world.waking().await;
    let mut client = world.dial(None).await.unwrap();
    send(&mut client, RunnerFrame::Hello(world.hello(&key))).await;
    let Some(LeaderFrame::Adopt(adopt)) = next(&mut client).await else {
        panic!("expected adopt");
    };
    send(
        &mut client,
        RunnerFrame::Adopted(Adopted {
            epoch: 3,
            killed: Vec::new(),
        }),
    )
    .await;
    let run = opening.await.unwrap().unwrap();
    let process = run.host().start(launch()).unwrap();
    let Some(LeaderFrame::Launch(_)) = run_frame(&mut client).await else {
        panic!("expected the launch");
    };
    drop(client);
    let runs = world.runs.clone().unwrap();
    for _ in 0..200 {
        if !matches!(world.hub.presence(&key), Presence::Connected) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    world.clock.fetch_add(91_000, Ordering::SeqCst);
    runs.tick_once().await;
    drop(process);
    drop(run);
    let mut client = world.dial(None).await.unwrap();
    let mut hello = world.hello(&key);
    hello.credential = adopt.session.clone();
    hello.adopted = Some(3);
    hello.runs = vec![nessa_protocol::sandbox_runner::HelloRun {
        run: LEASE.to_owned(),
        cmd_epoch: 3,
        kind: nessa_protocol::sandbox_runner::RunKind::Turn,
    }];
    send(&mut client, RunnerFrame::Hello(hello)).await;
    let Some(LeaderFrame::Adopt(_)) = next(&mut client).await else {
        panic!("expected the redial adopted");
    };
    send(
        &mut client,
        RunnerFrame::Adopted(Adopted {
            epoch: 3,
            killed: Vec::new(),
        }),
    )
    .await;
    for _ in 0..200 {
        if matches!(world.hub.presence(&key), Presence::Connected) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let Some(LeaderFrame::Stop(stop)) = run_frame(&mut client).await else {
        panic!("expected the owed stop");
    };
    assert_eq!(
        (stop.run.as_str(), stop.grace_ms, stop.kill_ms),
        (LEASE, 0, 0)
    );
    assert_eq!(world.service().account(CHAT, &lease()).await, None);
}

#[tokio::test]
async fn a_lost_runs_end_answers_once_its_sandbox_is_asleep() {
    let world = World::with_runs(
        HubTiming::default(),
        RunTiming {
            tick: Duration::from_millis(20),
            ..RunTiming::default()
        },
    )
    .await;
    let (run, key, mut client) = opened(&world).await;
    let mut process = run.host().start(launch()).unwrap();
    let Some(LeaderFrame::Launch(_)) = run_frame(&mut client).await else {
        panic!("expected the launch");
    };
    drop(client);
    let runs = world.runs.clone().unwrap();
    for _ in 0..200 {
        if !matches!(world.hub.presence(&key), Presence::Connected) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    world.clock.fetch_add(91_000, Ordering::SeqCst);
    runs.tick_once().await;
    assert_eq!(run.end(LeaseEndCause::Lost).await, LeaseRelease::Unanswered);
    assert!(matches!(
        process
            .control
            .cleanup(Duration::from_millis(10), Duration::from_millis(10))
            .await,
        Err(AgentError::CleanupUncertain)
    ));
    let mut accounted = Box::pin(run.accounted());
    assert!(
        tokio::time::timeout(Duration::from_millis(100), &mut accounted)
            .await
            .is_err(),
        "nothing accounts for a lost run while its instance is still served"
    );
    world
        .controller
        .reset(CHAT, person(), world.hub.as_ref())
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), accounted)
        .await
        .expect("a sandbox asleep accounts for the lost run");
    assert_eq!(
        run.end(LeaseEndCause::Lost).await,
        LeaseRelease::Released(nessa_agent_domain::agent_execution::leases::LeaseCleanup::NotHeld)
    );
    assert!(
        !process
            .control
            .cleanup(Duration::from_millis(10), Duration::from_millis(10))
            .await
            .unwrap()
            .forced
    );
}

#[derive(Default)]
struct Shouting {
    served: std::sync::Mutex<Vec<McpChannel>>,
    ended: std::sync::Mutex<Vec<String>>,
}

impl SandboxMcp for Arc<Shouting> {
    fn serve(&self, channel: McpChannel, mut stream: McpStream) -> McpServing {
        let shouting = self.clone();
        Box::pin(async move {
            let server = channel.server.clone();
            shouting.served.lock().unwrap().push(channel);
            let mut buffer = [0u8; 64];
            loop {
                match stream.read(&mut buffer).await {
                    Ok(0) | Err(_) => break,
                    Ok(read) if &buffer[..read] == b"bye" => break,
                    Ok(read) if &buffer[..read] == b"flood" => {
                        let chunk = vec![7u8; 64 * 1024];
                        while stream.write_all(&chunk).await.is_ok() {}
                        break;
                    }
                    Ok(read) => {
                        if stream
                            .write_all(&buffer[..read].to_ascii_uppercase())
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            }
            drop(stream);
            shouting.ended.lock().unwrap().push(server);
        })
    }
}

async fn started(world: &World) -> (Arc<dyn SandboxRun>, HarnessProcess, Client) {
    let (run, _key, mut client) = opened(world).await;
    let process = run.host().start(launch()).unwrap();
    let Some(LeaderFrame::Launch(_)) = run_frame(&mut client).await else {
        panic!("expected the launch");
    };
    send(
        &mut client,
        RunnerFrame::Started(Started {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            uid: 20_000,
        }),
    )
    .await;
    (run, process, client)
}

async fn stand_in_opens(client: &mut Client, channel: &str, server: &str) {
    send(
        client,
        RunnerFrame::McpOpened(McpOpened {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            channel: channel.to_owned(),
            server: server.to_owned(),
        }),
    )
    .await;
}

async fn stand_in_says(client: &mut Client, channel: &str, seq: u64, data: &[u8]) {
    send(
        client,
        RunnerFrame::Output(Output {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            channel: channel.to_owned(),
            seq,
            data: Data(data.to_vec()),
        }),
    )
    .await;
}

async fn channel_frame(client: &mut Client) -> LeaderFrame {
    loop {
        match run_frame(client).await.expect("a frame for the channel") {
            LeaderFrame::Ack(_) => continue,
            frame => return frame,
        }
    }
}

async fn until(what: &str, held: impl Fn() -> bool) {
    for _ in 0..500 {
        if held() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{what}");
}

#[tokio::test]
async fn a_stand_ins_channel_is_served_for_its_chat_and_ends_with_either_side() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let shouting = Arc::new(Shouting::default());
    world.runs.as_ref().unwrap().serve_mcp(
        Arc::new(shouting.clone()),
        std::path::PathBuf::from(nessa_protocol::mcp_stand_in::IMAGE_PATH),
    );
    let (run, _process, mut client) = started(&world).await;

    let host = run.host();
    let relay = host.mcp_relay().expect("a sandbox maps stand-ins");
    let local = ["mcp-relay", "/ns/mcp/relay.sock", "mcptest", "sha256:ab"].map(str::to_owned);
    assert_eq!(
        relay.command(Path::new("/usr/local/bin/nessa"), &local),
        Some((
            "/opt/nessa/bin/nessa-mcp-stand-in".into(),
            vec!["mcptest".to_owned(), "sha256:ab".to_owned()]
        ))
    );
    assert_eq!(
        relay.command(Path::new("/usr/bin/node"), &["server.mjs".to_owned()]),
        None
    );

    stand_in_opens(&mut client, "mcp:0", "mcptest").await;
    stand_in_says(&mut client, "mcp:0", 0, b"ping").await;
    let LeaderFrame::Input(input) = channel_frame(&mut client).await else {
        panic!("expected the server's answer");
    };
    assert_eq!(
        (input.channel.as_str(), input.seq, input.data.0.as_slice()),
        ("mcp:0", 0, b"PING".as_slice())
    );
    assert_eq!(
        *shouting.served.lock().unwrap(),
        [McpChannel {
            conversation: CHAT.to_owned(),
            server: "mcptest".to_owned(),
        }]
    );

    send(
        &mut client,
        RunnerFrame::OutputClosed(OutputClosed {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            channel: "mcp:0".to_owned(),
        }),
    )
    .await;
    until("the stand-in's leaving ended its session", || {
        *shouting.ended.lock().unwrap() == ["mcptest"]
    })
    .await;

    stand_in_opens(&mut client, "mcp:1", "issues").await;
    stand_in_says(&mut client, "mcp:1", 0, b"bye").await;
    let LeaderFrame::InputClosed(closed) = channel_frame(&mut client).await else {
        panic!("expected the session's end to close the channel");
    };
    assert_eq!(closed.channel, "mcp:1");

    stand_in_says(&mut client, "mcp:7", 0, b"lost").await;
    let LeaderFrame::InputClosed(closed) = channel_frame(&mut client).await else {
        panic!("expected a close for the channel nobody holds");
    };
    assert_eq!(closed.channel, "mcp:7");

    stand_in_opens(&mut client, "mcp:2", "background").await;
    stand_in_says(&mut client, "mcp:2", 0, b"ping").await;
    let LeaderFrame::Input(_) = channel_frame(&mut client).await else {
        panic!("expected the third session's answer");
    };
    send(
        &mut client,
        RunnerFrame::Exited(Exited {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            cleanup: Cleanup {
                confirmed: true,
                forced: false,
            },
            workspace_changed: false,
        }),
    )
    .await;
    until("the run's end ended its last session", || {
        *shouting.ended.lock().unwrap() == ["mcptest", "issues", "background"]
    })
    .await;
}

#[tokio::test]
async fn a_writer_waiting_for_room_ends_when_its_stand_in_leaves() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let shouting = Arc::new(Shouting::default());
    world.runs.as_ref().unwrap().serve_mcp(
        Arc::new(shouting.clone()),
        std::path::PathBuf::from(nessa_protocol::mcp_stand_in::IMAGE_PATH),
    );
    let (_run, _process, mut client) = started(&world).await;
    stand_in_opens(&mut client, "mcp:0", "mcptest").await;
    stand_in_says(&mut client, "mcp:0", 0, b"flood").await;
    let mut held = 0u64;
    while held < nessa_sandbox::domain::runs::MAX_UNACKED_INPUT_BYTES - 64 * 1024 {
        if let LeaderFrame::Input(input) = channel_frame(&mut client).await {
            held += input.data.0.len() as u64;
        }
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(shouting.ended.lock().unwrap().is_empty());
    send(
        &mut client,
        RunnerFrame::OutputClosed(OutputClosed {
            run: LEASE.to_owned(),
            cmd_epoch: 3,
            channel: "mcp:0".to_owned(),
        }),
    )
    .await;
    until("the waiting writer ended with its stand-in", || {
        *shouting.ended.lock().unwrap() == ["mcptest"]
    })
    .await;
}

#[tokio::test]
async fn a_gateway_that_serves_no_mcp_maps_no_stand_in_and_closes_what_opens() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let (run, _process, mut client) = started(&world).await;
    let local = ["mcp-relay", "/ns/mcp/relay.sock", "mcptest", "sha256:ab"].map(str::to_owned);
    assert_eq!(
        run.host()
            .mcp_relay()
            .and_then(|relay| relay.command(Path::new("/usr/local/bin/nessa"), &local)),
        None
    );
    stand_in_opens(&mut client, "mcp:0", "mcptest").await;
    let LeaderFrame::InputClosed(closed) = channel_frame(&mut client).await else {
        panic!("expected the channel closed");
    };
    assert_eq!(closed.channel, "mcp:0");
}

#[tokio::test]
async fn spec_devrun_010_a_reset_is_told_in_the_run_of_the_request_that_asked_for_it() {
    let world = World::with_runs(HubTiming::default(), RunTiming::default()).await;
    let (run, _key, _client) = opened(&world).await;
    run.end(LeaseEndCause::Closed).await;
    let told = told_lines_in(async {
        world
            .service()
            .reset(CHAT, "user:ana")
            .await
            .unwrap()
            .unwrap();
    })
    .await;
    assert_eq!(
        told,
        [
            format!("sandbox.reset conversation={CHAT} machine=1"),
            format!("sandbox.machine_destroyed conversation={CHAT} machine=1 cause=reset"),
        ]
    );
}

#[tokio::test]
async fn spec_devrun_010_an_idle_sandbox_that_could_not_be_saved_is_told_in_a_run_of_its_own() {
    let process = Told::of_process();
    let world = World::with_runs(
        HubTiming::default(),
        RunTiming {
            idle_sleep: Duration::ZERO,
            ..RunTiming::default()
        },
    )
    .await;
    let (run, _key, mut client) = opened(&world).await;
    run.end(LeaseEndCause::Closed).await;
    world.runs.clone().unwrap().tick_once().await;
    let asked = loop {
        match run_frame(&mut client).await {
            Some(LeaderFrame::Snapshot(asked)) => break asked,
            Some(_) => continue,
            None => panic!("the runner was never asked to save"),
        }
    };
    send(
        &mut client,
        RunnerFrame::SnapshotFailed(SnapshotFailed {
            request: asked.request,
            cmd_epoch: asked.cmd_epoch,
            reason: SnapshotFailure::UploadFailed,
        }),
    )
    .await;
    let failed = format!("sandbox.sleep_failed conversation={CHAT} cause=runner");
    for _ in 0..200 {
        if !process.works("sandbox.sleep_failed").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        process.works("sandbox.sleep_failed"),
        [("sandbox_sleep", failed)]
    );
}
