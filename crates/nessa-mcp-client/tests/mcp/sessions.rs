//! Sessions ("A session" table): opening, closing, stopping, sessions apart
//! from each other, revoking a grant's, and the view's lookup of a
//! conversation's own.
use super::fixture::{launch, Behaviour, FixtureLauncher, CHART};
use super::{conversation, servers, session, Harness};
use crate::{
    McpError, McpServerLaunch, McpServers, INITIALIZE_TIMEOUT, MAX_TOOLS, MAX_TOOL_PAGES,
    MCP_SESSION_VARIABLE,
};
use nessa_agent_domain::agent_execution::tools::McpTool;
use nessa_agent_domain::mcp_apps::UiResourceUri;
use nessa_agent_ports::agent_execution::mcp_servers::{
    McpServerProblem, StdioMcpServer, MAX_MCP_SERVERS,
};
use nessa_agent_ports::clock::manual::ManualClock;
use serde_json::json;
use std::{ffi::OsString, sync::Arc, time::Duration};

fn silent(method: &'static str) -> Behaviour {
    let mut behaviour = Behaviour::default();
    behaviour.silent.insert(method);
    behaviour
}

async fn eventually(what: &str, done: impl Fn() -> bool) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !done() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{what}"));
}

#[tokio::test]
async fn an_initialize_with_no_answer_times_out_and_the_process_is_stopped() {
    let (servers, launcher, clock) = servers(silent("initialize"));
    let open = servers.open("fixture", super::owner());
    let timed_out = clock.passing(|wait| wait.limit() == INITIALIZE_TIMEOUT, open);
    assert!(matches!(timed_out.await, Err(McpError::Timeout)));
    launcher.server(0).stopped().await;
}

#[tokio::test]
async fn a_server_that_cannot_launch_or_exits_while_opening_fails_the_opening() {
    let (servers, launcher, _) = servers(Behaviour::default());
    *launcher.refuse.lock().unwrap() = Some(McpError::Start("not found".into()));
    assert!(matches!(
        servers.open("fixture", super::owner()).await,
        Err(McpError::Start(reason)) if reason == "not found"
    ));
    *launcher.refuse.lock().unwrap() = None;
    let (servers, launcher, _) = super::servers(silent("initialize"));
    let open =
        tokio::spawn(async move { servers.open("fixture", super::owner()).await.map(|_| ()) });
    eventually("launched", || launcher.launches() == 1).await;
    launcher.server(0).arrived("initialize", 1).await;
    launcher.server(0).exit();
    assert_eq!(open.await.unwrap(), Err(McpError::ServerGone));
}

#[tokio::test]
async fn something_on_stdout_that_is_not_an_answer_is_a_handshake_failure() {
    let (servers, launcher, _) = servers(silent("initialize"));
    let open =
        tokio::spawn(async move { servers.open("fixture", super::owner()).await.map(|_| ()) });
    eventually("launched", || launcher.launches() == 1).await;
    launcher.server(0).arrived("initialize", 1).await;
    launcher
        .server(0)
        .send_raw(b"Starting server v1.2...\n".to_vec());
    assert!(matches!(open.await.unwrap(), Err(McpError::Handshake(_))));
}

#[tokio::test]
async fn each_opening_is_a_server_process_and_a_session_of_its_own() {
    let (servers, launcher, _) = servers(Behaviour::default());
    let first = servers.open("fixture", super::owner()).await.unwrap();
    let second = servers.open("fixture", super::owner()).await.unwrap();
    assert_eq!(launcher.launches(), 2);
    assert_eq!((first.server(), second.server()), ("fixture", "fixture"));
    for index in 0..2 {
        assert_eq!(launcher.server(index).with_method("initialize").len(), 1);
    }
    launcher.server(0).exit();
    assert!(first.list_tools().await.is_err());
    assert_eq!(second.list_tools().await.unwrap().len(), 2);
}

/// The stateful fixture: a handle the agent's call got back resolves in a
/// later read on the same session — the agent and its app share one upstream
/// session — and not in another conversation's.
#[tokio::test]
async fn a_handle_from_the_agents_call_resolves_in_the_same_sessions_later_read_only() {
    let (servers, _, _) = servers(Behaviour::default());
    let session = servers.open("fixture", super::owner()).await.unwrap();
    let other = servers.open("fixture", super::owner()).await.unwrap();
    session.list_tools().await.unwrap();
    let mut agent = Harness::attach(session.clone());
    agent
        .send(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "remember" } }))
        .await;
    let handle = agent.next().await.unwrap()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let uri = UiResourceUri::new(format!("ui://fixture/handle/{handle}")).unwrap();
    let app = session.read_ui_resource(&uri).await.unwrap();
    assert_eq!(app.html(), format!("<p>{handle}</p>"));
    assert!(matches!(
        other.read_ui_resource(&uri).await,
        Err(McpError::Remote { code: -32002, .. })
    ));
}

#[tokio::test]
async fn a_session_ends_with_its_stand_in_and_closes_its_server() {
    let (session, _, launcher, _) = session(silent("resources/read")).await;
    let waiting = tokio::spawn({
        let session = session.clone();
        async move {
            let uri = UiResourceUri::new("ui://fixture/chart.html").unwrap();
            session.read_ui_resource(&uri).await
        }
    });
    launcher.server(0).arrived("resources/read", 1).await;
    let harness = Harness::attach(session.clone());
    drop(harness);
    launcher.server(0).stopped().await;
    assert_eq!(waiting.await.unwrap(), Err(McpError::Closed));
    assert_eq!(session.list_tools().await, Err(McpError::Closed));
}

