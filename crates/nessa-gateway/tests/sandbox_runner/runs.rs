use std::{collections::BTreeMap, ffi::OsString, path::Path};

use nessa_conversation::application::{
    LeaseRelease, OrgSandboxes, SandboxOpen, SandboxPhase, SandboxResetError, SandboxRun,
};
use nessa_protocol::{
    lease::Data,
    sandbox_runner::{Adopted, Cleanup, EgressConnection, Exited, Output, Started, ACP_CHANNEL},
};
use nessa_sdk::{
    application::agent_execution::{agents::AgentError, providers::HarnessLaunch},
    domain::agent_execution::leases::{LeaseEndCause, LeaseId, LeaseRefusal},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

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
        environment: BTreeMap::from([(
            OsString::from("ANTHROPIC_MODEL"),
            OsString::from("claude-sonnet"),
        )]),
    }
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
        nessa_agent_launch::spec::launch_spec(nessa_agent_launch::spec::LaunchAgent::Claude)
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
    assert_eq!(cleanup.await.unwrap().unwrap().forced, false);
    assert_eq!(
        run.end(LeaseEndCause::Idle).await,
        LeaseRelease::Released(
            nessa_sdk::domain::agent_execution::leases::LeaseCleanup::Confirmed { forced: false }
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
