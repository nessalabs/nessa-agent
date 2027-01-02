use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_conversation::application::{
    background_tasks::BackgroundTarget, derived_id, AgentToolRequest, AgentToolSource,
    ConversationService,
};
use nessa_conversation::domain::ProjectTool;
use nessa_conversation_core::ConversationId;
use nessa_mcp_servers::application::{BuiltInFuture, BuiltInServer, OfferedFuture};
use nessa_services::application::{Places, Services};
use nessa_services::domain::Actor;
use serde_json::Value;
use tokio::sync::watch;

use crate::agent_tools::{self, answer, unavailable, AgentAsk, AgentTurn};
use crate::beside_chats::keep_told;

const SERVER_NAME: &str = "nessa-services";

struct ChatPlaces(ConversationService);

#[async_trait::async_trait]
impl Places for ChatPlaces {
    async fn works_here(&self, chat: &ConversationId) -> Option<bool> {
        self.0.runs_programs_here(chat).await.ok()
    }
}

pub struct ServiceTools {
    services: Services,
    chats: OnceLock<ConversationService>,
}

impl ServiceTools {
    pub fn new(services: Services) -> Arc<Self> {
        Arc::new(Self {
            services,
            chats: OnceLock::new(),
        })
    }

    pub fn attach(&self, service: ConversationService) {
        self.services.attach(Arc::new(ChatPlaces(service.clone())));
        assert!(self.chats.set(service).is_ok(), "service wired once");
    }

    pub async fn keep_told(self: Arc<Self>, chats: ConversationService) {
        keep_told(&self.services, &chats).await;
    }
}

async fn turn_of(chats: &ConversationService, source: &AgentToolSource) -> AgentTurn {
    AgentTurn {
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

impl BuiltInServer for ServiceTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["services/1".into()]
    }

    fn tools(&self) -> Vec<Value> {
        agent_tools::definitions(true)
    }

    fn offered(&self, session: &SessionId) -> OfferedFuture {
        let (chats, all) = (self.chats.get().cloned(), self.tools());
        let chat = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some(chats), Ok(chat)) = (chats, chat) else {
                return all;
            };
            let told = chats.tools_to_tell(&chat).await;
            if told.is_off(ProjectTool::Services) {
                return Vec::new();
            }
            agent_tools::definitions(!told.is_off(ProjectTool::Api))
        })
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
                return unavailable().into();
            };
            let asked = match AgentAsk::read(&tool, arguments) {
                Ok(asked) => asked,
                Err(why) => return answer(Err(why)).into(),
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
                    return unavailable().into();
                }
            };
            let Ok(told) = chats.tools_told(source.conversation()).await else {
                return unavailable().into();
            };
            if let Err(why) = asked.may_be_done(told.is_off(ProjectTool::Services)) {
                return answer(Err(why)).into();
            }
            let turn = turn_of(&chats, &source).await;
            answer(asked.done(&services, turn).await).into()
        })
    }
}