#[tokio::test]
async fn closing_a_session_ends_what_waits_on_it() {
    let (session, _, launcher, _) = session(silent("resources/read")).await;
    let waiting = tokio::spawn({
        let session = session.clone();
        async move {
            let uri = UiResourceUri::new("ui://fixture/chart.html").unwrap();
            session.read_ui_resource(&uri).await
        }
    });
    launcher.server(0).arrived("resources/read", 1).await;
    session.close().await;
    assert_eq!(waiting.await.unwrap(), Err(McpError::Closed));
    launcher.server(0).stopped().await;
}

#[tokio::test]
async fn stopping_closes_every_session_and_refuses_later_ones() {
    let (servers, launcher, _) = servers(silent("resources/read"));
    let first = servers.open("fixture", super::owner()).await.unwrap();
    let second = servers.open("fixture", super::owner()).await.unwrap();
    let mut harness = Harness::attach(second);
    let waiting = tokio::spawn({
        let first = first.clone();
        async move {
            let uri = UiResourceUri::new("ui://fixture/chart.html").unwrap();
            first.read_ui_resource(&uri).await
        }
    });
    launcher.server(0).arrived("resources/read", 1).await;
    servers.stop().await;
    assert_eq!(waiting.await.unwrap(), Err(McpError::Stopped));
    assert_eq!(harness.next().await, None);
    launcher.server(0).stopped().await;
    launcher.server(1).stopped().await;
    assert!(matches!(
        servers.open("fixture", super::owner()).await,
        Err(McpError::Stopped)
    ));
    assert_eq!(launcher.launches(), 2);
}

#[tokio::test]
async fn stopping_while_a_session_opens_fails_that_opening() {
    let (servers, launcher, _) = servers(silent("initialize"));
    let open = tokio::spawn({
        let servers = servers.clone();
        async move { servers.open("fixture", super::owner()).await.map(|_| ()) }
    });
    eventually("launched", || launcher.launches() == 1).await;
    launcher.server(0).arrived("initialize", 1).await;
    servers.stop().await;
    assert_eq!(open.await.unwrap(), Err(McpError::Stopped));
    launcher.server(0).stopped().await;
}

#[test]
fn an_invalid_or_repeated_configuration_is_refused() {
    let clock = Arc::new(ManualClock::default());
    let launcher = FixtureLauncher::new(Behaviour::default());
    let repeated = vec![launch("same"), launch("same")];
    assert!(matches!(
        McpServers::with_launcher(repeated, clock.clone(), launcher.clone()),
        Err(McpError::InvalidConfiguration(McpServerProblem::DuplicateName { server }))
            if server == "same"
    ));
    assert!(matches!(
        McpServers::with_launcher(vec![launch("a__b")], clock.clone(), launcher.clone()),
        Err(McpError::InvalidConfiguration(McpServerProblem::Name { server }))
            if server == "a__b"
    ));
    let servers = McpServers::with_launcher(vec![launch("one")], clock, launcher).unwrap();
    let names: Vec<_> = servers
        .configured()
        .into_iter()
        .map(|launch| launch.server.name)
        .collect();
    assert_eq!(names, ["one"]);
}

/// A harness names a tool `mcp__<server>__<tool>`: a server name that starts
/// or ends with `_` runs into a separator (`a_` and `a` would both fit
/// `mcp__a___c`), so it is refused as `__` inside one is; `_` within is a
/// name.
#[test]
fn a_server_name_may_not_start_or_end_with_an_underscore() {
    for name in ["_a", "a_", "_", "a__b"] {
        assert_eq!(
            launch(name).problem(),
            Some(McpServerProblem::Name {
                server: name.into()
            }),
            "{name}"
        );
    }
    for name in ["a_b", "a-", "-a", "a"] {
        assert_eq!(launch(name).problem(), None, "{name}");
    }
}

/// #391 PR 2 round 2, item 5: every problem about one server names that
/// server — in the value and in what it prints — so an entry added to the
/// configuration by hand is named when it is refused, at startup and on the
/// wire.
#[test]
fn every_problem_about_one_server_names_it() {
    let with = |change: fn(&mut McpServerLaunch)| {
        let mut launch = launch("hand-added");
        change(&mut launch);
        launch.problem().expect("refused")
    };
    let server = || "hand-added".to_owned();
    for (problem, expected) in [
        (
            with(|launch| launch.server.command = "relative".into()),
            McpServerProblem::Command { server: server() },
        ),
        (
            with(|launch| launch.server.args = vec!["a\0b".into()]),
            McpServerProblem::Arguments { server: server() },
        ),
        (
            with(|launch| {
                launch.environment.insert("1A".into(), "v".into());
            }),
            McpServerProblem::EnvironmentName {
                server: server(),
                name: "1A".into(),
            },
        ),
        (
            with(|launch| {
                launch.environment.insert("KEY".into(), "a\0b".into());
            }),
            McpServerProblem::EnvironmentValue {
                server: server(),
                name: "KEY".into(),
            },
        ),
    ] {
        assert_eq!(problem, expected);
        assert!(problem.to_string().contains("\"hand-added\""), "{problem}");
    }
    let named = launch("hand_").problem().unwrap();
    assert!(named.to_string().contains("\"hand_\""), "{named}");
}

