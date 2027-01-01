use std::io::ErrorKind;
use std::net::{IpAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_services::methods::ServicesListFound;
use nessa_conversation_core::ConversationId;
use nessa_found_servers_talk::{
    Answer, Listening, Question, MAX_FOLDER_CHARS, MAX_PROGRAM_CHARS, MOST_PORTS,
};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::Caller;
use nessa_gateway_readers::{FoldersOfChats, NoAnswer, NoFolder, Reader, Stop, MOST_READERS};
use nessa_gateway_services::{FoundServers, MayNot, MayOpenTerminals, ServicesArea};
use serde_json::{json, Value};
use tokio::sync::Semaphore;

const HERS: &str = "00000000-0000-4000-8000-000000000001";
const AWAY: &str = "00000000-0000-4000-8000-000000000002";
const HIS: &str = "00000000-0000-4000-8000-000000000003";
const NOBODY: u32 = u32::MAX;

struct HerChats(PathBuf);

#[async_trait]
impl FoldersOfChats for HerChats {
    async fn folder_for_terminals(
        &self,
        caller: &Caller,
        _: &str,
        chat: &ConversationId,
    ) -> Result<PathBuf, NoFolder> {
        match (caller.principal().as_str(), chat.to_string().as_str()) {
            ("ada", HERS) => Ok(self.0.clone()),
            ("ada", AWAY) => Err(NoFolder::ChatIsElsewhere),
            _ => Err(NoFolder::NoSuchChat),
        }
    }
}

#[async_trait]
impl MayOpenTerminals for HerChats {
    async fn in_chat(&self, _: &Caller, _: &str, _: &ConversationId) -> Result<(), MayNot> {
        Err(MayNot::NoSuchChat)
    }
}

struct Says {
    listeners: Vec<Listening>,
    asked: AtomicUsize,
}

#[async_trait]
impl Reader<Question, Answer> for Says {
    async fn read(&self, _: &Question, _: Stop) -> Result<Answer, NoAnswer> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let listeners = self.listeners.clone();
        Ok(Answer::Found {
            listeners,
            more: false,
        })
    }
}

fn area_with(looker: Arc<dyn Reader<Question, Answer>>, folder: &Path) -> Arc<ServicesArea> {
    let chats = Arc::new(HerChats(folder.to_owned()));
    let servers = FoundServers::new(looker, NOBODY);
    ServicesArea::new(None, chats.clone(), Some(servers), chats)
}

async fn asked(area: &ServicesArea, who: &str, chat: &str) -> Result<Value, Said> {
    let caller = owner(person(who, "acme"));
    ask::<ServicesListFound>(area, &caller, json!({ "sessionId": chat })).await
}

fn code(said: Result<Value, Said>) -> &'static str {
    let (happened, code, _) = said.expect_err("refused");
    assert_eq!(happened, Happened::Nothing);
    code
}

fn listening(process: u32, program: &str, address: &str, port: u16) -> Listening {
    Listening {
        process,
        session: process,
        program: program.into(),
        folder: String::new(),
        address: address.parse::<IpAddr>().expect("address"),
        port,
    }
}

async fn told(listeners: Vec<Listening>) -> Value {
    let asked_of = Says {
        listeners,
        asked: AtomicUsize::new(0),
    };
    let area = area_with(Arc::new(asked_of), Path::new("/shop"));
    asked(&area, "ada", HERS).await.expect("found")
}

#[tokio::test]
async fn spec_foundserver_003_one_port_two_addresses() {
    let found = told(vec![
        listening(8, "node", "::1", 5173),
        listening(8, "node", "127.0.0.1", 5173),
        listening(7, "node", "0.0.0.0", 3000),
        listening(7, "node", "::", 3000),
    ]);
    assert_eq!(
        found.await,
        json!({ "hasMore": false, "items": [
            { "port": 3000, "program": "node", "onLocalhost": true },
            { "port": 5173, "program": "node", "onLocalhost": true },
        ] })
    );
}

#[tokio::test]
async fn spec_foundserver_003_several_programs_on_a_port() {
    let found = told(vec![
        listening(30, "worker", "0.0.0.0", 8000),
        listening(9, "gunicorn", "0.0.0.0", 8000),
        listening(4, "proxy", "192.168.1.5", 8000),
    ]);
    let items = &found.await["items"];
    assert_eq!(
        *items,
        json!([{ "port": 8000, "program": "gunicorn", "onLocalhost": true }])
    );
}

