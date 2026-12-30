use super::*;

struct ThisPath;

#[async_trait::async_trait]
impl LaunchSearchPath for ThisPath {
    async fn search_path(&self) -> Option<OsString> {
        std::env::var_os("PATH")
    }
}

const ADA: u8 = 1;
const BEN: u8 = 2;

fn chat(number: u8) -> ConversationId {
    ConversationId::new(&format!("00000000-0000-4000-8000-{number:012}")).unwrap()
}

struct Desk {
    folder: tempfile::TempDir,
    services: Services,
}

async fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    Desk {
        services: compose(&private, Vec::new(), Arc::new(ThisPath))
            .await
            .unwrap(),
        folder,
    }
}

impl Desk {
    async fn ask(&self, of: u8, tool: &str, arguments: Value) -> Result<Value, String> {
        self.ask_in(Some(self.folder.path().to_owned()), of, tool, arguments)
            .await
    }

    async fn ask_in(
        &self,
        folder: Option<PathBuf>,
        of: u8,
        tool: &str,
        arguments: Value,
    ) -> Result<Value, String> {
        let turn = Turn {
            chat: chat(of),
            by: Actor::Agent {
                turn: "turn-1".into(),
            },
            folder,
        };
        done(&self.services, turn, asked(tool, arguments)?).await
    }

    async fn comes_to(&self, of: u8, state: &str) {
        let mut changes = self.services.changes();
        let reached = async {
            while self.ask(of, LIST, json!({})).await.unwrap()["services"][0]["state"] != state {
                changes.changed().await.unwrap();
            }
        };
        let waited = tokio::time::timeout(std::time::Duration::from_secs(20), reached).await;
        assert!(waited.is_ok(), "never {state}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_services_005_agent_in_its_chat() {
    let desk = desk().await;
    let web = json!({"name": "web", "command": "echo up; exec sleep 60"});
    let started = desk.ask(ADA, START, web.clone()).await.unwrap();
    assert_eq!(started["ranAlready"], false);
    desk.comes_to(ADA, "running").await;
    let again = desk.ask(ADA, START, web).await.unwrap();
    assert_eq!(
        (&again["ranAlready"], &again["run"]),
        (&json!(true), &json!(1))
    );
    let stopped = desk.ask(ADA, STOP, json!({"name": "web"})).await.unwrap();
    assert_eq!(stopped["state"], "stopped");
    let log = desk.ask(ADA, READ_LOG, json!({"name": "web"})).await;
    assert_eq!(log.unwrap()["log"], "up\n");
    desk.ask(ADA, REMOVE, json!({"name": "web"})).await.unwrap();
    let list = desk.ask(ADA, LIST, json!({})).await.unwrap();
    assert_eq!(list, json!({"services": []}));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_services_005_another_chats_service_refused() {
    let desk = desk().await;
    let web = json!({"name": "web", "command": "exec sleep 60"});
    desk.ask(ADA, START, web).await.unwrap();
    desk.comes_to(ADA, "running").await;
    let nothing = json!({"services": []});
    assert_eq!(desk.ask(BEN, LIST, json!({})).await.unwrap(), nothing);
    for tool in [READ_LOG, STOP, REMOVE] {
        let refused = desk.ask(BEN, tool, json!({"name": "web"})).await;
        assert_eq!(refused, Err(not_done(&NotDone::NoSuchService)), "{tool}");
    }
    desk.comes_to(ADA, "running").await;
    BesideChats(desk.services.clone())
        .chat_goes(&chat(ADA))
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_services_001_cloud_chat_refused() {
    let desk = desk().await;
    let web = json!({"name": "web", "command": "exec sleep 60"});
    let refused = desk.ask_in(None, ADA, START, web).await;
    assert_eq!(refused, Err(ELSEWHERE.to_owned()));
    assert!(desk.services.of_chat(&chat(ADA)).is_empty());
}

#[test]
fn what_an_agent_asks_is_read_whole_or_refused() {
    let start = |more: Value| {
        let mut input = json!({"name": "web", "command": "pnpm dev"});
        let more = more.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(more);
        asked(START, input)
    };
    assert!(start(json!({"port": 5173})).is_ok());
    for bad in [
        json!({"port": 0}),
        json!({"port": 65536}),
        json!({"name": ""}),
        json!({"name": "a".repeat(41)}),
        json!({"command": " "}),
        json!({"folder": "/"}),
    ] {
        assert_eq!(start(bad.clone()), Err(UNREADABLE), "{bad}");
    }
    assert_eq!(asked("restart", json!({"name": "web"})), Err(UNREADABLE));
    assert_eq!(asked(LIST, json!({"chat": "x"})), Err(UNREADABLE));
}

fn service(name: &str, state: State) -> Service {
    Service {
        id: nessa_services::domain::ServiceId::read("00000000-0000-4000-8000-00000000000a")
            .unwrap(),
        chat: chat(ADA),
        name: ServiceName::new(name).unwrap(),
        command: ServiceCommand::new("pnpm dev").unwrap(),
        folder: "/project".into(),
        port: Some(Port::new(5173).unwrap()),
        run: nessa_services::domain::Run::saved(1, state),
    }
}

#[test]
fn spec_services_010_there_after_a_restart() {
    assert_eq!(beside(&[]), None);
    let said = |states: &[State]| {
        let services: Vec<_> = states.iter().map(|state| service("web", *state)).collect();
        beside(&services).unwrap()
    };
    let stopped = State::Stopped { left_over: false };
    let ended = State::Ended { left_over: false };
    let status = |states: &[State]| said(states).status.unwrap();
    assert_eq!(status(&[State::Answering, State::Running]), "2 running");
    assert_eq!(
        status(&[State::Answering, ended]),
        "1 running, 1 not running"
    );
    assert_eq!(status(&[State::Failed]), "1 not running");
    assert_eq!(status(&[stopped]), "Stopped");
    let at = |state| said(&[state]).at.unwrap();
    assert_eq!(at(State::Running), at(State::Running));
    assert_ne!(at(State::Running), at(State::Answering));
    assert_ne!(at(stopped), at(State::Stopped { left_over: true }));
}

#[test]
fn an_agent_is_told_the_address_only_while_it_answers() {
    let answering = told(&service("web", State::Answering));
    assert_eq!(answering["address"], "http://localhost:5173");
    assert_eq!(told(&service("web", State::Running)).get("address"), None);
}