fn configured(servers: &McpServers) -> Vec<String> {
    servers
        .configured()
        .into_iter()
        .map(|launch| launch.server.name)
        .collect()
}

/// #391 S11–S13: a replaced set is what the next opening reads. A session
/// already open — a running harness's — is untouched; a server removed is not
/// configured for a new opening, and one added back is.
#[tokio::test]
async fn a_replaced_set_is_read_by_the_next_opening_and_leaves_open_sessions_alone() {
    let (servers, launcher, _) = servers(Behaviour::default());
    let open = servers.open("fixture", super::owner()).await.unwrap();
    servers.replace(vec![launch("other")]).unwrap();
    assert_eq!(configured(&servers), ["other"]);
    assert!(matches!(
        servers.open("fixture", super::owner()).await,
        Err(McpError::NotConfigured)
    ));
    servers.open("other", super::owner()).await.unwrap();
    assert!(open.list_tools().await.is_ok());
    assert_eq!(launcher.launches(), 2);
    servers
        .replace(vec![launch("fixture"), launch("other")])
        .unwrap();
    assert_eq!(configured(&servers), ["fixture", "other"]);
    servers.open("fixture", super::owner()).await.unwrap();
}

/// #391 S14: once the servers are stopping, a replacement is refused as
/// stopped, the set is kept, and nothing is launched.
#[tokio::test]
async fn a_replacement_once_stopping_is_refused_and_launches_nothing() {
    let (servers, launcher, _) = servers(Behaviour::default());
    servers.stop().await;
    assert_eq!(
        servers.replace(vec![launch("other")]),
        Err(McpError::Stopped)
    );
    assert_eq!(configured(&servers), ["fixture"]);
    assert_eq!(launcher.launches(), 0);
}

/// #391 S14, the ordering, with the real `stop`: a replacement and a stop
/// contend for the live lock — both made to wait on it, the replacement
/// first — and whichever takes it first, the replacement's answer agrees
/// with the set: it landed, before the stop looked, and the set is the new
/// one; or it saw the stop, was refused, and the set is kept. Once the stop
/// has run, a replacement is refused. Real time, generously, for a
/// replacement or a stop that does not wait to show that it did not.
#[test]
fn a_replacement_contending_with_the_real_stop_agrees_with_the_set() {
    for _ in 0..20 {
        let (servers, launcher, _) = servers(Behaviour::default());
        let live = servers.inner.live.lock().unwrap();
        let replacing = std::thread::spawn({
            let servers = servers.clone();
            move || servers.replace(vec![launch("other")])
        });
        std::thread::sleep(Duration::from_millis(20));
        assert!(!replacing.is_finished(), "the replacement did not wait");
        let stopping = std::thread::spawn({
            let servers = servers.clone();
            move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap()
                    .block_on(servers.stop())
            }
        });
        std::thread::sleep(Duration::from_millis(20));
        assert!(!stopping.is_finished(), "the stop did not wait");
        drop(live);
        let answer = replacing.join().unwrap();
        stopping.join().unwrap();
        match answer {
            Ok(()) => assert_eq!(configured(&servers), ["other"]),
            Err(error) => {
                assert_eq!(error, McpError::Stopped);
                assert_eq!(configured(&servers), ["fixture"]);
            }
        }
        assert_eq!(
            servers.replace(vec![launch("later")]),
            Err(McpError::Stopped)
        );
        assert_eq!(launcher.launches(), 0);
    }
}

#[test]
fn an_invalid_replacement_is_refused_and_keeps_the_set() {
    let (servers, _, _) = servers(Behaviour::default());
    assert_eq!(
        servers.replace(vec![launch("same"), launch("same")]),
        Err(McpError::InvalidConfiguration(
            McpServerProblem::DuplicateName {
                server: "same".into()
            }
        ))
    );
    assert_eq!(configured(&servers), ["fixture"]);
}

/// `launch(name)` with `environment`.
fn with_environment(name: &str, environment: &[(&str, &[u8])]) -> McpServerLaunch {
    use std::os::unix::ffi::OsStringExt;
    McpServerLaunch {
        environment: environment
            .iter()
            .map(|(key, value)| (OsString::from(*key), OsString::from_vec(value.to_vec())))
            .collect(),
        ..launch(name)
    }
}

