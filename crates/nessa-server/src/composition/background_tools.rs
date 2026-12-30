use crate::conversation::{
    application::{
        background_tasks::{
            BackgroundCallMatcher, BackgroundRecord, BackgroundTaskError, BACKGROUND_SERVER,
            BACKGROUND_START,
        },
        AgentToolRequest, ConversationService,
    },
    domain::{BackgroundCommand, BackgroundTaskId, ChatSetup, SetupStands, WAIT_FOR_SETUP},
};
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};
use nessa_sdk::sessions::SessionId;
use nessa_session_view::domain::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::sync::watch;

const LONGEST_WAIT_FOR_SETUP: Duration = Duration::from_secs(45);

pub(super) struct BackgroundTools {
    service: OnceLock<ConversationService>,
}
impl BackgroundTools {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            service: OnceLock::new(),
        })
    }
    pub(super) fn attach(&self, service: ConversationService) {
        assert!(self.service.set(service).is_ok(), "service wired once");
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Start {
    task_id: String,
    command: String,
    timeout_seconds: Option<u64>,
}
impl Start {
    fn validated(self) -> Result<(BackgroundTaskId, BackgroundCommand), BackgroundTaskError> {
        Ok((
            BackgroundTaskId::new(self.task_id).map_err(|_| BackgroundTaskError::InvalidInput)?,
            BackgroundCommand::new(
                self.command,
                self.timeout_seconds
                    .unwrap_or(BackgroundCommand::DEFAULT_TIMEOUT_SECONDS),
            )
            .map_err(|_| BackgroundTaskError::InvalidInput)?,
        ))
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Task {
    task_id: String,
}

pub(super) struct Arguments;
#[derive(Deserialize)]
#[serde(untagged)]
enum ObservedInput {
    Arguments(Start),
    Envelope(McpInput),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct McpInput {
    server: String,
    tool: String,
    arguments: Start,
}
impl ObservedInput {
    fn arguments(self) -> Option<Start> {
        match self {
            Self::Arguments(arguments) => Some(arguments),
            Self::Envelope(input)
                if input.server == BACKGROUND_SERVER && input.tool == BACKGROUND_START =>
            {
                Some(input.arguments)
            }
            Self::Envelope(_) => None,
        }
    }
}
impl BackgroundCallMatcher for Arguments {
    fn matches(
        &self,
        arguments: &str,
        task: &BackgroundTaskId,
        command: &BackgroundCommand,
    ) -> bool {
        serde_json::from_str::<ObservedInput>(arguments)
            .ok()
            .and_then(ObservedInput::arguments)
            .and_then(|a| a.validated().ok())
            .is_some_and(|(id, request)| &id == task && &request == command)
    }
}
impl BuiltInServer for BackgroundTools {
    fn name(&self) -> &str {
        BACKGROUND_SERVER
    }
    fn configuration(&self) -> Vec<String> {
        vec!["background-tasks".into()]
    }
    fn skills(&self) -> Option<&nessa_sdk::mcp_skills::SkillCatalog> {
        static SKILLS: std::sync::OnceLock<nessa_sdk::mcp_skills::SkillCatalog> =
            std::sync::OnceLock::new();
        Some(SKILLS.get_or_init(|| {
            use nessa_sdk::mcp_skills::{SkillCatalog, SkillDefinition, SkillFile};
            SkillCatalog::new(vec![SkillDefinition {
                skill_path: "nessa-background".to_owned(),
                files: vec![SkillFile::markdown(
                    "SKILL.md",
                    "---\n\
name: nessa-background\n\
description: Start, inspect, and cancel long-running background shell tasks whose completion resumes the conversation.\n\
---\n\n\
# Managing background shell tasks\n\n\
1. Use `start` with a stable `taskId` when a command should run asynchronously without blocking the current turn. Reuse the same `taskId`, command, and timeout only to recover from a lost reply.\n\
2. Do not poll `status` in a loop: task completion automatically continues the session with the outcome.\n\
3. When Nessa says it is getting this worktree ready, call `wait_for_setup` before you build or test, and call it again while it says `running`.\n\
4. Call `status` only when you need to inspect retained output mid-run, and `cancel` to stop an active task cleanly.\n",
                )],
            }])
            .expect("built-in nessa-background skill catalog is valid")
        }))
    }
    fn tools(&self) -> Vec<Value> {
        let id = json!({"type":"string", "minLength":BackgroundTaskId::MIN_CHARACTERS, "maxLength":BackgroundTaskId::MAX_CHARACTERS, "pattern":BackgroundTaskId::PATTERN, "description":"Choose a stable task identity. Reuse it with the same command and timeout to recover the original task after a lost reply; choose a new identity to run again."});
        vec![
            json!({"name":BACKGROUND_START, "description":"Run a shell command in this conversation's workspace without waiting for it to finish. Returns the task identity; completion automatically continues this session with the outcome. The existing tool row tracks the command until it ends. Use ordinary shell execution when you want the current call to wait for the result. A background task survives this agent's idle parking, but does not restart after gateway interruption. Cloud commands run in the thread’s VM under Shepherd; other remote workspaces are unsupported.", "inputSchema":{"type":"object", "properties":{"taskId":id, "command":{"type":"string", "minLength":1, "maxLength":BackgroundCommand::MAX_BYTES}, "timeoutSeconds":{"type":"integer", "minimum":1, "maximum":BackgroundCommand::MAX_TIMEOUT_SECONDS, "default":BackgroundCommand::DEFAULT_TIMEOUT_SECONDS}}, "required":["taskId","command"], "additionalProperties":false}, "annotations":{"readOnlyHint":false,"destructiveHint":true,"openWorldHint":true}}),
            json!({"name":"status", "description":"Read a background task's current state and retained terminal output. Completion arrives automatically; this operation does not arrange another notification.", "inputSchema":{"type":"object", "properties":{"taskId":id}, "required":["taskId"], "additionalProperties":false}, "annotations":{"readOnlyHint":true,"openWorldHint":false}}),
            json!({"name":"cancel", "description":"Request cancellation of this conversation's background task. The same original tool row settles when process cleanup finishes. Cancelling a terminal task preserves its outcome.", "inputSchema":{"type":"object", "properties":{"taskId":id}, "required":["taskId"], "additionalProperties":false}, "annotations":{"readOnlyHint":false,"destructiveHint":true,"openWorldHint":false}}),
            json!({"name":WAIT_FOR_SETUP, "description":"Wait until Nessa has got this conversation's own worktree ready, such as its packages installed. Returns within a minute; call it again while the state is running. The state is none when nothing is being set up.", "inputSchema":{"type":"object", "properties":{}, "additionalProperties":false}, "annotations":{"readOnlyHint":true,"openWorldHint":false}}),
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
        let service = self.service.get().cloned();
        let conversation = ConversationId::new(session.as_str());
        if tool == WAIT_FOR_SETUP {
            return Box::pin(async move {
                let waited = match (service, conversation) {
                    (Some(service), Ok(conversation)) => {
                        wait_for_setup(&service, conversation, call, &arguments, stop).await
                    }
                    _ => Err(SETUP_UNAVAILABLE),
                };
                match waited {
                    Ok(result) => json!({"isError":false,"content":[{"type":"text","text":result.to_string()}],"structuredContent":result}).into(),
                    Err(why) => json!({"isError":true,"content":[{"type":"text","text":why}]}).into(),
                }
            });
        }
        Box::pin(async move {
            let result = async {
                let service = service.ok_or(BackgroundTaskError::Unavailable)?;
                let conversation = conversation.map_err(|_| BackgroundTaskError::InvalidInput)?;
                if tool == BACKGROUND_START {
                    let (task, command) = serde_json::from_value::<Start>(arguments)
                        .map_err(|_| BackgroundTaskError::InvalidInput)?
                        .validated()?;
                    return service
                        .start_background_task(conversation, call, task, command, stop)
                        .await;
                }
                if tool != "status" && tool != "cancel" {
                    return Err(BackgroundTaskError::InvalidInput);
                }
                let task = serde_json::from_value::<Task>(arguments)
                    .map_err(|_| BackgroundTaskError::InvalidInput)?;
                let task = BackgroundTaskId::new(task.task_id)
                    .map_err(|_| BackgroundTaskError::InvalidInput)?;
                let source = service
                    .admit_agent_tool(
                        conversation,
                        call,
                        format!("background.{tool}"),
                        None,
                        AgentToolRequest {
                            logical: task.as_str().into(),
                            command: format!("background-{tool}-{}", task.as_str()),
                        },
                        stop,
                    )
                    .await
                    .map_err(|_| BackgroundTaskError::Unavailable)?;
                if tool == "status" {
                    service.background_task(&source, &task).await
                } else {
                    service.cancel_background_task(&source, &task).await
                }
            }
            .await;
            match result {
                Ok(record) => {
                    let result = render(&record);
                    json!({"isError":false,"content":[{"type":"text","text":result.to_string()}],"structuredContent":result}).into()
                }
                Err(error) => {
                    json!({"isError":true,"content":[{"type":"text","text":error_text(&error)}]})
                        .into()
                }
            }
        })
    }
}
const SETUP_UNAVAILABLE: &str = "How far the setup of this worktree is can't be read now.";

async fn wait_for_setup(
    service: &ConversationService,
    conversation: ConversationId,
    call: String,
    arguments: &Value,
    mut stop: watch::Receiver<bool>,
) -> Result<Value, &'static str> {
    if arguments.as_object().is_none_or(|given| !given.is_empty()) {
        return Err("This tool takes no arguments.");
    }
    let asked = AgentToolRequest {
        logical: WAIT_FOR_SETUP.into(),
        command: format!("background-{WAIT_FOR_SETUP}"),
    };
    let kind = format!("background.{WAIT_FOR_SETUP}");
    let admitted =
        service.admit_agent_tool(conversation.clone(), call, kind, None, asked, stop.clone());
    admitted.await.map_err(|_| SETUP_UNAVAILABLE)?;
    let waits = service.wait_for_setup(&conversation, LONGEST_WAIT_FOR_SETUP);
    tokio::select! {
        setup = waits => Ok(render_setup(setup.map_err(|_| SETUP_UNAVAILABLE)?.as_ref())),
        true = async { stop.wait_for(|stop| *stop).await.is_ok() } => Err("Stopped waiting."),
    }
}
fn render_setup(setup: Option<&ChatSetup>) -> Value {
    let Some(setup) = setup else {
        return json!({"state":"none"});
    };
    let state = match setup.stands {
        SetupStands::Asks => "none",
        SetupStands::Running { .. } => "running",
        SetupStands::Done => "done",
        SetupStands::Failed { .. } => "failed",
    };
    json!({"state":state,"commands":setup.commands,"about":setup.told()})
}
fn render(record: &BackgroundRecord) -> Value {
    let outcome = record.lifecycle.outcome();
    json!({"taskId":record.id.as_str(),"state":if outcome.is_some() {"finished"} else if record.lifecycle.stop().is_some() {"stopping"} else {"running"},"outcome":outcome.map(|o| json!({"cause":format!("{:?}",o.cause),"exitCode":o.exit_code,"signal":o.signal,"cleanupVerified":o.cleanup_verified,"stdout":o.stdout,"stderr":o.stderr,"omittedBytes":o.omitted_bytes,"outputComplete":o.output_complete,"error":o.error}))})
}
fn error_text(error: &BackgroundTaskError) -> &'static str {
    match error {
        BackgroundTaskError::InvalidInput => "Invalid background task arguments.",
        BackgroundTaskError::Conflict => "This task identity already names a different request. Reuse its original command and timeout, or choose a new task identity.",
        BackgroundTaskError::NotFound => "No such background task in this conversation.",
        BackgroundTaskError::Capacity => "Background task capacity is full. Running tasks, undelivered outcomes and unconfirmed cleanup retain capacity.",
        BackgroundTaskError::UnsupportedEnvironment => "Background commands require a local or cloud workspace; this conversation's environment is unsupported.",
        BackgroundTaskError::UnobservedCall => "The native tool call could not be identified uniquely. No command was started. Retry with the same task identity.",
        BackgroundTaskError::Storage => "The background task record could not be committed. Retry with the same task identity to recover any accepted task.",
        BackgroundTaskError::CleanupUnverified | BackgroundTaskError::CleanupIncomplete(_) => "Process cleanup could not be confirmed. The original outcome and ownership evidence are retained.",
        BackgroundTaskError::Unavailable => "Background tasks are unavailable for this call.",
    }
}

#[cfg(test)]
#[path = "../../tests/composition/background_tools.rs"]
mod tests;
