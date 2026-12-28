use super::McpServerInspector;
use crate::mcp_servers::infrastructure::settings_test_support::ManualClock;
use crate::mcp_servers::infrastructure::LaunchSettings;
use nessa_agent_domain::mcp_apps::{UiCsp, UiPermissions};
use nessa_agent_ports::clock::RuntimeClock;
use nessa_mcp_client::McpServers;
use nessa_mcp_servers::application::{
    InspectBounds, InspectCut, InspectFailure, InspectStop, InspectedUi, LaunchBegun,
    ServerInspector, ServerProblem,
};
use nessa_mcp_servers::domain::{ConfiguredMcpServer, StdioServer, StoredMcpServer};
use std::{collections::BTreeMap, sync::Arc, time::Duration};

const BOUNDS: InspectBounds = InspectBounds {
    deadline: Duration::from_secs(30),
    max_tool_pages: 3,
    max_ui_reads: 2,
};

fn fixture(args: &[&str]) -> StoredMcpServer {
    let mut arguments = vec![format!(
        "{}/../nessa-mcp-client/tests/mcp/fixtures/server.py",
        env!("CARGO_MANIFEST_DIR")
    )];
    arguments.extend(args.iter().map(|arg| (*arg).to_owned()));
    StoredMcpServer::Stdio(
        ConfiguredMcpServer::new(
            StdioServer::new("fixture", "/usr/bin/python3", arguments),
            false,
            [],
        )
        .unwrap(),
    )
}

fn unstopped() -> InspectStop {
    InspectStop::new(tokio::sync::watch::channel(false).1)
}

fn stop() -> (tokio::sync::watch::Sender<bool>, InspectStop) {
    let (give, given) = tokio::sync::watch::channel(false);
    (give, InspectStop::new(given))
}