/// One owner of the set's rules: at most [`MAX_MCP_SERVERS`], names of
/// their own, and what each process may be given in its environment.
#[test]
fn the_sets_count_and_each_servers_environment_are_checked_by_one_owner() {
    let problem = |launches: &[McpServerLaunch]| McpServerLaunch::problem_in(launches);
    let many = |count: usize| -> Vec<McpServerLaunch> {
        (0..count)
            .map(|index| launch(&format!("s{index}")))
            .collect()
    };
    assert_eq!(MAX_MCP_SERVERS, 16);
    assert_eq!(problem(&many(MAX_MCP_SERVERS)), None);
    assert_eq!(
        problem(&many(MAX_MCP_SERVERS + 1)),
        Some(McpServerProblem::TooMany)
    );
    let clock = Arc::new(ManualClock::default());
    let launcher = FixtureLauncher::new(Behaviour::default());
    assert!(matches!(
        McpServers::with_launcher(many(MAX_MCP_SERVERS + 1), clock, launcher),
        Err(McpError::InvalidConfiguration(McpServerProblem::TooMany))
    ));
    for name in ["PATH", "_X", "A1", &"N".repeat(256)] {
        assert_eq!(
            with_environment("s", &[(name, b"value")]).problem(),
            None,
            "{name}"
        );
    }
    for name in ["", "1A", "A-B", "A=B", "Ä", &"N".repeat(257)] {
        assert_eq!(
            with_environment("s", &[(name, b"value")]).problem(),
            Some(McpServerProblem::EnvironmentName {
                server: "s".into(),
                name: name.to_owned(),
            }),
            "{name:?}"
        );
    }
    assert_eq!(
        with_environment("s", &[(MCP_SESSION_VARIABLE, b"token")]).problem(),
        Some(McpServerProblem::ReservedEnvironmentName {
            server: "s".into(),
            name: MCP_SESSION_VARIABLE.into()
        })
    );
    assert_eq!(
        with_environment("s", &[("KEY", b"a\0b")]).problem(),
        Some(McpServerProblem::EnvironmentValue {
            server: "s".into(),
            name: "KEY".into()
        })
    );
    assert_eq!(
        with_environment("a__b", &[("", b"")]).problem(),
        Some(McpServerProblem::Name {
            server: "a__b".into()
        })
    );
    assert_eq!(
        problem(&[launch("ok"), with_environment("s", &[("1", b"")])]),
        Some(McpServerProblem::EnvironmentName {
            server: "s".into(),
            name: "1".into(),
        })
    );
}

fn chart_call() -> McpTool {
    McpTool::new("fixture", "show_chart").unwrap()
}

#[tokio::test]
async fn the_view_finds_a_tools_ui_once_a_session_has_listed_it() {
    let (servers, launcher, _) = servers(silent("tools/list"));
    let session = servers.open("fixture", super::owner()).await.unwrap();
    launcher.server(0).arrived("tools/list", 1).await;
    assert_eq!(servers.tool_ui(&super::conversation(), &chart_call()), None);
    let asked = launcher.server(0).with_method("tools/list")[0]["id"].clone();
    launcher.server(0).send(
        json!({ "jsonrpc": "2.0", "id": asked, "result": { "tools": [
        { "name": "show_chart", "_meta": { "ui": { "resourceUri": "ui://fixture/chart.html" } } },
        { "name": "report" } ] } }),
    );
    eventually("listed", || {
        servers
            .tool_ui(&super::conversation(), &chart_call())
            .is_some()
    })
    .await;
    assert_eq!(
        servers
            .tool_ui(&super::conversation(), &chart_call())
            .unwrap()
            .resource_uri()
            .unwrap()
            .as_str(),
        "ui://fixture/chart.html"
    );
    assert_eq!(
        servers.tool_ui(
            &super::conversation(),
            &McpTool::new("fixture", "report").unwrap()
        ),
        Some(nessa_agent_domain::mcp_apps::ToolUi::default())
    );
    assert_eq!(
        servers.tool_ui(
            &super::conversation(),
            &McpTool::new("other", "show_chart").unwrap()
        ),
        None
    );
    session.close().await;
    assert_eq!(servers.tool_ui(&super::conversation(), &chart_call()), None);
}

#[tokio::test]
async fn each_conversation_sees_its_own_newest_sessions_ui() {
    use crate::McpOwner;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    let (servers, launcher, _) = servers(Behaviour::default());
    let a = SessionId::new("a").unwrap();
    let b = SessionId::new("b").unwrap();
    let first = servers
        .open("fixture", McpOwner::new(a.clone()))
        .await
        .unwrap();
    let other = servers
        .open("fixture", McpOwner::new(b.clone()))
        .await
        .unwrap();
    first.list_tools().await.unwrap();
    launcher
        .server(1)
        .set_pages(vec![vec![json!({ "name": "show_chart",
        "_meta": { "ui": { "resourceUri": "ui://fixture/other.html" } } })]]);
    other.list_tools().await.unwrap();
    let uri = |session: &SessionId| {
        servers
            .tool_ui(session, &chart_call())
            .and_then(|ui| Some(ui.resource_uri()?.as_str().to_owned()))
    };
    assert_eq!(uri(&a).as_deref(), Some(CHART));
    assert_eq!(uri(&b).as_deref(), Some("ui://fixture/other.html"));
    assert_eq!(uri(&SessionId::new("c").unwrap()), None);
    let resumed = servers
        .open("fixture", McpOwner::new(a.clone()))
        .await
        .unwrap();
    launcher
        .server(2)
        .set_pages(vec![vec![json!({ "name": "show_chart",
        "_meta": { "ui": { "resourceUri": "ui://fixture/resumed.html" } } })]]);
    resumed.list_tools().await.unwrap();
    assert_eq!(uri(&a).as_deref(), Some("ui://fixture/resumed.html"));
    resumed.close().await;
    assert_eq!(uri(&a).as_deref(), Some(CHART));
}

