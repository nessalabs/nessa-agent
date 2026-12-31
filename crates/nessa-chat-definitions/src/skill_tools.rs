use std::sync::{Arc, OnceLock};

use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_conversation::application::{
    derived_id, AgentToolRequest, ConversationError, ConversationService, SavedStart,
    LOAD_SKILL_TOOL,
};
use nessa_definitions::application::{Definitions, Loaded};
use nessa_definitions::domain::Kind;
use nessa_mcp_servers::application::{BuiltInFuture, BuiltInServer};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::saved_starts::{exact, owner_of};

pub const SERVER_NAME: &str = "nessa-skills";
const LOAD: &str = "load_skill";

pub struct SkillTools {
    definitions: Option<Arc<Definitions>>,
    conversations: OnceLock<ConversationService>,
}

impl SkillTools {
    pub fn new(definitions: Option<Arc<Definitions>>) -> Arc<Self> {
        Arc::new(Self {
            definitions,
            conversations: OnceLock::new(),
        })
    }

    pub fn attach(&self, service: ConversationService) {
        assert!(
            self.conversations.set(service).is_ok(),
            "conversations wired once"
        );
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    name: String,
    path: Option<String>,
    #[serde(default)]
    from: usize,
}

struct Call {
    source: ConversationId,
    call: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
}

fn refused(code: &str, why: &str) -> Value {
    json!({ "error": code, "why": why })
}

fn unavailable() -> Value {
    refused(
        SharedRefusal::Unavailable.code(),
        "The skill can't be read right now. Try once more.",
    )
}

fn not_admitted(why: &ConversationError) -> Value {
    tracing::warn!(?why, "loading a skill was not admitted");
    refused(
        "not_allowed",
        "Skills can be loaded only while a turn of this chat is running.",
    )
}

fn not_among(start: Option<&SavedStart>) -> Value {
    let skills = start.map_or(&[][..], |start| &start.skills);
    let names: Vec<_> = skills.iter().map(|skill| skill.name.as_str()).collect();
    json!({
        "error": "not_found",
        "why": "This chat has no skill of that name.",
        "skills": names,
    })
}

async fn answered(
    service: ConversationService,
    definitions: Arc<Definitions>,
    asked: Call,
) -> Result<Vec<String>, Value> {
    let Asked { name, path, from } = serde_json::from_value(asked.arguments)
        .map_err(|why| refused("invalid_request", &why.to_string()))?;
    let names = AgentToolRequest {
        logical: asked.call.clone(),
        command: derived_id(&(asked.source.to_string(), &asked.call, LOAD)),
    };
    let label = LOAD_SKILL_TOOL.to_owned();
    let admitted = service
        .admit_agent_tool(asked.source, asked.call, label, None, names, asked.stop)
        .await
        .map_err(|why| not_admitted(&why))?;
    let chat = admitted.conversation();
    let start = service.started_with(chat).await;
    let start = start.map_err(|_| unavailable())?;
    let skills = start.as_ref().map_or(&[][..], |start| &start.skills);
    let skill = skills.iter().find(|skill| skill.name == name);
    let (Some(start), Some(skill)) = (&start, skill) else {
        return Err(not_among(start.as_ref()));
    };
    let skill = exact(skill).ok_or_else(unavailable)?;
    let owner = owner_of(start);
    let main = Kind::Skill.file();
    let path = path.as_deref().unwrap_or(main);
    let (part, others) = match definitions.load(&owner, &skill, path, from).await {
        Ok(Loaded::File { part, others }) => (part, others),
        Ok(Loaded::NoSuchPlace) => {
            return Err(refused(
                SharedRefusal::InvalidRequest.code(),
                "This file has no such place. Take the number from the part before.",
            ))
        }
        Ok(Loaded::NoSuchFile(files)) => {
            return Err(json!({
                "error": "not_found",
                "why": "This skill has no such file.",
                "files": files,
            }))
        }
        Err(why) => {
            tracing::warn!(?why, "a skill could not be read");
            return Err(unavailable());
        }
    };
    let mut told = vec![part.text];
    if let Some(next) = part.next {
        told.push(format!(
            "This file goes on. Read the next part with {LOAD}, the path {path} and from {next}."
        ));
    }
    if path == main && from == 0 {
        if !others.is_empty() {
            told.push(format!(
                "This skill has more files. Read one with {LOAD} and its path: {}",
                others.join(", ")
            ));
        }
        let turn = admitted.execution();
        if let Err(why) = definitions.loaded(&chat.to_string(), turn, &skill).await {
            tracing::warn!(?why, "a loaded skill was not counted");
        }
    }
    Ok(told)
}

fn answer(result: Result<Vec<String>, Value>) -> Value {
    let failed = result.is_err();
    let texts = result.unwrap_or_else(|why| vec![why.to_string()]);
    let content = texts.into_iter();
    let content = content.map(|text| json!({"type": "text", "text": text}));
    json!({"isError": failed, "content": content.collect::<Vec<_>>()})
}

impl BuiltInServer for SkillTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["skills/2".into()]
    }

    fn tools(&self) -> Vec<Value> {
        vec![json!({
            "name": LOAD,
            "description": "Read one of this chat's skills: written instructions for one kind of task, picked by the person for this chat. Read it before you start a task it is for, and work the way it says. The answer also names the skill's other files, if it has any; read those the same way, with their path, when the instructions point to them.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {"type": "string", "description": "The skill's name."},
                    "path": {"type": "string", "description": "One of the skill's other files. Leave it out for the instructions."},
                    "from": {"type": "integer", "minimum": 0, "description": "Where to read on in a long file, as the part before said. Leave it out for the beginning."},
                },
                "required": ["name"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        })]
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        _tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let service = self.conversations.get().cloned();
        let definitions = self.definitions.clone();
        let source = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some(service), Some(definitions), Ok(source)) = (service, definitions, source)
            else {
                return answer(Err(unavailable())).into();
            };
            let asked = Call {
                source,
                call,
                arguments,
                stop,
            };
            answer(answered(service, definitions, asked).await).into()
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/skill_tools.rs"]
mod tests;
