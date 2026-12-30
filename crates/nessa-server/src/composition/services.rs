use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

use nessa_conversation::application::{
    background_tasks::BackgroundTarget, derived_id, AgentToolRequest, AgentToolSource,
    ChatServices, CompanionWords, ConversationError, ConversationFuture, ConversationService,
};
use nessa_sdk::search_path::LaunchSearchPath;
use nessa_sdk::sessions::SessionId;
use nessa_services::{
    application::{NotDone, Services, StartRequest, Started, MOST_RUNNING},
    domain::{Actor, Port, Service, ServiceCommand, ServiceName, State},
};
use nessa_services_host::{LogFiles, LoopbackPorts, ShepherdKeeper, SqlServices};
use nessa_session_view::{domain::ConversationId, view::CompanionLends};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};

const SERVER_NAME: &str = "nessa-services";
const START: &str = "start";
const LIST: &str = "list";
const READ_LOG: &str = "read_log";
const STOP: &str = "stop";
const REMOVE: &str = "remove";

pub(super) async fn compose(
    namespace: &Path,
    environment: Vec<(OsString, OsString)>,
    search_path: Arc<dyn LaunchSearchPath>,
) -> Option<Services> {
    let opened = open(namespace.join("services"), environment, search_path).await;
    opened
        .inspect_err(|why| tracing::error!(%why, "services are off this run"))
        .ok()
}

async fn open(
    root: PathBuf,
    environment: Vec<(OsString, OsString)>,
    search_path: Arc<dyn LaunchSearchPath>,
) -> Result<Services, String> {
    nessa_local_storage::create_directory(&root).map_err(|error| error.to_string())?;
    let logs = LogFiles::new(root.join("logs"));
    let records = root.join("kept");
    let keeper = ShepherdKeeper::new(records, logs.clone(), environment, search_path)
        .map_err(|why| format!("{why:?}"))?;
    let store =
        SqlServices::open(&root.join("services.sqlite3")).map_err(|error| error.to_string())?;
    Services::open(
        Arc::new(keeper),
        Arc::new(store),
        Arc::new(LoopbackPorts),
        Arc::new(logs),
    )
    .await
    .map_err(|problem| problem.0)
}

pub(super) struct BesideChats(pub(super) Services);

fn counted(count: usize, word: &str) -> String {
    format!("{count} {word}")
}

fn beside(services: &[Service]) -> Option<CompanionWords> {
    if services.is_empty() {
        return None;
    }
    let states: Vec<_> = services.iter().map(|service| service.run.state()).collect();
    let running = states.iter().filter(|state| !state.is_over()).count();
    let failed = states.iter().filter(|state| fell_over(**state)).count();
    let status = match (running, failed) {
        (0, 0) => "Stopped".to_owned(),
        (0, failed) => counted(failed, "not running"),
        (running, 0) => counted(running, "running"),
        (running, failed) => format!(
            "{}, {}",
            counted(running, "running"),
            counted(failed, "not running")
        ),
    };
    Some(CompanionWords {
        at: Some(marked(services)),
        title: "Services".to_owned(),
        status: Some(status),
        lends: CompanionLends::default(),
    })
}

fn fell_over(state: State) -> bool {
    matches!(state, State::Failed | State::Ended { .. })
}

fn marked(services: &[Service]) -> String {
    let marks: Vec<_> = services
        .iter()
        .map(|service| {
            let run = service.run;
            (
                service.id.as_str(),
                run.number(),
                format!("{:?}", run.state()),
            )
        })
        .collect();
    derived_id(&marks)
}

impl ChatServices for BesideChats {
    fn beside(&self, chat: &ConversationId) -> Option<CompanionWords> {
        beside(&self.0.of_chat(chat))
    }

    fn chat_goes<'a>(&'a self, chat: &'a ConversationId) -> ConversationFuture<'a, ()> {
        Box::pin(async move {
            self.0.chat_goes(chat).await.map_err(|why| {
                tracing::warn!(%chat, ?why, "a deleted chat's services could not be ended");
                ConversationError::Unavailable
            })
        })
    }
}

pub(super) async fn keep_told(services: Services, chats: ConversationService) {
    let mut changes = services.changes();
    for chat in services.standing().into_keys() {
        if let Ok(true) = chats.is_gone(&chat).await {
            if let Err(why) = services.chat_goes(&chat).await {
                tracing::warn!(%chat, ?why, "services of a chat that is gone could not be ended");
            }
        }
    }
    let mut told: HashMap<ConversationId, String> = HashMap::new();
    loop {
        let standing = services.standing();
        let now: HashMap<_, _> = standing
            .iter()
            .map(|(chat, services)| (chat.clone(), marked(services)))
            .collect();
        let chats_seen: HashSet<_> = told.keys().chain(now.keys()).collect();
        for chat in chats_seen {
            if told.get(chat) != now.get(chat) {
                chats.beside_chat_changed(chat);
            }
        }
        told = now;
        if changes.changed().await.is_err() {
            return;
        }
    }
}

