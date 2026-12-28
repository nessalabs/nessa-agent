#[cfg(unix)]
use crate::conversation::application::{
    ConversationError, ConversationFuture, KeptCompanion, LentToolNames,
};
use crate::mcp_servers::application::{
    BuiltInFuture, BuiltInServer, LentToolAnswer, LentToolInputWords, LentToolUse, LentToolWords,
    LentToolsListed, LENT_TOOLS_SERVER, LIST_LENT_TOOLS, USE_LENT_TOOL,
};
#[cfg(unix)]
use nessa_app_package::LentToolPolicyEvaluator;
#[cfg(unix)]
use nessa_gateway::product::lent_tools::lent_beside;
use nessa_gateway::product::lent_tools::{Lent, LentTools, UseRefused};
#[cfg(unix)]
use nessa_installed_apps::application::InstalledApps;
use nessa_sdk::sessions::SessionId;
use nessa_session_view::domain::ConversationId;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use tokio::sync::watch;

pub(super) struct LentToolsServer {
    lent: OnceLock<LentTools>,
}

impl LentToolsServer {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            lent: OnceLock::new(),
        })
    }

    pub(super) fn attach(&self, lent: LentTools) {
        assert!(self.lent.set(lent).is_ok(), "lent wired once");
    }
}

#[cfg(unix)]
pub(super) struct LentNames {
    pub(super) apps: Arc<InstalledApps>,
    pub(super) policy: Arc<dyn LentToolPolicyEvaluator>,
    pub(super) command: String,
}

#[cfg(unix)]
impl LentToolNames for LentNames {
    fn command(&self) -> &str {
        &self.command
    }

    fn names<'a>(&'a self, standing: &'a [KeptCompanion]) -> ConversationFuture<'a, Vec<String>> {
        Box::pin(async move {
            let lent = lent_beside(&self.apps, self.policy.as_ref(), standing.to_vec())
                .await
                .map_err(|_| ConversationError::Unavailable)?;
            Ok(lent.into_iter().map(|one| one.name).collect())
        })
    }
}

#[derive(Debug, Eq, PartialEq)]
struct Refused {
    code: String,
    message: String,
}

fn refused(code: &str, message: impl Into<String>) -> Refused {
    Refused {
        code: code.to_owned(),
        message: message.into(),
    }
}

fn not_lent(lent: &[Lent]) -> Refused {
    let names: Vec<_> = lent.iter().map(|one| one.name.as_str()).collect();
    let has = if names.is_empty() {
        "none are lent to it".to_owned()
    } else {
        format!("it has {}", names.join(", "))
    };
    refused("not_lent", format!("this chat has no such tool now, {has}"))
}

impl From<UseRefused> for Refused {
    fn from(refusal: UseRefused) -> Self {
        match refusal {
            UseRefused::NotLent => not_lent(&[]),
            UseRefused::Input(problem) => refused("invalid_input", problem.to_string()),
            UseRefused::Unavailable => refused("unavailable", "Nessa could not do it now"),
            UseRefused::Call { code, message } => Self { code, message },
        }
    }
}

fn shown(lent: &Lent) -> LentToolWords {
    let input = lent.tool.input().iter();
    LentToolWords {
        name: lent.name.clone(),
        description: lent.tool.description().to_owned(),
        input: input
            .map(|(name, input)| LentToolInputWords {
                name: name.clone(),
                kind: input.kind.as_str().to_owned(),
                description: input.description.clone(),
                optional: input.optional,
            })
            .collect(),
    }
}

fn content(answer: impl Serialize) -> Result<Value, Refused> {
    serde_json::to_value(answer).map_err(|_| UseRefused::Unavailable.into())
}

async fn run(
    lent: LentTools,
    chat: ConversationId,
    operation: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, Refused> {
    match operation.as_str() {
        LIST_LENT_TOOLS => {
            let tools = lent.lent_to(&chat).await?;
            content(LentToolsListed {
                tools: tools.iter().map(shown).collect(),
            })
        }
        USE_LENT_TOOL => {
            let asked: LentToolUse = serde_json::from_value(arguments)
                .map_err(|_| refused("invalid_input", "a use names its tool and its input"))?;
            match lent.use_tool(&chat, &asked.name, asked.input, stop).await {
                Ok(answer) => content(LentToolAnswer { answer }),
                Err(UseRefused::NotLent) => Err(not_lent(&lent.lent_to(&chat).await?)),
                Err(refusal) => Err(refusal.into()),
            }
        }
        _ => Err(refused("not_supported", "there is no such operation")),
    }
}

fn answer(result: Result<Value, Refused>) -> Value {
    let (failed, content) = match result {
        Ok(value) => (false, value),
        Err(Refused { code, message }) => (true, json!({"code": code, "message": message})),
    };
    json!({
        "isError": failed,
        "content": [{"type": "text", "text": content.to_string()}],
        "structuredContent": content,
    })
}

impl BuiltInServer for LentToolsServer {
    fn name(&self) -> &str {
        LENT_TOOLS_SERVER
    }

    fn configuration(&self) -> Vec<String> {
        vec!["beside/1".into()]
    }

    fn tools(&self) -> Vec<Value> {
        vec![
            json!({
                "name": LIST_LENT_TOOLS,
                "description": "The tools lent to this chat now.",
                "inputSchema": {"type": "object", "additionalProperties": false},
            }),
            json!({
                "name": USE_LENT_TOOL,
                "description": "Use one tool lent to this chat.",
                "inputSchema": {
                    "type": "object",
                    "properties": {"name": {"type": "string"}, "input": {"type": "object"}},
                    "required": ["name"],
                    "additionalProperties": false,
                },
            }),
        ]
    }

    fn call(
        &self,
        session: &SessionId,
        _call: String,
        operation: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let lent = self.lent.get().cloned();
        let chat = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some(lent), Ok(chat)) = (lent, chat) else {
                return answer(Err(UseRefused::Unavailable.into())).into();
            };
            answer(run(lent, chat, operation, arguments, stop).await).into()
        })
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/composition/lent_tools.rs"]
mod tests;