#[tokio::test]
async fn a_revoked_grant_closes_its_sessions_and_no_others() {
    use crate::McpOwner;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    {
        let (servers, _, _) = servers(Behaviour::default());
        let only = SessionId::new("only").unwrap();
        let owner = McpOwner::new(only.clone());
        let session = servers.open("fixture", owner.clone()).await.unwrap();
        session.list_tools().await.unwrap();
        assert!(servers.tool_ui(&only, &chart_call()).is_some());
        owner.revoke();
        assert_eq!(servers.tool_ui(&only, &chart_call()), None);
    }
    let (servers, launcher, _) = servers(Behaviour::default());
    let a = SessionId::new("a").unwrap();
    let revoked_owner = McpOwner::new(a.clone());
    let revoked = servers
        .open("fixture", revoked_owner.clone())
        .await
        .unwrap();
    let kept = servers
        .open("fixture", McpOwner::new(a.clone()))
        .await
        .unwrap();
    revoked_owner.revoke();
    assert_eq!(revoked.list_tools().await, Err(McpError::Closed));
    launcher.server(0).stopped().await;
    revoked.close().await;
    assert!(kept.list_tools().await.is_ok());
    assert!(matches!(
        servers.open("fixture", revoked_owner).await,
        Err(McpError::Closed)
    ));
}

#[test]
fn reading_the_view_while_sessions_end_never_deadlocks() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (servers, _, _) = servers(Behaviour::default());
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let readers: Vec<_> = (0..3)
                .map(|_| {
                    let (servers, stop) = (servers.clone(), stop.clone());
                    std::thread::spawn(move || {
                        let nobody =
                            nessa_agent_domain::agent_execution::sessions::SessionId::new("nobody")
                                .unwrap();
                        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                            let _ = servers.tool_ui(&nobody, &chart_call());
                        }
                    })
                })
                .collect();
            for _ in 0..200 {
                let session = servers.open("fixture", super::owner()).await.unwrap();
                let _ = session.list_tools().await;
                drop(session);
            }
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            for reader in readers {
                reader.join().unwrap();
            }
        });
        let _ = done.send(());
    });
    finished
        .recv_timeout(Duration::from_secs(60))
        .expect("the lookup and sessions ending deadlocked");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_session_outlives_a_revocation_racing_its_opening() {
    use crate::McpOwner;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    let (servers, _, _) = servers(Behaviour::default());
    for round in 0..300 {
        let owner = McpOwner::new(SessionId::new(format!("c{round}")).unwrap());
        let opening = tokio::spawn({
            let (servers, owner) = (servers.clone(), owner.clone());
            async move { servers.open("fixture", owner).await }
        });
        let revoking = tokio::spawn({
            let owner = owner.clone();
            async move {
                for _ in 0..round % 7 {
                    tokio::task::yield_now().await;
                }
                owner.revoke();
            }
        });
        revoking.await.unwrap();
        match opening.await.unwrap() {
            Err(error) => assert_eq!(error, McpError::Closed, "round {round}"),
            Ok(session) => assert_eq!(
                session.list_tools().await,
                Err(McpError::Closed),
                "round {round}: a session outlived its revocation"
            ),
        }
    }
}

#[tokio::test]
async fn a_grant_holds_only_its_open_sessions_and_those_ended_since_the_last() {
    use crate::McpOwner;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    let (servers, _, _) = servers(Behaviour::default());
    let owner = McpOwner::new(SessionId::new("a").unwrap());
    for _ in 0..5 {
        let session = servers.open("fixture", owner.clone()).await.unwrap();
        session.close().await;
        drop(session);
    }
    let open = servers.open("fixture", owner.clone()).await.unwrap();
    assert_eq!(owner.held(), 1);
    drop(open);
}

#[tokio::test]
async fn a_grant_revoked_before_its_session_opens_launches_nothing() {
    use crate::McpOwner;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    let (servers, launcher, _) = servers(Behaviour::default());
    let owner = McpOwner::new(SessionId::new("a").unwrap());
    owner.revoke();
    assert!(matches!(
        servers.open("fixture", owner).await,
        Err(McpError::Closed)
    ));
    assert_eq!(launcher.launches(), 0);
}

#[tokio::test]
async fn a_grant_revoked_while_its_session_opens_refuses_that_opening() {
    use crate::McpOwner;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    let (servers, launcher, _) = servers(silent("initialize"));
    let a = SessionId::new("a").unwrap();
    let owner = McpOwner::new(a.clone());
    let open = tokio::spawn({
        let (servers, owner) = (servers.clone(), owner.clone());
        async move { servers.open("fixture", owner).await.map(|_| ()) }
    });
    eventually("launched", || launcher.launches() == 1).await;
    let server = launcher.server(0);
    server.arrived("initialize", 1).await;
    owner.revoke();
    let asked = server.with_method("initialize")[0]["id"].clone();
    server.send(json!({ "jsonrpc": "2.0", "id": asked,
        "result": { "protocolVersion": "2025-06-18", "capabilities": {},
                    "serverInfo": { "name": "fixture", "version": "1" } } }));
    assert_eq!(open.await.unwrap(), Err(McpError::Closed));
    server.stopped().await;
    assert_eq!(servers.tool_ui(&a, &chart_call()), None);
}

#[tokio::test]
async fn of_two_lists_finishing_out_of_order_the_one_asked_later_is_kept() {
    let (session, servers, launcher, _) = session(silent("tools/list")).await;
    let server = launcher.server(0);
    server.arrived("tools/list", 1).await;
    let earlier = tokio::spawn({
        let session = session.clone();
        async move { session.list_tools().await }
    });
    server.arrived("tools/list", 2).await;
    let later = tokio::spawn({
        let session = session.clone();
        async move { session.list_tools().await }
    });
    server.arrived("tools/list", 3).await;
    let ids: Vec<_> = server
        .with_method("tools/list")
        .iter()
        .map(|asked| asked["id"].clone())
        .collect();
    let answer = |id: &serde_json::Value, uri: &str| {
        json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": [
            { "name": "show_chart", "_meta": { "ui": { "resourceUri": uri } } } ] } })
    };
    server.send(answer(&ids[2], "ui://fixture/later.html"));
    later.await.unwrap().unwrap();
    server.send(answer(&ids[1], "ui://fixture/earlier.html"));
    earlier.await.unwrap().unwrap();
    assert_eq!(
        servers
            .tool_ui(&super::conversation(), &chart_call())
            .unwrap()
            .resource_uri()
            .unwrap()
            .as_str(),
        "ui://fixture/later.html"
    );
}