#[tokio::test]
async fn spec_foundserver_003_other_address() {
    let found = told(vec![
        listening(1, "a", "192.168.1.5", 1000),
        listening(2, "b", "127.0.0.2", 2000),
        listening(3, "c", "fe80::1", 3000),
        listening(4, "d", "::", 4000),
    ]);
    let found = found.await;
    let items = found["items"].as_array().expect("items").iter();
    let reached: Vec<_> = items.map(|one| one["onLocalhost"] == true).collect();
    assert_eq!(reached, [false, false, false, true]);
}

#[tokio::test]
async fn spec_foundserver_003_too_many() {
    let many = |count: usize| {
        let ports = (0..count as u16).rev();
        told(
            ports
                .map(|one| listening(1, "node", "::", 3000 + one))
                .collect(),
        )
    };
    let all = many(MOST_PORTS).await;
    assert_eq!(all["items"].as_array().map(Vec::len), Some(MOST_PORTS));
    assert_eq!(all["hasMore"], false);
    let cut = many(MOST_PORTS + 1).await;
    assert_eq!(cut["items"].as_array().map(Vec::len), Some(MOST_PORTS));
    assert_eq!(cut["items"][0]["port"], 3000);
    assert_eq!(cut["hasMore"], true);
}

struct Held {
    begun: Semaphore,
    ends: Semaphore,
}

#[async_trait]
impl Reader<Question, Answer> for Held {
    async fn read(&self, _: &Question, _: Stop) -> Result<Answer, NoAnswer> {
        self.begun.add_permits(1);
        self.ends.acquire().await.expect("open").forget();
        Err(NoAnswer::Late)
    }
}

struct UntilTakenAway(AtomicBool);

#[async_trait]
impl FoldersOfChats for UntilTakenAway {
    async fn folder_for_terminals(
        &self,
        _: &Caller,
        _: &str,
        _: &ConversationId,
    ) -> Result<PathBuf, NoFolder> {
        let is_taken = self.0.load(Ordering::SeqCst);
        (!is_taken)
            .then(|| "/shop".into())
            .ok_or(NoFolder::NoSuchChat)
    }
}

#[tokio::test]
async fn spec_foundserver_005_taken_away_while_it_waited() {
    let held = Arc::new(Held {
        begun: Semaphore::new(0),
        ends: Semaphore::new(0),
    });
    let folders = Arc::new(UntilTakenAway(AtomicBool::new(false)));
    let chats = Arc::new(HerChats("/shop".into()));
    let servers = FoundServers::new(held.clone(), NOBODY);
    let area = ServicesArea::new(None, chats, Some(servers), folders.clone());
    let begin = || {
        let area = area.clone();
        tokio::spawn(async move { asked(&area, "ada", HERS).await })
    };
    let under_way: Vec<_> = (0..MOST_READERS).map(|_| begin()).collect();
    let all = held.begun.acquire_many(MOST_READERS as u32).await;
    all.expect("open").forget();
    let waits = begin();
    tokio::task::yield_now().await;
    folders.0.store(true, Ordering::SeqCst);
    held.ends.add_permits(MOST_READERS + 1);
    assert_eq!(code(waits.await.expect("ended")), "session_not_found");
    for look in under_way {
        let refused = look.await.expect("ended");
        assert_eq!(code(refused), "services_not_looked_for");
    }
}

