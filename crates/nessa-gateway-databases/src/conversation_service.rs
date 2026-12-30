use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_conversation::application::{
    background_tasks::BackgroundTarget, derived_id, AgentToolRequest, ConversationCaller,
    ConversationError, ConversationService, TerminalOrigin, TerminalPlace,
};
use nessa_conversation_core::ConversationId;
use nessa_gateway_frame::Caller;
use nessa_mcp_servers::application::{BuiltInFuture, BuiltInServer};
use serde_json::Value;
use tokio::sync::watch;

use crate::agent_tools::{self, answer, unavailable, AgentAsk, AgentTurn};
use crate::reading::{Asking, Reading, Who};
use crate::{FoldersOfChats, NoFolder};

const SERVER_NAME: &str = "nessa-databases";

pub struct ServiceFolders(pub Option<Arc<ConversationService>>);

#[async_trait]
impl FoldersOfChats for ServiceFolders {
    async fn folder_for_terminals(
        &self,
        caller: &Caller,
        request_id: &str,
        chat: &ConversationId,
    ) -> Result<PathBuf, NoFolder> {
        let chats = self.0.as_ref().ok_or(NoFolder::Unavailable)?;
        let asks = ConversationCaller {
            organization_id: caller.organization().clone(),
            principal_id: caller.principal().clone(),
            surface_id: caller.credential().as_str().to_owned(),
            action_id: request_id.to_owned(),
            person: None,
        };
        let origin = TerminalOrigin::Conversation(chat.clone());
        match chats.terminal_place(&asks, &origin).await {
            Ok(TerminalPlace::Here { folder }) => Ok(folder),
            Err(ConversationError::EnvironmentNotConfigured) => Err(NoFolder::ChatIsElsewhere),
            Err(ConversationError::NotFound) => Err(NoFolder::NoSuchChat),
            Err(_) => Err(NoFolder::Unavailable),
        }
    }
}

pub struct DatabaseTools {
    reading: Arc<Reading>,
    chats: OnceLock<ConversationService>,
}

impl DatabaseTools {
    pub fn new(reading: Arc<Reading>) -> Arc<Self> {
        Arc::new(Self {
            reading,
            chats: OnceLock::new(),
        })
    }

    pub fn attach(&self, service: ConversationService) {
        assert!(self.chats.set(service).is_ok(), "service wired once");
    }
}

impl BuiltInServer for DatabaseTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["databases/1".into()]
    }

    fn tools(&self) -> Vec<Value> {
        agent_tools::definitions()
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let (reading, chats) = (self.reading.clone(), self.chats.get().cloned());
        let source = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some(chats), Ok(source)) = (chats, source) else {
                return unavailable().into();
            };
            let asked = match AgentAsk::read(&tool, arguments) {
                Ok(asked) => asked,
                Err(why) => return answer(Err(why)).into(),
            };
            let command = derived_id(&(source.to_string(), &call, &tool));
            let names = AgentToolRequest {
                logical: call.clone(),
                command: command.clone(),
            };
            let label = format!("databases.{tool}");
            let admitted = chats
                .admit_agent_tool(source, call, label, None, names, stop.clone())
                .await;
            let source = match admitted {
                Ok(source) => source,
                Err(why) => {
                    tracing::warn!(%tool, ?why, "a database tool was not admitted");
                    return unavailable().into();
                }
            };
            let folder = match chats.command_target(&source).await {
                Some(BackgroundTarget::Local(folder)) => Some(PathBuf::from(folder)),
                Some(BackgroundTarget::Sandbox(_)) | None => None,
            };
            let asking = Asking {
                request: command,
                who: Who::Agent {
                    turn: source.execution().to_owned(),
                },
                chat: source.conversation().clone(),
            };
            let turn = AgentTurn {
                asking,
                folder,
                stop,
            };
            answer(asked.done(&reading, turn).await).into()
        })
    }
}