async fn written(file: &std::path::Path) {
    let started = std::time::Instant::now();
    while !file.exists() {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{} never written",
            file.display()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn inspector(clock: Arc<dyn nessa_agent_ports::clock::Clock>) -> McpServerInspector {
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let launches = LaunchSettings::new(&[], false, std::env::temp_dir(), BTreeMap::new());
    McpServerInspector::new(Arc::new(servers), launches, clock)
}

fn alive(pid: i64) -> bool {
    // SAFETY: signal 0 only asks whether the process exists.
    if unsafe { libc::kill(pid as libc::pid_t, 0) } != 0 {
        return false;
    }
    let state = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&state.stdout);
    !state.trim().is_empty() && !state.trim_start().starts_with('Z')
}

async fn gone(pid: i64) {
    let started = std::time::Instant::now();
    while alive(pid) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{pid} still running"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn pid_in(file: &std::path::Path) -> i64 {
    let started = std::time::Instant::now();
    loop {
        if let Some(pid) = std::fs::read_to_string(file)
            .ok()
            .and_then(|text| text.parse().ok())
        {
            return pid;
        }
        assert!(started.elapsed() < Duration::from_secs(5), "no pid written");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn an_inspection_lists_hints_and_apps_then_stops_the_server() {
    let directory = tempfile::tempdir().unwrap();
    let pid_file = directory.path().join("pid");
    let server = fixture(&["--apps", "2", "--pid-file", pid_file.to_str().unwrap()]);
    let inspection = inspector(Arc::new(RuntimeClock::new()))
        .inspect(&server, BOUNDS, unstopped(), LaunchBegun::default())
        .await
        .unwrap();
    assert_eq!(inspection.cut, None);
    let names: Vec<_> = inspection
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(names, ["app_0", "app_1"]);
    assert_eq!(inspection.tools[0].read_only_hint, None);
    assert_eq!(inspection.tools[0].destructive_hint, Some(false));
    assert_eq!(
        inspection.tools[1].ui,
        Some(InspectedUi {
            uri: "ui://fixture/app-1.html".into(),
            csp: UiCsp::new(
                vec!["https://api.example.com".into()],
                vec![],
                vec![],
                vec![]
            )
            .unwrap(),
            permissions: UiPermissions {
                camera: true,
                ..UiPermissions::default()
            },
        })
    );
    assert!(!alive(pid_in(&pid_file).await));
}

#[tokio::test]
async fn i1_a_missing_command_fails_to_start() {
    let fixture = fixture(&[]);
    let server = StoredMcpServer::Stdio(
        ConfiguredMcpServer::new(
            StdioServer::new(
                "fixture",
                "/nonexistent/mcp-server",
                fixture.stdio().unwrap().server().args().to_vec(),
            ),
            false,
            [],
        )
        .unwrap(),
    );
    assert_eq!(
        inspector(Arc::new(RuntimeClock::new()))
            .inspect(&server, BOUNDS, unstopped(), LaunchBegun::default())
            .await,
        Err(InspectFailure::StartFailed)
    );
}

#[tokio::test]
async fn an_inspection_once_the_servers_stop_is_refused_as_stopping_and_starts_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let pid_file = directory.path().join("pid");
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let launches = LaunchSettings::new(&[], false, std::env::temp_dir(), BTreeMap::new());
    let inspector = McpServerInspector::new(
        Arc::new(servers.clone()),
        launches,
        Arc::new(RuntimeClock::new()),
    );
    servers.stop().await;
    let failure = inspector
        .inspect(
            &fixture(&["--pid-file", pid_file.to_str().unwrap()]),
            BOUNDS,
            unstopped(),
            LaunchBegun::default(),
        )
        .await
        .unwrap_err();
    assert_eq!(failure, InspectFailure::Stopping);
    assert!(!failure.started());
    assert!(!pid_file.exists(), "a server was launched");
}

#[tokio::test]
async fn i2_a_server_that_never_initializes_times_out_and_its_group_is_killed() {
    let directory = tempfile::tempdir().unwrap();
    let pid_file = directory.path().join("pid");
    let child_pid_file = directory.path().join("child");
    let server = fixture(&[
        "--silent",
        "--child",
        "--pid-file",
        pid_file.to_str().unwrap(),
        "--child-pid-file",
        child_pid_file.to_str().unwrap(),
    ]);
    let clock = Arc::new(ManualClock::default());
    let inspector = inspector(clock.clone());
    let inspecting = tokio::spawn(async move {
        inspector
            .inspect(&server, BOUNDS, unstopped(), LaunchBegun::default())
            .await
    });
    let pid = pid_in(&pid_file).await;
    let child = pid_in(&child_pid_file).await;
    assert!(alive(pid) && alive(child));
    clock.advance(BOUNDS.deadline - Duration::from_millis(1));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!inspecting.is_finished());
    clock.advance(Duration::from_millis(1));
    let answered = tokio::time::timeout(Duration::from_secs(5), inspecting)
        .await
        .expect("timed out at the injected deadline");
    assert_eq!(answered.unwrap(), Err(InspectFailure::TimedOut));
    gone(pid).await;
    gone(child).await;
}

#[tokio::test]
async fn a_server_that_hangs_after_initialize_is_killed_at_the_deadline() {
    let directory = tempfile::tempdir().unwrap();
    let pid_file = directory.path().join("pid");
    let child_pid_file = directory.path().join("child");
    let listed_file = directory.path().join("listed");
    let server = fixture(&[
        "--silent-on-list",
        "--ignore-eof",
        "--child",
        "--pid-file",
        pid_file.to_str().unwrap(),
        "--child-pid-file",
        child_pid_file.to_str().unwrap(),
        "--listed-file",
        listed_file.to_str().unwrap(),
    ]);
    let clock = Arc::new(ManualClock::default());
    let inspector = inspector(clock.clone());
    let inspecting = tokio::spawn(async move {
        inspector
            .inspect(&server, BOUNDS, unstopped(), LaunchBegun::default())
            .await
    });
    let pid = pid_in(&pid_file).await;
    let child = pid_in(&child_pid_file).await;
    let started = std::time::Instant::now();
    while !listed_file.exists() {
        assert!(started.elapsed() < Duration::from_secs(5), "never listed");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!inspecting.is_finished());
    clock.advance(BOUNDS.deadline);
    let at_deadline = std::time::Instant::now();
    let answered = tokio::time::timeout(Duration::from_secs(5), inspecting)
        .await
        .expect("answered after the deadline");
    assert_eq!(answered.unwrap(), Err(InspectFailure::TimedOut));
    let margin = at_deadline.elapsed();
    assert!(margin < Duration::from_millis(1000), "{margin:?}");
    gone(pid).await;
    gone(child).await;
}

#[tokio::test]
async fn i3_a_server_that_exits_mid_list_is_gone() {
    assert_eq!(
        inspector(Arc::new(RuntimeClock::new()))
            .inspect(
                &fixture(&["--exit-on-list"]),
                BOUNDS,
                unstopped(),
                LaunchBegun::default()
            )
            .await,
        Err(InspectFailure::Gone)
    );
}

#[tokio::test]
async fn i4_tools_or_apps_past_their_caps_are_cut_and_named() {
    let inspector = inspector(Arc::new(RuntimeClock::new()));
    let pages = inspector
        .inspect(
            &fixture(&["--pages", "4"]),
            BOUNDS,
            unstopped(),
            LaunchBegun::default(),
        )
        .await
        .unwrap();
    let names: Vec<_> = pages.tools.iter().map(|tool| tool.name.as_str()).collect();
    assert_eq!(names, ["page_0", "page_1", "page_2"]);
    assert_eq!(pages.tools[0].read_only_hint, Some(true));
    assert_eq!(pages.cut, Some(InspectCut::Tools));
    let all_pages = inspector
        .inspect(
            &fixture(&["--pages", "3"]),
            BOUNDS,
            unstopped(),
            LaunchBegun::default(),
        )
        .await
        .unwrap();
    assert_eq!((all_pages.tools.len(), all_pages.cut), (3, None));
    let apps = inspector
        .inspect(
            &fixture(&["--apps", "3"]),
            BOUNDS,
            unstopped(),
            LaunchBegun::default(),
        )
        .await
        .unwrap();
    let read: Vec<_> = apps.tools.iter().map(|tool| tool.ui.is_some()).collect();
    assert_eq!(read, [true, true, false]);
    assert_eq!(apps.cut, Some(InspectCut::Ui));
}

#[tokio::test]
async fn a_stop_mid_read_cuts_the_inspection_and_kills_its_group() {
    for while_reading in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let pid_file = directory.path().join("pid");
        let child_pid_file = directory.path().join("child");
        let listed_file = directory.path().join("listed");
        let server = fixture(&[
            if while_reading {
                "--silent-on-list"
            } else {
                "--silent"
            },
            "--ignore-eof",
            "--child",
            "--pid-file",
            pid_file.to_str().unwrap(),
            "--child-pid-file",
            child_pid_file.to_str().unwrap(),
            "--listed-file",
            listed_file.to_str().unwrap(),
        ]);
        let inspector = inspector(Arc::new(ManualClock::default()));
        let (give, stop) = stop();
        let inspecting = tokio::spawn(async move {
            inspector
                .inspect(&server, BOUNDS, stop, LaunchBegun::default())
                .await
        });
        let pid = pid_in(&pid_file).await;
        let child = pid_in(&child_pid_file).await;
        if while_reading {
            written(&listed_file).await;
        }
        assert!(!inspecting.is_finished());
        give.send_replace(true);
        let stopped = std::time::Instant::now();
        let answered = tokio::time::timeout(Duration::from_secs(5), inspecting)
            .await
            .expect("answered once stopped")
            .unwrap();
        assert!(
            stopped.elapsed() < Duration::from_millis(1000),
            "{while_reading}: {:?}",
            stopped.elapsed()
        );
        let inspection = answered.unwrap();
        assert_eq!(
            inspection.cut,
            Some(InspectCut::Stopping),
            "{while_reading}"
        );
        assert!(inspection.tools.is_empty());
        gone(pid).await;
        gone(child).await;
    }
}