pub(super) struct ServiceTools {
    services: Services,
    chats: OnceLock<ConversationService>,
}

impl ServiceTools {
    pub(super) fn new(services: Services) -> Arc<Self> {
        Arc::new(Self {
            services,
            chats: OnceLock::new(),
        })
    }

    pub(super) fn attach(&self, service: ConversationService) {
        assert!(self.chats.set(service).is_ok(), "service wired once");
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartInput {
    name: String,
    command: String,
    port: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NameInput {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoInput {}

#[derive(Debug, PartialEq)]
enum Asked {
    Start {
        name: ServiceName,
        command: ServiceCommand,
        port: Option<Port>,
    },
    List,
    ReadLog(ServiceName),
    Stop(ServiceName),
    Remove(ServiceName),
}

const UNREADABLE: &str = "The arguments could not be read. A name has 1 to 40 characters.";
const UNAVAILABLE: &str = "Services are unavailable for this call.";
const ELSEWHERE: &str = "This chat works on another machine. Services run only on this computer.";

fn asked(tool: &str, arguments: Value) -> Result<Asked, &'static str> {
    let named = |arguments| {
        let NameInput { name } = serde_json::from_value(arguments).map_err(|_| UNREADABLE)?;
        ServiceName::new(&name).map_err(|_| UNREADABLE)
    };
    match tool {
        START => {
            let input: StartInput = serde_json::from_value(arguments).map_err(|_| UNREADABLE)?;
            Ok(Asked::Start {
                name: ServiceName::new(&input.name).map_err(|_| UNREADABLE)?,
                command: ServiceCommand::new(&input.command).map_err(|_| UNREADABLE)?,
                port: match input.port {
                    Some(port) => Some(Port::new(port).map_err(|_| UNREADABLE)?),
                    None => None,
                },
            })
        }
        LIST => serde_json::from_value::<NoInput>(arguments)
            .map(|_| Asked::List)
            .map_err(|_| UNREADABLE),
        READ_LOG => named(arguments).map(Asked::ReadLog),
        STOP => named(arguments).map(Asked::Stop),
        REMOVE => named(arguments).map(Asked::Remove),
        _ => Err(UNREADABLE),
    }
}

fn state_word(state: State) -> &'static str {
    match state {
        State::Starting => "starting",
        State::Running => "running",
        State::Answering => "answering",
        State::Stopping => "stopping",
        State::StillRunning => "still_running",
        State::Stopped { .. } => "stopped",
        State::Ended { .. } => "ended",
        State::Failed => "failed",
    }
}

fn told(service: &Service) -> Value {
    let state = service.run.state();
    let mut told = json!({
        "name": service.name.as_str(),
        "command": service.command.text(),
        "state": state_word(state),
        "run": service.run.number(),
    });
    if let Some(port) = service.port {
        told["port"] = json!(port.number());
        if state == State::Answering {
            told["address"] = json!(format!("http://localhost:{}", port.number()));
        }
    }
    if let State::Stopped { left_over: true } | State::Ended { left_over: true } = state {
        told["leftOver"] = json!("Something it started may still run.");
    }
    told
}

fn not_done(why: &NotDone) -> String {
    match why {
        NotDone::CannotKeepHere => "This computer can't keep a service running.",
        NotDone::PortTaken => "Something answers on that port already, so nothing was started. List the services of this chat, or choose another port.",
        NotDone::AnotherCommandRuns => "A service with this name runs with another command or port. Stop it first, or choose another name.",
        NotDone::IsStopping => "The service with this name is being stopped. Start it when it has stopped.",
        NotDone::TooMany => {
            return format!("This chat runs {MOST_RUNNING} services already, or lists too many. Stop or remove one first.")
        }
        NotDone::ChatIsGoing => "This chat is being deleted.",
        NotDone::NoSuchService => "This chat has no service with that name.",
        NotDone::StillRuns => "It still runs. Stop it, or ask for that again.",
        NotDone::NotRecorded => "Nothing was done, because it could not be written down.",
        NotDone::Unavailable => UNAVAILABLE,
    }
    .to_owned()
}

fn named(
    services: &Services,
    chat: &ConversationId,
    name: &ServiceName,
) -> Result<Service, String> {
    let mut of_chat = services.of_chat(chat).into_iter();
    of_chat
        .find(|service| service.name == *name)
        .ok_or_else(|| not_done(&NotDone::NoSuchService))
}

struct Turn {
    chat: ConversationId,
    by: Actor,
    folder: Option<PathBuf>,
}

async fn turn_of(chats: &ConversationService, source: &AgentToolSource) -> Turn {
    Turn {
        chat: source.conversation().clone(),
        by: Actor::Agent {
            turn: source.execution().to_owned(),
        },
        folder: match chats.command_target(source).await {
            Some(BackgroundTarget::Local(folder)) => Some(PathBuf::from(folder)),
            Some(BackgroundTarget::Sandbox(_)) | None => None,
        },
    }
}

async fn done(services: &Services, turn: Turn, asked: Asked) -> Result<Value, String> {
    let Turn { chat, by, folder } = turn;
    let chat = &chat;
    match asked {
        Asked::Start {
            name,
            command,
            port,
        } => {
            let folder = folder.ok_or(ELSEWHERE)?;
            let start = StartRequest {
                chat: chat.clone(),
                name,
                command,
                folder,
                port,
            };
            let started = services.start(start, by).await;
            let (service, already) = match started.map_err(|why| not_done(&why))? {
                Started::Now(service) => (service, false),
                Started::Already(service) => (service, true),
            };
            let mut told = told(&service);
            told["ranAlready"] = json!(already);
            Ok(told)
        }
        Asked::List => {
            let listed: Vec<_> = services.of_chat(chat).iter().map(told).collect();
            Ok(json!({ "services": listed }))
        }
        Asked::ReadLog(name) => {
            let service = named(services, chat, &name)?;
            let log = services.log(&service.id).await;
            let log = log.map_err(|why| not_done(&why))?;
            Ok(json!({
                "state": state_word(service.run.state()),
                "run": log.run,
                "log": log.text,
                "olderLinesLeftOut": log.cut,
            }))
        }
        Asked::Stop(name) => {
            let service = named(services, chat, &name)?;
            let stopped = services.stop(&service.id, by).await;
            Ok(told(&stopped.map_err(|why| not_done(&why))?))
        }
        Asked::Remove(name) => {
            let service = named(services, chat, &name)?;
            let removed = services.remove(&service.id, by).await;
            removed.map_err(|why| not_done(&why))?;
            Ok(json!({ "removed": name.as_str() }))
        }
    }
}

fn answer(result: Result<Value, String>) -> Value {
    match result {
        Ok(value) => {
            json!({"isError": false, "content": [{"type": "text", "text": value.to_string()}], "structuredContent": value})
        }
        Err(why) => json!({"isError": true, "content": [{"type": "text", "text": why}]}),
    }
}

impl BuiltInServer for ServiceTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["services/1".into()]
    }

