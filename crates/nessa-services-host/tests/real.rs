#![cfg(unix)]

use std::{
    ffi::OsString,
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::search_path::LaunchSearchPath;
use nessa_conversation_core::ConversationId;
use nessa_services::{
    application::{Logs, Places, Saved, ServiceStore, Services, StartRequest, Started},
    domain::{Actor, Port, Run, Service, ServiceCommand, ServiceId, ServiceName, State},
};
use nessa_services_host::{LogFiles, LoopbackPorts, ShepherdKeeper, SqlServices};

struct ThisPath;

#[async_trait]
impl LaunchSearchPath for ThisPath {
    async fn search_path(&self) -> Option<OsString> {
        std::env::var_os("PATH")
    }
}

struct Here;

#[async_trait]
impl Places for Here {
    async fn works_here(&self, _: &ConversationId) -> Option<bool> {
        Some(true)
    }
}

fn within(work: impl std::future::Future<Output = ()>) {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(work);
    runtime.shutdown_timeout(Duration::from_secs(5));
}

async fn gateway(root: &Path) -> Services {
    let root = &root.join("private");
    nessa_local_storage::create_directory(root).unwrap();
    let logs = LogFiles::new(root.join("logs"));
    let environment = vec![("HOME".into(), root.into())];
    let keeper = ShepherdKeeper::new(
        root.join("kept"),
        logs.clone(),
        environment,
        Arc::new(ThisPath),
    );
    let store = SqlServices::open(&root.join("services.sqlite3")).unwrap();
    let services = Services::open(
        Arc::new(keeper.unwrap()),
        Arc::new(store),
        Arc::new(LoopbackPorts),
        Arc::new(logs),
    )
    .await
    .unwrap();
    services.attach(Arc::new(Here));
    services
}

fn root() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("project")).unwrap();
    root
}

fn asked(root: &Path, command: &str, port: Option<u16>) -> StartRequest {
    StartRequest {
        chat: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        name: ServiceName::new("web").unwrap(),
        command: ServiceCommand::new(command).unwrap(),
        folder: root.join("project"),
        port: port.map(|port| Port::new(port).unwrap()),
    }
}

fn agent() -> Actor {
    Actor::Agent {
        turn: "turn-1".into(),
    }
}

async fn started(services: &Services, asked: StartRequest) -> Service {
    match services.start(asked, agent()).await {
        Ok(Started::Now(service)) => service,
        other => panic!("expected a start, got {other:?}"),
    }
}