#[tokio::test]
async fn a_stop_given_before_the_launch_starts_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let pid_file = directory.path().join("pid");
    let (give, stop) = stop();
    give.send_replace(true);
    let begun = LaunchBegun::default();
    let failure = inspector(Arc::new(RuntimeClock::new()))
        .inspect(
            &fixture(&["--pid-file", pid_file.to_str().unwrap()]),
            BOUNDS,
            stop,
            begun.clone(),
        )
        .await
        .unwrap_err();
    assert_eq!(failure, InspectFailure::Stopping);
    assert!(!failure.started());
    assert!(!begun.marked());
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!pid_file.exists(), "a server was launched");
}

#[tokio::test]
async fn the_close_ends_at_the_deadline_or_the_stop() {
    for by_stop in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let pid_file = directory.path().join("pid");
        let closed_file = directory.path().join("closed");
        let server = fixture(&[
            "--ignore-eof",
            "--pid-file",
            pid_file.to_str().unwrap(),
            "--closed-file",
            closed_file.to_str().unwrap(),
        ]);
        let clock = Arc::new(ManualClock::default());
        let inspector = inspector(clock.clone());
        let (give, stop) = stop();
        let inspecting = tokio::spawn(async move {
            inspector
                .inspect(&server, BOUNDS, stop, LaunchBegun::default())
                .await
        });
        let pid = pid_in(&pid_file).await;
        written(&closed_file).await;
        assert!(!inspecting.is_finished());
        if by_stop {
            give.send_replace(true);
        } else {
            clock.advance(BOUNDS.deadline);
        }
        let ended = std::time::Instant::now();
        let answered = tokio::time::timeout(Duration::from_secs(5), inspecting)
            .await
            .expect("answered")
            .unwrap();
        assert!(
            ended.elapsed() < Duration::from_millis(1000),
            "{by_stop}: {:?}",
            ended.elapsed()
        );
        let inspection = answered.unwrap();
        assert_eq!(inspection.cut, None, "{by_stop}");
        assert!(!inspection.tools.is_empty(), "{by_stop}");
        gone(pid).await;
    }
}

