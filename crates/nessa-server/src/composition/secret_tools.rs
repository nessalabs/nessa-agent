use crate::conversation::application::background_tasks::{BackgroundRunner, BackgroundTarget};
use crate::conversation::application::{
    derived_id, AgentToolRequest, AgentToolSource, ConversationService, ViewWrite,
};
use crate::conversation::domain::{
    BackgroundCommand, TaskCause, TaskInitiator, TaskOutcome, TaskStop,
};
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};
use nessa_away::LentKey;
use nessa_gateway_machines::named_secrets::{
    application::{NamedSecrets, SecretError, Turn},
    domain::{SecretName, SecretValue, ServiceName},
};
use nessa_sdk::sessions::{SessionId, ViewBody};
use nessa_session_view::agent_view::{self, KeyAsk, ViewContent, MAX_VIEW_LINE_CHARS};
use nessa_session_view::domain::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::sync::{Arc, OnceLock};
use tokio::sync::watch;
use zeroize::Zeroizing;

const SERVER_NAME: &str = "nessa-secrets";
const LIST: &str = "list_secrets";
const RUN: &str = "run_with_secrets";
const ASK: &str = "ask_for_secret";
const LIST_ADMITTED_AS: &str = "secrets.list";
const RUN_ADMITTED_AS: &str = "secrets.use";
const ASK_ADMITTED_AS: &str = "secrets.ask";
const MOST_AT_ONCE: usize = 8;
const USUAL_SECONDS: u64 = 120;
const MOST_SECONDS: u64 = 600;

type Environment = Vec<(OsString, OsString)>;
type Runners = Box<dyn Fn(Environment) -> Arc<dyn BackgroundRunner> + Send + Sync>;

pub(super) struct SecretTools {
    secrets: Arc<NamedSecrets>,
    attached: OnceLock<(ConversationService, Arc<Runners>)>,
}

impl SecretTools {
    pub(super) fn new(secrets: Arc<NamedSecrets>) -> Arc<Self> {
        Arc::new(Self {
            secrets,
            attached: OnceLock::new(),
        })
    }

    #[cfg(unix)]
    pub(super) fn attach(&self, service: ConversationService, runners: Runners) {
        assert!(
            self.attached.set((service, Arc::new(runners))).is_ok(),
            "attached wired once"
        );
    }
}

#[derive(Debug, Eq, PartialEq)]
struct Refused(String);