async fn comes_to(services: &Services, id: &ServiceId, state: State) {
    let mut changes = services.changes();
    let reached = async {
        while services.find(id).map(|now| now.run.state()) != Some(state) {
            changes.changed().await.unwrap();
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(20), reached).await;
    assert!(waited.is_ok(), "{state:?}, not {:?}", services.find(id));
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

const CLEAN: State = State::Stopped { left_over: false };

#[test]
fn spec_services_001_outlives_the_turn() {
    let root = root();
    let port = free_port();
    let serve = format!("python3 -u -m http.server {port} --bind 127.0.0.1");
    let mut id = None;
    within(async {
        let services = gateway(root.path()).await;
        let web = started(&services, asked(root.path(), &serve, Some(port))).await;
        comes_to(&services, &web.id, State::Answering).await;
        id = Some(web.id);
    });
    let id = id.unwrap();
    assert!(TcpListener::bind(("127.0.0.1", port)).is_err());
    within(async {
        let services = gateway(root.path()).await;
        comes_to(&services, &id, State::Answering).await;
        assert_eq!(services.find(&id).unwrap().run.number(), 1);
        let stopped = services.stop(&id, agent()).await.unwrap();
        assert_eq!(stopped.run.state(), CLEAN);
    });
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
fn spec_services_003_stopped() {
    let root = root();
    within(async {
        let services = gateway(root.path()).await;
        let command = "sleep 300 & echo $! > child; wait";
        let web = started(&services, asked(root.path(), command, None)).await;
        comes_to(&services, &web.id, State::Running).await;
        let child = root.path().join("project/child");
        while fs::read_to_string(&child).unwrap_or_default().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let child: i32 = fs::read_to_string(child).unwrap().trim().parse().unwrap();
        let stopped = services.stop(&web.id, agent()).await.unwrap();
        assert_eq!(stopped.run.state(), CLEAN);
        let proc = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &child.to_string()])
            .output()
            .unwrap();
        let state = String::from_utf8(proc.stdout).unwrap();
        assert!(state.is_empty() || state.starts_with('Z'), "{state}");
    });
}

#[test]
fn a_program_that_ignores_the_question_is_forced() {
    let root = root();
    within(async {
        let services = gateway(root.path()).await;
        let command = "trap '' TERM; echo ready; while :; do sleep 0.2; done";
        let web = started(&services, asked(root.path(), command, None)).await;
        while !services.log(&web.id).await.unwrap().text.contains("ready") {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let stopped = services.stop(&web.id, agent()).await.unwrap();
        assert_eq!(stopped.run.state(), CLEAN);
    });
}

#[test]
fn spec_services_007_a_log_for_each_run() {
    let root = root();
    within(async {
        let services = gateway(root.path()).await;
        let command = "echo said once >> times; echo run $(wc -l < times); echo wrong >&2; exit 3";
        let web = started(&services, asked(root.path(), command, None)).await;
        let ended = State::Ended { left_over: false };
        comes_to(&services, &web.id, ended).await;
        assert_eq!(services.log(&web.id).await.unwrap().text, "run 1\nwrong\n");
        services.start_again(&web.id, agent()).await.unwrap();
        comes_to(&services, &web.id, ended).await;
        assert_eq!(services.log(&web.id).await.unwrap().text, "run 2\nwrong\n");
        services.remove(&web.id, agent()).await.unwrap();
        assert!(!root
            .path()
            .join("private/logs")
            .join(web.id.as_str())
            .exists());
    });
}

#[test]
fn spec_services_007_log_cut_and_marked() {
    let root = root();
    let logs = LogFiles::with_limit(root.path().join("logs"), 20_000);
    let id = ServiceId::mint();
    let folder = root.path().join("logs").join(id.as_str());
    fs::create_dir_all(&folder).unwrap();
    let file: PathBuf = folder.join("1.log");
    let lines: String = (0..4000).map(|number| format!("line {number}\n")).collect();
    fs::write(&file, lines).unwrap();
    within(async {
        logs.keep_within_limit(&id, 1).await;
        let part = logs.tail(&id, 1).await.unwrap();
        assert!(part.text.len() <= 20_000);
        assert!(part.text.starts_with("[Nessa removed older lines"));
        assert!(part.text.ends_with("line 3998\nline 3999\n"));
        let second = part.text.lines().nth(1).unwrap();
        assert!(second.starts_with("line "), "{second}");
    });
}

#[test]
fn a_command_is_not_in_the_journal() {
    let root = root();
    within(async {
        let services = gateway(root.path()).await;
        let command = "TOKEN=hunter2 true";
        let web = started(&services, asked(root.path(), command, None)).await;
        comes_to(&services, &web.id, State::Ended { left_over: false }).await;
    });
    let file = root.path().join("private/services.sqlite3");
    let connection = nessa_data::local::rusqlite::Connection::open(file).unwrap();
    let told: String = connection
        .query_row("SELECT group_concat(what || by) FROM journal", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(
        told.contains("startAsked") && !told.contains("hunter2"),
        "{told}"
    );
}

#[test]
fn spec_services_006_a_row_saved_by_another_is_not_overwritten() {
    let root = root();
    let folder = root.path().join("private");
    nessa_local_storage::create_directory(&folder).unwrap();
    let file = folder.join("services.sqlite3");
    let (old, next) = (
        SqlServices::open(&file).unwrap(),
        SqlServices::open(&file).unwrap(),
    );
    let asked = asked(root.path(), "run", None);
    let service = |number, state| Service {
        id: ServiceId::read("00000000-0000-4000-8000-000000000002").unwrap(),
        chat: asked.chat.clone(),
        name: asked.name.clone(),
        command: asked.command.clone(),
        folder: asked.folder.clone(),
        port: None,
        run: Run::saved(number, state),
    };
    let first = service(1, State::Running);
    let second = service(2, State::Running);
    let stopping = service(1, State::Stopping);
    within(async {
        let saved = old.put(None, &first, vec![]).await.unwrap();
        assert_eq!(saved, Saved::Now);
        let saved = old.put(Some(first.run), &second, vec![]).await.unwrap();
        assert_eq!(saved, Saved::Now);
        let late = next.put(Some(first.run), &stopping, vec![]).await.unwrap();
        assert_eq!(late, Saved::Overtaken(Some(second.clone())));
        let late = next.remove(first.run, &first.id, vec![]).await.unwrap();
        assert_eq!(late, Saved::Overtaken(Some(second.clone())));
        assert_eq!(next.one(&first.id).await.unwrap(), Some(second.clone()));
        let gone = next.remove(second.run, &first.id, vec![]).await.unwrap();
        assert_eq!(gone, Saved::Now);
        let late = old.put(Some(second.run), &stopping, vec![]).await.unwrap();
        assert_eq!(late, Saved::Overtaken(None));
        assert!(old.all().await.unwrap().is_empty());
    });
}