async fn is_refused(who: &str, chat: &str, wanted: &str) {
    let looker = Arc::new(Says {
        listeners: Vec::new(),
        asked: AtomicUsize::new(0),
    });
    let area = area_with(looker.clone(), Path::new("/shop"));
    assert_eq!(code(asked(&area, who, chat).await), wanted);
    assert_eq!(looker.asked.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn spec_foundserver_005_visitor_refused() {
    is_refused("ben", HERS, "session_not_found").await;
    is_refused("ada", HIS, "session_not_found").await;
    is_refused("ada", "nothing", "invalid_request").await;
}

#[tokio::test]
async fn spec_foundserver_005_elsewhere_refused() {
    is_refused("ada", AWAY, "session_works_elsewhere").await;
}

#[tokio::test]
async fn where_nessa_cannot_look_it_says_so() {
    let chats = Arc::new(HerChats("/shop".into()));
    let area = ServicesArea::new(None, chats.clone(), None, chats);
    assert_eq!(code(asked(&area, "ada", HERS).await), "not_supported");
}

fn contract(file: &str) -> Value {
    let at = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../protocol/product/areas/services")
        .join(file);
    serde_json::from_slice(&std::fs::read(at).expect("read")).expect("json")
}

#[test]
fn spec_foundserver_005_plugin_refused() {
    let method = &contract("names.json")["methods"]["services.listFound"];
    assert_eq!(method["right"], Value::Null);
    assert_eq!(method["permission"], "terminals.manage");
}

#[test]
fn the_contract_holds_what_a_look_gives() {
    let schema = contract("schema.json");
    for (at, wanted) in [
        ("ServicesListFoundResult/properties/items", MOST_PORTS),
        ("FoundServer/properties/program", 2 * MAX_PROGRAM_CHARS),
        ("FoundServer/properties/folder", 2 * MAX_FOLDER_CHARS),
    ] {
        let found = schema["$defs"].pointer(&format!("/{at}")).expect(at);
        let limit = found.get("maxItems").or(found.get("maxLength"));
        assert_eq!(limit, Some(&json!(wanted)), "{at}");
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod here {
    use super::*;

    struct InThisProgram;

    #[async_trait]
    impl Reader<Question, Answer> for InThisProgram {
        async fn read(&self, question: &Question, _: Stop) -> Result<Answer, NoAnswer> {
            let question = question.clone();
            let looked = move || nessa_found_servers::answer(&question);
            let answered = tokio::task::spawn_blocking(looked).await;
            answered.map_err(|_| NoAnswer::Broken)
        }
    }

    fn port(server: &TcpListener) -> u16 {
        server.local_addr().expect("address").port()
    }

    async fn finds_this_test(server: &TcpListener) {
        let folder = std::env::current_dir().expect("folder");
        let area = area_with(Arc::new(InThisProgram), &folder);
        let found = asked(&area, "ada", HERS).await.expect("found");
        let items = found["items"].as_array().expect("items");
        let wanted = json!(port(server));
        let one = items.iter().find(|one| one["port"] == wanted);
        let one = one.expect("this test listens");
        assert_eq!(one["onLocalhost"], true);
        assert!(one["program"].as_str().expect("name").starts_with("found"));
    }

    #[tokio::test]
    async fn spec_foundserver_005_person_in_a_project() {
        let server = TcpListener::bind("127.0.0.1:0").expect("a port");
        finds_this_test(&server).await;
    }

    #[tokio::test]
    async fn spec_foundserver_006_no_connection() {
        let server = TcpListener::bind("127.0.0.1:0").expect("a port");
        server.set_nonblocking(true).expect("set");
        finds_this_test(&server).await;
        let connected = server.accept();
        assert_eq!(connected.expect_err("nobody").kind(), ErrorKind::WouldBlock);
    }
}

#[cfg(unix)]
mod programs {
    use super::*;
    use nessa_gateway_readers::infrastructure::{Limits, ProgramReader};
    use nessa_gateway_services::infrastructure::LIMITS;
    use std::time::Duration;

    const NONE: &str = r#"{"answer":"found","listeners":[],"more":false}"#;

    async fn is_ended(script: &str, limits: Limits) {
        let folder = tempfile::tempdir().expect("folder");
        let flag = folder.path().join("ran");
        let script =
            format!(r#"[ -e "$1" ] && {{ printf '%s' '{NONE}'; exit; }}; touch "$1"; {script}"#);
        let arguments = vec!["-c".into(), script.clone().into(), "sh".into(), flag.into()];
        let looker = ProgramReader::new("/bin/sh".into(), arguments, limits);
        let area = area_with(Arc::new(looker), folder.path());
        let refused = asked(&area, "ada", HERS).await;
        assert_eq!(code(refused), "services_not_looked_for", "{script}");
        let next = asked(&area, "ada", HERS).await.expect("the next one works");
        assert_eq!(next, json!({ "items": [], "hasMore": false }));
    }

    #[tokio::test]
    async fn spec_foundserver_004_late() {
        let most = Duration::from_millis(500);
        is_ended("sleep 60", Limits { most, ..LIMITS }).await;
    }

    #[tokio::test]
    async fn spec_foundserver_004_crash() {
        is_ended("kill -SEGV $$", LIMITS).await;
    }

    #[tokio::test]
    async fn spec_foundserver_004_flood() {
        is_ended("head -c 3000000 /dev/zero", LIMITS).await;
    }

    #[tokio::test]
    async fn spec_foundserver_004_nonsense() {
        is_ended("echo hello", LIMITS).await;
        is_ended(r#"printf '{"answer":"could_not_look"}'"#, LIMITS).await;
    }
}