    fn tools(&self) -> Vec<Value> {
        let name = json!({"type": "string", "minLength": 1, "maxLength": ServiceName::MAX_CHARACTERS, "description": "What the service is called. A chat has one of each name."});
        let by_name = json!({"type": "object", "properties": {"name": name}, "required": ["name"], "additionalProperties": false});
        vec![
            json!({
                "name": START,
                "description": "Start a development server or another program that should keep running after this turn, such as a web server, a database or a file watcher. Use this instead of a shell command that ends with & or runs in the background: Nessa keeps it running, and the person sees it beside the chat with its log, opens its page and can stop it. It runs in this chat's folder until it is stopped or the chat is deleted. Answers at once, before the program is ready: list says when its port answers. Starting the same one again while it runs changes nothing. It is not started again by itself when it ends. Don't put keys or passwords in the command: it is shown and kept.",
                "inputSchema": {"type": "object", "properties": {
                    "name": name,
                    "command": {"type": "string", "minLength": 1, "maxLength": ServiceCommand::MAX_BYTES, "description": "The shell command. It must stay in the foreground."},
                    "port": {"type": "integer", "minimum": 1, "maximum": 65535, "description": "The port it listens on, when it has one. Refused when something answers there already."},
                }, "required": ["name", "command"], "additionalProperties": false},
                "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": true},
            }),
            json!({
                "name": LIST,
                "description": "The services of this chat, with where each stands: starting, running, answering (its port answers), stopping, still_running (it did not end when asked), stopped, ended (by itself) or failed (it could not start).",
                "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
                "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": READ_LOG,
                "description": "The last lines a service of this chat printed, of its latest run.",
                "inputSchema": by_name.clone(),
                "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": STOP,
                "description": "Stop a service of this chat and wait until its program is gone. It stays on the list with its log.",
                "inputSchema": by_name.clone(),
                "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": REMOVE,
                "description": "Take a service of this chat that is over off the list, with its log.",
                "inputSchema": by_name,
                "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false},
            }),
        ]
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let (services, chats) = (self.services.clone(), self.chats.get().cloned());
        let source = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some(chats), Ok(source)) = (chats, source) else {
                return answer(Err(UNAVAILABLE.to_owned())).into();
            };
            let asked = match asked(&tool, arguments) {
                Ok(asked) => asked,
                Err(why) => return answer(Err(why.to_owned())).into(),
            };
            let names = AgentToolRequest {
                logical: call.clone(),
                command: derived_id(&(source.to_string(), &call, &tool)),
            };
            let label = format!("services.{tool}");
            let admitted = chats
                .admit_agent_tool(source, call, label, None, names, stop)
                .await;
            let source = match admitted {
                Ok(source) => source,
                Err(why) => {
                    tracing::warn!(%tool, ?why, "a service tool was not admitted");
                    return answer(Err(UNAVAILABLE.to_owned())).into();
                }
            };
            let turn = turn_of(&chats, &source).await;
            answer(done(&services, turn, asked).await).into()
        })
    }
}

#[cfg(test)]
#[path = "../../tests/composition/services.rs"]
mod tests;
