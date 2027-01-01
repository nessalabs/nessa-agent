use std::path::PathBuf;

use nessa_conversation_core::ConversationId;
use nessa_services::{
    application::{NotDone, Services, StartRequest, Started, MOST_RUNNING},
    domain::{Actor, Port, Service, ServiceCommand, ServiceName, State},
};
use serde::Deserialize;
use serde_json::{json, Value};

const START: &str = "start";
const LIST: &str = "list";
const READ_LOG: &str = "read_log";
const STOP: &str = "stop";
const REMOVE: &str = "remove";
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
const WHAT_TO_ASK_IT: &str = " When it has an API, also write a few requests to it in a .http file of the project, with ### between them and `# @name` before each: the person sees them beside the chat and can send them.";
const TURNED_OFF: &str = "The person turned Services off here, so nothing was started. Services that already run can still be listed, read and stopped.";
const ELSEWHERE: &str =
    "This chat has no folder on this computer, so no service can run for it here.";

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
        NotDone::ChatIsElsewhere => ELSEWHERE,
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
        NotDone::EndNotRecorded => "It has stopped, but that could not be written down yet. Nessa tries that again.",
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

pub struct AgentTurn {
    pub chat: ConversationId,
    pub by: Actor,
    pub folder: Option<PathBuf>,
}

async fn done(services: &Services, turn: AgentTurn, asked: Asked) -> Result<Value, String> {
    let AgentTurn { chat, by, folder } = turn;
    let chat = &chat;
    match asked {
        Asked::Start {
            name,
            command,
            port,
        } => {
            let Some(folder) = folder else {
                let why = services.refuse_elsewhere(chat.clone(), name, by).await;
                return Err(not_done(&why));
            };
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

pub fn answer(result: Result<Value, String>) -> Value {
    match result {
        Ok(value) => {
            json!({"isError": false, "content": [{"type": "text", "text": value.to_string()}], "structuredContent": value})
        }
        Err(why) => json!({"isError": true, "content": [{"type": "text", "text": why}]}),
    }
}

pub fn unavailable() -> Value {
    answer(Err(UNAVAILABLE.to_owned()))
}

pub struct AgentAsk(Asked);

impl AgentAsk {
    pub fn read(tool: &str, arguments: Value) -> Result<Self, String> {
        asked(tool, arguments).map(Self).map_err(str::to_owned)
    }

    pub fn may_be_done(&self, is_off: bool) -> Result<(), String> {
        match self.0 {
            Asked::Start { .. } if is_off => Err(TURNED_OFF.to_owned()),
            _ => Ok(()),
        }
    }

    pub async fn done(self, services: &Services, turn: AgentTurn) -> Result<Value, String> {
        done(services, turn, self.0).await
    }
}

pub fn definitions(requests: bool) -> Vec<Value> {
    let name = json!({"type": "string", "minLength": 1, "maxLength": ServiceName::MAX_CHARACTERS, "description": "What the service is called. A chat has one of each name."});
    let by_name = json!({"type": "object", "properties": {"name": name}, "required": ["name"], "additionalProperties": false});
    vec![
        json!({
            "name": START,
            "description": format!("Start a development server or another program that should keep running after this turn, such as a web server, a database or a file watcher. Use this instead of a shell command that ends with & or runs in the background: Nessa keeps it running, and the person sees it beside the chat with its log, opens its page and can stop it. It runs in this chat's folder until it is stopped or the chat is deleted. Answers at once, before the program is ready: list says when its port answers.{} Starting the same one again while it runs changes nothing. It is not started again by itself when it ends. Don't put keys or passwords in the command: it is shown and kept.", if requests { WHAT_TO_ASK_IT } else { "" }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_services::domain::{Run, ServiceId};

    #[test]
    fn spec_projtools_004_turned_off_starts_nothing_and_still_stops_what_runs() {
        let start = json!({"name": "web", "command": "pnpm dev"});
        let web = json!({"name": "web"});
        let refused = |tool, arguments, is_off| {
            let ask = AgentAsk::read(tool, arguments).unwrap();
            ask.may_be_done(is_off).is_err()
        };
        assert!(refused(START, start.clone(), true));
        assert!(!refused(START, start, false));
        assert!(!refused(LIST, json!({}), true));
        for tool in [READ_LOG, STOP, REMOVE] {
            assert!(!refused(tool, web.clone(), true), "{tool}");
        }
    }

    #[test]
    fn spec_projtools_004_an_agent_hears_of_requests_only_where_the_person_sees_them() {
        let start = |requests| definitions(requests)[0]["description"].to_string();
        assert!(start(true).contains(".http"));
        assert!(!start(false).contains(".http"));
        assert_eq!(definitions(true)[1..], definitions(false)[1..]);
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
            id: ServiceId::read("00000000-0000-4000-8000-00000000000a").unwrap(),
            chat: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
            name: ServiceName::new(name).unwrap(),
            command: ServiceCommand::new("pnpm dev").unwrap(),
            folder: "/project".into(),
            port: Some(Port::new(5173).unwrap()),
            run: Run::saved(1, state),
            started_at: std::time::UNIX_EPOCH,
        }
    }

    #[test]
    fn an_agent_is_told_the_address_only_while_it_answers() {
        let answering = told(&service("web", State::Answering));
        assert_eq!(answering["address"], "http://localhost:5173");
        assert_eq!(told(&service("web", State::Running)).get("address"), None);
    }
}