#[tokio::test]
async fn a_session_dropped_while_its_list_waits_is_closed_at_once() {
    let (servers, launcher, _) = servers(silent("tools/list"));
    let session = servers.open("fixture", super::owner()).await.unwrap();
    launcher.server(0).arrived("tools/list", 1).await;
    drop(session);
    launcher.server(0).stopped().await;
    assert_eq!(servers.tool_ui(&super::conversation(), &chart_call()), None);
}

#[tokio::test]
async fn a_list_that_falls_behind_the_change_notices_is_read_again() {
    let (servers, launcher, _) = servers(silent("tools/list"));
    let _session = servers.open("fixture", super::owner()).await.unwrap();
    let server = launcher.server(0);
    server.arrived("tools/list", 1).await;
    server.send(json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" }));
    for _ in 0..40 {
        server.send(json!({ "jsonrpc": "2.0", "method": "notifications/resources/list_changed" }));
    }
    server.send(json!({ "jsonrpc": "2.0", "id": "barrier", "method": "ping" }));
    server
        .arrived_where(|message| message["id"] == "barrier" && message.get("method").is_none())
        .await;
    let first = server.with_method("tools/list")[0]["id"].clone();
    server.send(json!({ "jsonrpc": "2.0", "id": first, "result": { "tools": [] } }));
    server.arrived("tools/list", 2).await;
}

/// #391 decision 1: an opening admitted against one configuration is served
/// by that configuration or refused. A set replaced between the admission and
/// the opening — its arguments or only its environment changed (#391 PR 2
/// pass 2b, decision 2) — refuses it `ConfigurationChanged`, or
/// `NotConfigured` once the name is gone, and launches nothing; the
/// configuration as it is now opens.
#[tokio::test]
async fn an_opening_admitted_on_a_replaced_configuration_is_refused() {
    let (servers, launcher, _) = servers(Behaviour::default());
    let admitted = launch("fixture");
    let edited = McpServerLaunch {
        server: StdioMcpServer {
            args: vec!["--edited".into()],
            ..admitted.server.clone()
        },
        ..launch("fixture")
    };
    let mut environment_only = admitted.clone();
    environment_only
        .environment
        .insert("API_TOKEN".into(), "rotated".into());
    for replaced in [edited.clone(), environment_only] {
        servers.replace(vec![replaced]).unwrap();
        assert!(matches!(
            servers.open_as(&admitted, super::owner()).await,
            Err(McpError::ConfigurationChanged)
        ));
    }
    assert_eq!(launcher.launches(), 0);
    servers.replace(vec![edited.clone()]).unwrap();
    servers.open_as(&edited, super::owner()).await.unwrap();
    assert_eq!(launcher.launches(), 1);
    servers.replace(Vec::new()).unwrap();
    assert!(matches!(
        servers.open_as(&edited, super::owner()).await,
        Err(McpError::NotConfigured)
    ));
}

/// #391 decision 3: a launch's `Debug` names its environment's variables and
/// never prints a value.
#[test]
fn a_launch_prints_its_environment_names_never_its_values() {
    let launch = with_environment("s", &[("API_TOKEN", b"secret-value")]);
    let printed = format!("{launch:?}");
    assert!(printed.contains("API_TOKEN"), "{printed}");
    assert!(!printed.contains("secret-value"), "{printed}");
}

/// #391 PR 2 decision 8: a session opened once, for no SDK session, is
/// launched on the launch it is given — configured or not — and lists its
/// tools only when asked: no background list, nothing kept for `tool_ui`.
/// An invalid launch is refused before anything is launched, and `stop`
/// ends a session opened once as it ends any other.
#[tokio::test]
async fn a_session_opened_once_belongs_to_no_conversation_and_stops_with_the_servers() {
    let (servers, launcher, _) = servers(Behaviour::default());
    assert!(matches!(
        servers.open_once(&launch("a__b")).await,
        Err(McpError::InvalidConfiguration(
            McpServerProblem::Name { .. }
        ))
    ));
    assert_eq!(launcher.launches(), 0);
    let once = servers.open_once(&launch("unconfigured")).await.unwrap();
    assert_eq!(once.server(), "unconfigured");
    let server = launcher.server(0);
    server.arrived("notifications/initialized", 1).await;
    assert!(server.with_method("tools/list").is_empty());
    let listed = once.list_tool_pages(MAX_TOOL_PAGES).await.unwrap();
    assert_eq!(listed.tools.len(), 2);
    assert!(!listed.more);
    let call = McpTool::new("unconfigured", "show_chart").unwrap();
    assert!(servers.tool_ui(&conversation(), &call).is_none());
    servers.stop().await;
    server.stopped().await;
    assert!(matches!(
        servers.open_once(&launch("unconfigured")).await,
        Err(McpError::Stopped)
    ));
}

/// #391 PR 2 decision 8: `list_tool_pages` stops at its page bound and says
/// there was more, where `list_tools` refuses the list as too large.
#[tokio::test]
async fn listing_tool_pages_stops_at_its_bound_and_says_there_was_more() {
    let (servers, launcher, _) = servers(Behaviour::default());
    let once = servers.open_once(&launch("fixture")).await.unwrap();
    let tool = |name: &str| json!({ "name": name, "inputSchema": {"type": "object"} });
    launcher
        .server(0)
        .set_pages(vec![vec![tool("a")], vec![tool("b")], vec![tool("c")]]);
    let two = once.list_tool_pages(2).await.unwrap();
    let names: Vec<_> = two.tools.iter().map(|each| each.tool().tool()).collect();
    assert_eq!(names, ["a", "b"]);
    assert!(two.more);
    let all = once.list_tool_pages(3).await.unwrap();
    assert_eq!(all.tools.len(), 3);
    assert!(!all.more);
    launcher.server(0).set_pages(vec![(0..=MAX_TOOLS)
        .map(|n| tool(&format!("t{n}")))
        .collect()]);
    let capped = once.list_tool_pages(1).await.unwrap();
    assert_eq!(capped.tools.len(), MAX_TOOLS);
    assert!(capped.more);
    assert_eq!(
        once.list_tools().await,
        Err(McpError::TooLarge("tools/list"))
    );
}

/// A `PATH` still being found out until the test says what it is.
struct Finding(tokio::sync::watch::Sender<Option<Option<OsString>>>);
impl Finding {
    fn given_to(servers: &McpServers) -> Arc<Self> {
        let finding = Arc::new(Self(tokio::sync::watch::channel(None).0));
        servers.give_search_path(finding.clone());
        finding
    }
}
#[async_trait::async_trait]
impl nessa_agent_ports::agent_execution::search_path::LaunchSearchPath for Finding {
    async fn search_path(&self) -> Option<OsString> {
        let mut found = self.0.subscribe();
        let found = found.wait_for(Option::is_some).await.unwrap();
        found.clone().unwrap()
    }
}

#[tokio::test]
async fn a_session_and_a_look_wait_for_the_search_path_and_start_with_it() {
    let (servers, launcher, _) = servers(Behaviour::default());
    let configured = servers.configured();
    let finding = Finding::given_to(&servers);
    let admitted = tokio::spawn({
        let (servers, admitted) = (servers.clone(), configured[0].clone());
        async move { servers.open_as(&admitted, super::owner()).await }
    });
    let looked = tokio::spawn({
        let (servers, looked_at) = (servers.clone(), configured[0].clone());
        async move { servers.open_once(&looked_at).await }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(launcher.launches(), 0, "nothing starts before the answer");
    finding.0.send_replace(Some(Some("/login/bin".into())));
    let _open = (
        admitted.await.unwrap().unwrap(),
        looked.await.unwrap().unwrap(),
    );
    for environment in launcher.environments.lock().unwrap().iter() {
        assert_eq!(
            environment.get(&OsString::from("PATH")),
            Some(&"/login/bin".into())
        );
    }
    assert_eq!(launcher.launches(), 2);
    assert_eq!(servers.configured(), configured, "the set is as configured");
}

#[tokio::test]
async fn a_server_with_its_own_path_neither_waits_nor_takes_the_hosts() {
    let (servers, launcher, _) = servers(Behaviour::default());
    let _finding = Finding::given_to(&servers);
    let mut own = launch("fixture");
    own.environment.insert("PATH".into(), "/own/bin".into());
    servers.replace(vec![own]).unwrap();
    let _open = servers.open("fixture", super::owner()).await.unwrap();
    assert_eq!(
        launcher.environments.lock().unwrap()[0].get(&OsString::from("PATH")),
        Some(&"/own/bin".into())
    );
}

#[tokio::test]
async fn a_host_with_no_search_path_starts_the_server_without_one() {
    let (servers, launcher, _) = servers(Behaviour::default());
    Finding::given_to(&servers).0.send_replace(Some(None));
    let _open = servers.open("fixture", super::owner()).await.unwrap();
    assert_eq!(
        launcher.environments.lock().unwrap()[0].get(&OsString::from("PATH")),
        None
    );
}

#[tokio::test]
async fn stopping_or_revoking_while_the_search_path_is_awaited_launches_nothing() {
    for (stop, ended) in [(true, McpError::Stopped), (false, McpError::Closed)] {
        let (servers, launcher, _) = servers(Behaviour::default());
        let finding = Finding::given_to(&servers);
        let owner = super::owner();
        let open = tokio::spawn({
            let (servers, owner) = (servers.clone(), owner.clone());
            async move { servers.open("fixture", owner).await.map(|_| ()) }
        });
        eventually("asked for the path", || finding.0.receiver_count() == 1).await;
        if stop {
            servers.stop().await;
        } else {
            owner.revoke();
            finding.0.send_replace(Some(None));
        }
        assert_eq!(open.await.unwrap(), Err(ended));
        assert_eq!(launcher.launches(), 0);
    }
}

#[tokio::test]
async fn a_grant_revoked_before_its_session_opens_does_not_wait_for_the_search_path() {
    let (servers, launcher, _) = servers(Behaviour::default());
    let _finding = Finding::given_to(&servers);
    let owner = super::owner();
    owner.revoke();
    let opened = tokio::time::timeout(Duration::from_secs(5), servers.open("fixture", owner)).await;
    assert_eq!(opened.unwrap().map(|_| ()), Err(McpError::Closed));
    assert_eq!(launcher.launches(), 0);
}

#[tokio::test]
async fn a_server_changed_while_the_search_path_is_awaited_is_not_launched_as_it_was() {
    let mut changed = launch("fixture");
    changed.environment.insert("MODE".into(), "new".into());
    for (now, ended) in [
        (vec![changed], McpError::ConfigurationChanged),
        (Vec::new(), McpError::NotConfigured),
    ] {
        for by_name in [true, false] {
            let (servers, launcher, _) = servers(Behaviour::default());
            let finding = Finding::given_to(&servers);
            let admitted = servers.configured()[0].clone();
            let open = tokio::spawn({
                let servers = servers.clone();
                async move {
                    let opened = if by_name {
                        servers.open("fixture", super::owner()).await
                    } else {
                        servers.open_as(&admitted, super::owner()).await
                    };
                    opened.map(|_| ())
                }
            });
            eventually("asked for the path", || finding.0.receiver_count() == 1).await;
            servers.replace(now.clone()).unwrap();
            finding.0.send_replace(Some(None));
            assert_eq!(open.await.unwrap(), Err(ended.clone()));
            assert_eq!(launcher.launches(), 0);
        }
    }
}

/// A sign-in that changes between openings, as a gateway's does.
struct SignIn(std::sync::Mutex<Option<&'static str>>);
impl nessa_agent_ports::agent_execution::providers::OpenCredentialSource for SignIn {
    fn variables(&self) -> std::collections::BTreeMap<OsString, OsString> {
        self.0
            .lock()
            .unwrap()
            .map(|token| [("GH_TOKEN".into(), token.into())].into())
            .unwrap_or_default()
    }
}

#[tokio::test]
async fn a_harness_session_starts_with_the_open_credentials_given_now_and_a_look_never() {
    use nessa_agent_ports::agent_execution::providers::OpenCredentials;
    let (servers, launcher, _) = servers(Behaviour::default());
    let sign_in = Arc::new(SignIn(std::sync::Mutex::new(Some("ghu_one"))));
    servers.give_open_credentials("fixture", OpenCredentials::read_from(sign_in.clone()));
    let token = |index: usize| {
        launcher.environments.lock().unwrap()[index]
            .get(&OsString::from("GH_TOKEN"))
            .cloned()
    };
    let first = servers.open("fixture", super::owner()).await.unwrap();
    *sign_in.0.lock().unwrap() = None;
    let second = servers.open("fixture", super::owner()).await.unwrap();
    let look = servers.open_once(&launch("fixture")).await.unwrap();
    assert_eq!(
        token(0),
        Some("ghu_one".into()),
        "read as the session opens"
    );
    assert_eq!(
        token(1),
        None,
        "signed out since: the next session has none"
    );
    *sign_in.0.lock().unwrap() = Some("ghu_two");
    let third = servers.open("fixture", super::owner()).await.unwrap();
    assert_eq!(
        token(2),
        None,
        "a look outside any conversation is never given them"
    );
    assert_eq!(token(3), Some("ghu_two".into()));
    let mut own = launch("fixture");
    own.environment
        .insert("GH_TOKEN".into(), "configured".into());
    servers.replace(vec![own]).unwrap();
    let fourth = servers.open("fixture", super::owner()).await.unwrap();
    assert_eq!(token(4), Some("configured".into()));
    for session in [first, second, look, third, fourth] {
        session.close().await;
    }
}

#[tokio::test]
async fn wait_initial_list_waits_for_background_list_to_populate_visibility() {
    let (servers, launcher, _) = servers(silent("tools/list"));
    let session = Arc::new(servers.open("fixture", super::owner()).await.unwrap());
    let server = launcher.server(0);
    server.arrived("tools/list", 1).await;

    let waiter = tokio::spawn({
        let session = Arc::clone(&session);
        async move { session.wait_initial_list().await }
    });
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
    assert!(
        !waiter.is_finished(),
        "wait_initial_list must wait while the initial tools/list is in flight"
    );

    let first = server.with_method("tools/list")[0]["id"].clone();
    server.send(json!({
        "jsonrpc": "2.0",
        "id": first,
        "result": {
            "tools": [
                { "name": "echo", "inputSchema": { "type": "object" } }
            ]
        }
    }));

    waiter.await.unwrap();
    assert!(
        servers
            .listed_tool(&super::conversation(), "fixture", "echo")
            .unwrap()
            .is_some(),
        "initial tools/list must have populated session visibility before wait_initial_list returns"
    );
    session.wait_initial_list().await;
    Arc::try_unwrap(session).ok().unwrap().close().await;
}

#[tokio::test]
async fn wait_initial_list_returns_for_unowned_sessions_and_ended_connections() {
    let (servers, launcher, _) = servers(silent("tools/list"));
    let unowned = servers.open_once(&launch("fixture")).await.unwrap();
    unowned.wait_initial_list().await;
    unowned.close().await;

    let session = Arc::new(servers.open("fixture", super::owner()).await.unwrap());
    let server = launcher.server(1);
    server.arrived("tools/list", 1).await;

    let waiter = tokio::spawn({
        let session = Arc::clone(&session);
        async move { session.wait_initial_list().await }
    });
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
    assert!(!waiter.is_finished());

    server.exit();
    waiter.await.unwrap();
    Arc::try_unwrap(session).ok().unwrap().close().await;
}