#[tokio::test]
async fn i_invalid_a_stored_server_that_breaks_a_rule_is_invalid_and_not_started() {
    let directory = tempfile::tempdir().unwrap();
    let pid_file = directory.path().join("pid");
    let fixture = fixture(&["--pid-file", pid_file.to_str().unwrap()]);
    let server = StoredMcpServer::Stdio(
        ConfiguredMcpServer::new(
            fixture.stdio().unwrap().server().clone(),
            false,
            [("1BAD".to_owned(), "value".to_owned())],
        )
        .unwrap(),
    );
    let failure = inspector(Arc::new(RuntimeClock::new()))
        .inspect(&server, BOUNDS, unstopped(), LaunchBegun::default())
        .await
        .unwrap_err();
    assert_eq!(
        failure,
        InspectFailure::Invalid(ServerProblem::EnvironmentName {
            server: "fixture".into(),
            name: "1BAD".into(),
        })
    );
    assert!(!failure.started());
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!pid_file.exists(), "a server was launched");
}

struct StopOnRead(std::sync::Mutex<Option<tokio::sync::watch::Sender<bool>>>);
impl nessa_agent_ports::clock::Clock for StopOnRead {
    fn now(&self) -> nessa_agent_ports::clock::ClockInstant {
        if let Some(give) = self.0.lock().unwrap().take() {
            give.send_replace(true);
        }
        nessa_agent_ports::clock::ClockInstant::from_origin(Duration::ZERO)
    }
    fn unix_ms_at(&self, _: nessa_agent_ports::clock::ClockInstant) -> u64 {
        0
    }
    fn sleep_until(
        &self,
        _: nessa_agent_ports::clock::ClockInstant,
    ) -> nessa_agent_ports::clock::ClockSleep {
        Box::pin(std::future::pending())
    }
}

#[tokio::test]
async fn a_stop_landing_as_the_opening_begins_never_cuts_a_server_never_started() {
    let fixture = fixture(&[]);
    let server = StoredMcpServer::Stdio(
        ConfiguredMcpServer::new(
            fixture.stdio().unwrap().server().clone(),
            false,
            [("1BAD".to_owned(), "value".to_owned())],
        )
        .unwrap(),
    );
    for _ in 0..64 {
        let (give, stop) = stop();
        let inspector = inspector(Arc::new(StopOnRead(std::sync::Mutex::new(Some(give)))));
        assert!(matches!(
            inspector
                .inspect(&server, BOUNDS, stop, LaunchBegun::default())
                .await,
            Err(InspectFailure::Invalid(_))
        ));
    }
}
