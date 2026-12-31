#![cfg(unix)]

use std::{
    ffi::OsString,
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::search_path::LaunchSearchPath;
use nessa_conversation_core::ConversationId;
use nessa_data::local::rusqlite::Connection;
use nessa_local_storage::OpenMode;
use nessa_services::{
    application::{Logs, Places, ServiceStore, Services, StartRequest, Started},
    domain::{Actor, Port, Service, ServiceCommand, ServiceId, ServiceName, State},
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
    let store = SqlServices::open(&root.join("services.sqlite3"), Duration::from_secs(10))
        .await
        .unwrap();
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
    let listen = format!("import socket; s = socket.create_server(('127.0.0.1', {port}))");
    let serve = format!("python3 -c \"{listen}\nwhile True: s.accept()[0].close()\"");
    let mut id = None;
    within(async {
        let services = gateway(root.path()).await;
        let web = started(&services, asked(root.path(), &serve, Some(port))).await;
        comes_to(&services, &web.id, State::Answering).await;
        id = Some((web.id, web.started_at));
    });
    let (id, began) = id.unwrap();
    assert!(TcpListener::bind(("127.0.0.1", port)).is_err());
    within(async {
        let services = gateway(root.path()).await;
        comes_to(&services, &id, State::Answering).await;
        let back = services.find(&id).unwrap();
        assert_eq!(back.run.number(), 1);
        let apart = began.duration_since(back.started_at).unwrap();
        assert!(apart < Duration::from_millis(1), "{apart:?}");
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
    let connection = Connection::open(file).unwrap();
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

fn journal(root: &Path) -> Vec<(Option<String>, String)> {
    let file = root.join("private/services.sqlite3");
    let connection = Connection::open(file).unwrap();
    let mut read = connection
        .prepare("SELECT service, json_extract(what, '$.kind') FROM journal ORDER BY number")
        .unwrap();
    let rows = read.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    rows.unwrap().map(Result::unwrap).collect()
}

#[test]
fn spec_services_006_the_record_keeps_which_service_was_removed() {
    let root = root();
    let mut ids = Vec::new();
    within(async {
        let services = gateway(root.path()).await;
        for _ in 0..2 {
            let web = started(&services, asked(root.path(), "true", None)).await;
            comes_to(&services, &web.id, State::Ended { left_over: false }).await;
            services.remove(&web.id, agent()).await.unwrap();
            ids.push(web.id.as_str().to_owned());
        }
    });
    assert_ne!(ids[0], ids[1]);
    let removed = journal(root.path()).into_iter();
    let removed: Vec<_> = removed.filter(|(_, what)| what == "removed").collect();
    let gone = |id: &String| (Some(id.clone()), "removed".to_owned());
    assert_eq!(removed, [gone(&ids[0]), gone(&ids[1])]);
    assert!(journal(root.path()).iter().all(|(id, _)| id.is_some()));
}

#[test]
fn spec_services_006_an_earlier_record_names_only_what_is_known() {
    let root = root();
    let folder = root.path().join("private");
    nessa_local_storage::create_directory(&folder).unwrap();
    let file = folder.join("services.sqlite3");
    drop(nessa_local_storage::open(&file, OpenMode::OpenOrCreate).unwrap());
    let kept = [
        "11111111-1111-4111-8111-111111111111",
        "22222222-2222-4222-8222-222222222222",
    ];
    let saved = Connection::open(&file).unwrap();
    saved
        .execute_batch(include_str!("saved/services_1.sql"))
        .unwrap();
    drop(saved);
    within(async {
        let store = SqlServices::open(&file, Duration::from_secs(1))
            .await
            .unwrap();
        let all = store.all().await.unwrap();
        let mut ids: Vec<_> = all.iter().map(|service| service.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, kept);
        for (id, at) in kept.into_iter().zip([5, 3]) {
            let began = UNIX_EPOCH + Duration::from_millis(at);
            let service = all.iter().find(|service| service.id.as_str() == id);
            assert_eq!(service.unwrap().started_at, began);
        }
    });
    let known: Vec<_> = journal(root.path()).into_iter().map(|(id, _)| id).collect();
    let [one, other] = kept.map(|id| Some(id.to_owned()));
    assert_eq!(
        known,
        [other, None, None, None, None, one.clone(), one, None]
    );
}

#[test]
fn spec_services_001_one_gateway_at_a_time() {
    let root = root();
    let folder = root.path().join("private");
    nessa_local_storage::create_directory(&folder).unwrap();
    let file = folder.join("services.sqlite3");
    let short = Duration::from_millis(200);
    within(async {
        let old = SqlServices::open(&file, short).await.unwrap();
        assert!(SqlServices::open(&file, short).await.is_err());
        let next = SqlServices::open(&file, Duration::from_secs(10));
        let goes = async {
            tokio::time::sleep(short).await;
            let work = old.clone();
            drop(old);
            assert!(SqlServices::open(&file, short).await.is_err());
            drop(work);
        };
        let (next, ()) = tokio::join!(next, goes);
        assert!(next.unwrap().all().await.unwrap().is_empty());
    });
}
