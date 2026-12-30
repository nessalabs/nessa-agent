use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::Duration,
};

use nessa_conversation::application::{
    background_tasks::BackgroundTarget, derived_id, AgentToolRequest, AgentToolSource,
    ChatServices, CompanionWords, ConversationError, ConversationFuture, ConversationService,
    Still, StillFuture,
};
use nessa_gateway_machines::agents::application::HostEnvironment;
use nessa_gateway_services::agent_tools::{self, answer, unavailable, AgentAsk, AgentTurn};
use nessa_sdk::search_path::LaunchSearchPath;
use nessa_sdk::sessions::SessionId;
use nessa_services::{
    application::{Places, Services},
    domain::{Actor, Service, State},
};
use nessa_services_host::{LogFiles, LoopbackPorts, ShepherdKeeper, SqlServices};
use nessa_session_view::{domain::ConversationId, view::CompanionLends};
use serde_json::Value;
use tokio::sync::watch;

use super::startup_capture::StartupSearchPath;
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};

const SERVER_NAME: &str = "nessa-services";
const OLD_GATEWAY_GOES_WITHIN: Duration = Duration::from_secs(10);

pub(super) async fn compose(
    namespace: &Path,
    host_environment: Arc<dyn HostEnvironment>,
) -> Option<Services> {
    let environment = super::mcp_servers::server_environment(|key| std::env::var_os(key));
    let search_path = StartupSearchPath::of(host_environment, std::env::var_os("PATH"));
    compose_from(namespace, environment.into_iter().collect(), search_path).await
}

async fn compose_from(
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
    let store = SqlServices::open(&root.join("services.sqlite3"), OLD_GATEWAY_GOES_WITHIN)
        .await
        .map_err(|problem| problem.0)?;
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

    fn stays_still<'a>(&'a self, chat: &'a ConversationId) -> StillFuture<'a> {
        Box::pin(async move {
            let still = self.0.stays_still(chat).await;
            still.map(|still| Box::new(still) as Still)
        })
    }

    fn chat_left<'a>(&'a self, chat: &'a ConversationId) -> ConversationFuture<'a, ()> {
        Box::pin(async move {
            self.0.chat_left(chat).await.map_err(|why| {
                tracing::warn!(%chat, ?why, "the services of a chat that left could not be ended");
                ConversationError::Unavailable
            })
        })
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

struct ChatPlaces(ConversationService);

#[async_trait::async_trait]
impl Places for ChatPlaces {
    async fn works_here(&self, chat: &ConversationId) -> Option<bool> {
        self.0.runs_programs_here(chat).await.ok()
    }
}

pub(super) async fn keep_told(services: Services, chats: ConversationService) {
    tokio::join!(
        end_of_gone_chats(&services, &chats),
        tell(&services, &chats)
    );
}

async fn end_of_gone_chats(services: &Services, chats: &ConversationService) {
    for chat in services.standing().into_keys() {
        if let Ok(true) = chats.is_gone(&chat).await {
            if let Err(why) = services.chat_goes(&chat).await {
                tracing::warn!(%chat, ?why, "services of a chat that is gone could not be ended");
            }
        }
    }
}

async fn tell(services: &Services, chats: &ConversationService) {
    let mut changes = services.changes();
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
        self.services.attach(Arc::new(ChatPlaces(service.clone())));
        assert!(self.chats.set(service).is_ok(), "service wired once");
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
            let turn = turn_of(&chats, &source).await;
            answer(asked.done(&services, turn).await).into()
        })
    }
}

#[cfg(test)]
#[path = "../../tests/composition/services.rs"]
mod tests;