fn refused(why: &str) -> Refused {
    Refused(why.to_owned())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListInput {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunInput {
    secrets: Vec<String>,
    command: String,
    seconds: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskInput {
    name: String,
    service: String,
    why: String,
}

#[derive(Debug)]
enum Request {
    List,
    Ask(Box<ViewContent>),
    Run {
        names: Vec<SecretName>,
        command: BackgroundCommand,
    },
}

fn parsed(tool: &str, arguments: Value) -> Result<Request, Refused> {
    let invalid = |_| refused("invalid_request");
    match tool {
        LIST => {
            let ListInput {} = serde_json::from_value(arguments).map_err(invalid)?;
            Ok(Request::List)
        }
        ASK => {
            let AskInput { name, service, why } =
                serde_json::from_value(arguments).map_err(invalid)?;
            let name = SecretName::new(name).ok_or_else(|| refused("invalid_name"))?;
            let service = ServiceName::new(service).ok_or_else(|| refused("invalid_service"))?;
            let ask = KeyAsk {
                name: name.as_str().to_owned(),
                service: service.into(),
                why,
            };
            let asked = agent_view::asking_for_key(ask).map_err(|_| refused("invalid_why"))?;
            Ok(Request::Ask(Box::new(asked)))
        }
        RUN => {
            let input: RunInput = serde_json::from_value(arguments).map_err(invalid)?;
            let mut names = Vec::new();
            for name in input.secrets {
                let name = name.strip_prefix('$').unwrap_or(&name);
                let name = SecretName::new(name).ok_or_else(|| refused("invalid_name"))?;
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            if !(1..=MOST_AT_ONCE).contains(&names.len()) {
                return Err(refused("invalid_request: name one to eight secrets"));
            }
            let seconds = input.seconds.unwrap_or(USUAL_SECONDS);
            if !(1..=MOST_SECONDS).contains(&seconds) {
                return Err(refused("invalid_seconds"));
            }
            let command = BackgroundCommand::new(input.command, seconds)
                .map_err(|_| refused("invalid_command"))?;
            Ok(Request::Run { names, command })
        }
        _ => Err(refused("invalid_request")),
    }
}

fn why(name: &SecretName, error: SecretError) -> Refused {
    let name = name.as_str();
    Refused(match error {
        SecretError::NotFound | SecretError::NotAllowed => format!(
            "secret_not_here: this chat has no secret named {name}. Ask the person for it with {ASK}, and end your turn."
        ),
        SecretError::VaultLocked => format!(
            "vault_locked: {name} may be in the person's vault, which is locked. Ask for it with {ASK}, where they can unlock the vault or give the key, and end your turn."
        ),
        _ => "unavailable: nothing ran".to_owned(),
    })
}

async fn list(secrets: &NamedSecrets, turn: Turn<'_>) -> Result<Value, Refused> {
    let (usable, vault_locked) = secrets
        .usable(turn)
        .await
        .map_err(|_| refused("unavailable"))?;
    let usable: Vec<Value> = usable
        .iter()
        .map(|one| {
            let service = one.service.as_ref().map(|service| service.as_str());
            json!({ "name": one.name.as_str(), "service": service })
        })
        .collect();
    Ok(json!({ "secrets": usable, "vaultLocked": vault_locked }))
}

async fn ask(
    service: &ConversationService,
    admitted: &AgentToolSource,
    call: &str,
    asked: ViewContent,
) -> Result<Value, Refused> {
    let body = serde_json::to_string(&asked).map_err(|_| refused("unavailable"))?;
    let body = ViewBody::new(body).map_err(|_| refused("unavailable"))?;
    let shown = service
        .agent_record_view(admitted, call, ViewWrite::Show(body))
        .await
        .map_err(|error| refused(error.code()))?;
    Ok(json!({
        "viewId": shown.view.to_string(),
        "revision": shown.revision,
        "state": "asked",
    }))
}

async fn take_all(
    secrets: &NamedSecrets,
    names: Vec<SecretName>,
    turn: Turn<'_>,
) -> Result<Vec<(SecretName, SecretValue)>, Refused> {
    let mut taken = Vec::with_capacity(names.len());
    for name in names {
        match secrets.take(&name, turn).await {
            Ok(value) => taken.push((name, value)),
            Err(error) => {
                let _ = end_all(secrets, &taken, turn, Err("not_run")).await;
                return Err(why(&name, error));
            }
        }
    }
    Ok(taken)
}

async fn end_all(
    secrets: &NamedSecrets,
    taken: &[(SecretName, SecretValue)],
    turn: Turn<'_>,
    ended: Result<(), &'static str>,
) -> Result<(), Refused> {
    let mut recorded = Ok(());
    for (name, _) in taken {
        recorded = recorded.and(secrets.used(name, turn, ended).await);
    }
    recorded.map_err(|_| {
        refused("unrecorded: how this command ended is not on record, so its output is not shown. It may have run. Ask the person before running it again.")
    })
}

fn stopping(
    mut stop: watch::Receiver<bool>,
    turn: Turn<'_>,
) -> (
    watch::Receiver<Option<TaskStop>>,
    tokio::task::JoinHandle<()>,
) {
    let initiator = TaskInitiator::new(
        turn.who.to_owned(),
        SERVER_NAME.to_owned(),
        turn.request.to_owned(),
    );
    let asked = initiator.ok().map(|initiator| TaskStop::Requested {
        execution: turn.request.into(),
        initiator,
    });
    let already = *stop.borrow();
    let (told, tell) = watch::channel(asked.clone().filter(|_| already));
    let task = tokio::spawn(async move {
        let stopped = tokio::select! {
            stopped = stop.wait_for(|stop| *stop) => stopped.is_ok(),
            () = told.closed() => false,
        };
        if stopped {
            let _ = told.send(asked);
        }
        told.closed().await;
    });
    (tell, task)
}

async fn run(
    secrets: &NamedSecrets,
    runners: &Runners,
    target: BackgroundTarget,
    names: Vec<SecretName>,
    command: BackgroundCommand,
    turn: Turn<'_>,
    stop: watch::Receiver<bool>,
) -> Result<Value, Refused> {
    let taken = take_all(secrets, names, turn).await?;
    let mut hidden = Vec::with_capacity(taken.len());
    let mut environment = Environment::new();
    for (name, value) in &taken {
        let Some(key) = LentKey::new(Zeroizing::new(value.expose().to_owned())) else {
            let _ = end_all(secrets, &taken, turn, Err("not_run")).await;
            return Err(refused("unavailable: nothing ran"));
        };
        environment.push((name.as_str().into(), key.expose().into()));
        hidden.push(key);
    }
    let runner = runners(environment);
    let (stop_rx, stop_task) = stopping(stop, turn);
    let outcome = runner.run(command, target, stop_rx).await;
    stop_task.abort();
    let ended = match outcome.cause {
        TaskCause::Exited => Ok(()),
        TaskCause::Cancelled => Err("cancelled"),
        TaskCause::TimedOut => Err("timed_out"),
        TaskCause::SpawnFailed => Err("not_started"),
        TaskCause::WorkerFailed | TaskCause::Interrupted => Err("unsure"),
    };
    end_all(secrets, &taken, turn, ended).await?;
    Ok(shown(outcome, &hidden))
}

fn shown(outcome: TaskOutcome, hidden: &[LentKey]) -> Value {
    let ended = match outcome.cause {
        TaskCause::Exited => "exited",
        TaskCause::Cancelled => "cancelled",
        TaskCause::TimedOut => "timed_out",
        TaskCause::SpawnFailed => "not_started",
        TaskCause::WorkerFailed | TaskCause::Interrupted => "unsure",
    };
    let mut shown = json!({
        "ended": ended,
        "code": outcome.exit_code,
        "stdout": outcome.stdout,
        "stderr": outcome.stderr,
        "omittedBytes": outcome.omitted_bytes,
    });
    if let Some(error) = outcome.error {
        shown["error"] = json!(error);
    }
    for key in hidden {
        key.hide_in(&mut shown);
    }
    shown
}

async fn answered(
    tools: (ConversationService, Arc<Runners>),
    secrets: Arc<NamedSecrets>,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, Refused> {
    let (service, runners) = tools;
    let request = parsed(&tool, arguments)?;
    let command = derived_id(&(source.to_string(), &call, &tool));
    let admitted_as = match request {
        Request::List => LIST_ADMITTED_AS,
        Request::Ask(_) => ASK_ADMITTED_AS,
        Request::Run { .. } => RUN_ADMITTED_AS,
    };
    let asked = AgentToolRequest {
        logical: call.clone(),
        command: command.clone(),
    };
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            admitted_as.to_owned(),
            None,
            asked,
            stop.clone(),
        )
        .await
        .map_err(|_| refused("not_allowed: secrets are for a turn that the person started"))?;
    let chat = admitted.conversation().to_string();
    let turn = Turn {
        request: &command,
        who: admitted.asked_of().as_str(),
        chat: &chat,
    };
    match request {
        Request::List => list(&secrets, turn).await,
        Request::Ask(asked) => {
            on_this_computer(service.command_target(&admitted).await)?;
            ask(&service, &admitted, &call, *asked).await
        }
        Request::Run { names, command } => {
            let target = on_this_computer(service.command_target(&admitted).await)?;
            run(&secrets, &runners, target, names, command, turn, stop).await
        }
    }
}

fn on_this_computer(target: Option<BackgroundTarget>) -> Result<BackgroundTarget, Refused> {
    match target {
        Some(here @ BackgroundTarget::Local(_)) => Ok(here),
        _ => Err(refused(
            "elsewhere: a secret is used only by a chat that works in a folder on this computer",
        )),
    }
}

impl BuiltInServer for SecretTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["secrets/1".into()]
    }

    fn person_credentials(&self) -> bool {
        true
    }

    fn tools(&self) -> Vec<Value> {
        vec![
            json!({
                "name": LIST,
                "description": "The names of the API keys and other secrets the person gave this chat. A message that says $NAME of one means it. Ask for one that is missing with ask_for_secret. Their values are never shown.",
                "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
                "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": ASK,
                "description": "Ask the person for an API key or another secret this chat lacks. It shows a small card where they give the key, or say not now; you never see the value, so never ask them to paste it to you. Ask when a command needs one that list_secrets does not have, then end your turn: their answer comes as their next message. Use the key with run_with_secrets. Not for a key you can do without, and once for each key.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": {"type": "string", "minLength": 1, "maxLength": SecretName::LONGEST, "pattern": "^[A-Z][A-Z0-9_]*$", "description": "The name the program reads it by, such as STRIPE_SECRET_KEY."},
                        "service": {"type": "string", "minLength": 1, "maxLength": ServiceName::LONGEST, "description": "Whose key it is, such as Stripe."},
                        "why": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_LINE_CHARS, "description": "What you need it for, in a few words the person understands. Never a key."},
                    },
                    "required": ["name", "service", "why"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
            }),
            json!({
                "name": RUN,
                "description": "Run a bash command in this chat's folder with secrets in its environment, each under its own name, and wait for its end. Write \"$NAME\" in the command, or let the program read it from its environment. Your ordinary shell does not have them. The values are hidden in what comes back. Do not write them to files or print them.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "secrets": {"type": "array", "minItems": 1, "maxItems": MOST_AT_ONCE, "items": {"type": "string"}, "description": "The names the command needs, such as ELEVENLABS_API_KEY."},
                        "command": {"type": "string", "minLength": 1, "maxLength": BackgroundCommand::MAX_BYTES},
                        "seconds": {"type": "integer", "minimum": 1, "maximum": MOST_SECONDS, "description": "How long it may take; 120 when left out."},
                    },
                    "required": ["secrets", "command"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": true},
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
        let tools = self.attached.get().cloned();
        let secrets = self.secrets.clone();
        let source = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some(tools), Ok(source)) = (tools, source) else {
                return answer(Err(refused("unavailable"))).into();
            };
            let working = answered(tools, secrets, source, call, tool, arguments, stop);
            let done = tokio::spawn(working).await;
            answer(done.unwrap_or_else(|_| Err(refused("unavailable")))).into()
        })
    }
}

fn answer(result: Result<Value, Refused>) -> Value {
    match result {
        Ok(value) => {
            json!({"isError": false, "content": [{"type": "text", "text": value.to_string()}], "structuredContent": value})
        }
        Err(Refused(why)) => {
            json!({"isError": true, "content": [{"type": "text", "text": why}]})
        }
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/composition/secret_tools.rs"]
mod tests;
