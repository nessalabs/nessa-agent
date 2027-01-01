use super::super::{
    load_conversation, sending::views::view_of_call, to_its_end, ConversationCaller,
    ConversationError, ConversationService, ViewWrite, ViewWriteError,
};
use crate::application::{
    AgentToolSource, ConversationFuture, SettingsAuditRecord, SettingsChange, SettingsOutcome,
};
use crate::domain::{
    ChannelId, ProjectTool, SettingsScope, StoredTools, SuggestionStands, ToolSettings,
    ToolSuggestion, ToolWay,
};
use nessa_agent_domain::agent_execution::{
    prompts::ViewId,
    sessions::{ViewBody, ViewRecord},
};
use nessa_auth_ports::domain::{OrganizationId, OwnerRef, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::agent_view;
use std::{future::Future, sync::Arc};

pub trait ToolStore: Send + Sync {
    fn tools(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
    ) -> ConversationFuture<'_, StoredTools>;
    fn set_tool_way(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: Option<&ChannelId>,
        tool: ProjectTool,
        way: Option<ToolWay>,
    ) -> ConversationFuture<'_, ()>;
    fn set_suggests(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        suggests: bool,
    ) -> ConversationFuture<'_, ()>;
    fn set_suggestion(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: &ChannelId,
        suggestion: Option<ToolSuggestion>,
    ) -> ConversationFuture<'_, ()>;
    fn answer_suggestion(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        channel: &ChannelId,
        view: ViewId,
        added: Vec<ProjectTool>,
    ) -> ConversationFuture<'_, bool>;
}

#[derive(Default)]
pub struct ToolBinding {
    store: Option<Arc<dyn ToolStore>>,
    changes: tokio::sync::Mutex<()>,
}

impl ToolBinding {
    pub(super) fn new(store: Option<Arc<dyn ToolStore>>) -> Self {
        Self {
            store,
            changes: tokio::sync::Mutex::new(()),
        }
    }
}

#[derive(Debug)]
pub enum SuggestError {
    NotHere,
    NotThePerson,
    TurnedOff,
    AskedAlready,
    NotNeeded(ProjectTool),
    Invalid,
    View(ViewWriteError),
    Unavailable,
}

impl From<ConversationError> for SuggestError {
    fn from(_: ConversationError) -> Self {
        Self::Unavailable
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolsTold {
    pub off: Vec<ProjectTool>,
    pub to_suggest: Vec<ProjectTool>,
}

impl ToolsTold {
    pub fn is_off(&self, tool: ProjectTool) -> bool {
        self.off.contains(&tool)
    }
}

struct ChatTools {
    organization: OrganizationId,
    person: PrincipalId,
    channel: Option<ChannelId>,
    may_ask: bool,
}

impl ConversationService {
    fn tool_store(&self) -> Result<&Arc<dyn ToolStore>, ConversationError> {
        let store = self.inner.creating.tools.store.as_ref();
        store.ok_or(ConversationError::Unavailable)
    }

    async fn read_tools(
        &self,
        caller: &ConversationCaller,
        scope: SettingsScope,
    ) -> Result<ToolSettings, ConversationError> {
        let (organization, owner) = (&caller.organization_id, &caller.principal_id);
        let stored = self
            .tool_store()?
            .tools(organization, owner, scope.channel())
            .await?;
        Ok(ToolSettings { scope, stored })
    }

    pub async fn tools(
        &self,
        caller: &ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<ToolSettings, ConversationError> {
        let scope = self.settings_scope(caller, channel).await?;
        self.read_tools(caller, scope).await
    }

    async fn change_tools<T>(
        &self,
        caller: &ConversationCaller,
        change: SettingsChange,
        write: impl Future<Output = Result<T, ConversationError>>,
    ) -> Result<T, ConversationError> {
        let operation = uuid::Uuid::new_v4().to_string();
        let record = |outcome| SettingsAuditRecord {
            operation_id: operation.clone(),
            caller: caller.clone(),
            change: change.clone(),
            outcome,
        };
        self.record_setting(record(SettingsOutcome::Requested))
            .await?;
        match write.await {
            Ok(written) => {
                let applied = SettingsOutcome::Applied {
                    changed: true,
                    coordinator: None,
                };
                self.record_setting(record(applied)).await?;
                Ok(written)
            }
            Err(error) => {
                let failed = self.record_setting(record(SettingsOutcome::Failed)).await;
                if failed.is_err() {
                    tracing::warn!("a failed change of the tools was not recorded");
                }
                Err(error)
            }
        }
    }

    async fn to_the_end_of_it<T: Send + 'static, F>(
        &self,
        work: impl FnOnce(Self) -> F,
    ) -> Result<T, ConversationError>
    where
        F: Future<Output = Result<T, ConversationError>> + Send + 'static,
    {
        to_its_end(work(self.clone())).await?
    }

    pub async fn set_tool_way(
        &self,
        caller: &ConversationCaller,
        channel: Option<ChannelId>,
        tool: ProjectTool,
        way: Option<ToolWay>,
    ) -> Result<ToolSettings, ConversationError> {
        let caller = caller.clone();
        self.to_the_end_of_it(|service| async move {
            let scope = service.settings_scope(&caller, channel).await?;
            let store = service.tool_store()?;
            let _change = service.inner.creating.tools.changes.lock().await;
            let now = service.read_tools(&caller, scope.clone()).await?;
            let chosen = match &scope {
                SettingsScope::Global => now.stored.usual,
                SettingsScope::Channel(_) => now.stored.channel,
            };
            if chosen.get(tool) == way {
                return Ok(now);
            }
            let change = SettingsChange::ToolWay {
                channel: scope.channel().cloned(),
                tool,
                before: chosen.get(tool),
                requested: way,
            };
            let (organization, owner) = (&caller.organization_id, &caller.principal_id);
            let write = store.set_tool_way(organization, owner, scope.channel(), tool, way);
            service.change_tools(&caller, change, write).await?;
            service.read_tools(&caller, scope).await
        })
        .await
    }

    pub async fn set_tool_suggestions(
        &self,
        caller: &ConversationCaller,
        on: bool,
    ) -> Result<ToolSettings, ConversationError> {
        let caller = caller.clone();
        self.to_the_end_of_it(|service| async move {
            let store = service.tool_store()?;
            let _change = service.inner.creating.tools.changes.lock().await;
            let now = service.read_tools(&caller, SettingsScope::Global).await?;
            if now.stored.suggests == on {
                return Ok(now);
            }
            let change = SettingsChange::ToolSuggestions {
                before: now.stored.suggests,
                after: on,
            };
            let (organization, owner) = (&caller.organization_id, &caller.principal_id);
            let write = store.set_suggests(organization, owner, on);
            service.change_tools(&caller, change, write).await?;
            service.read_tools(&caller, SettingsScope::Global).await
        })
        .await
    }

    pub async fn answer_tool_suggestion(
        &self,
        caller: &ConversationCaller,
        channel: ChannelId,
        view: ViewId,
        added: Vec<ProjectTool>,
    ) -> Result<ToolSettings, ConversationError> {
        let caller = caller.clone();
        self.to_the_end_of_it(|service| async move {
            let scope = service
                .settings_scope(&caller, Some(channel.clone()))
                .await?;
            let store = service.tool_store()?;
            let _change = service.inner.creating.tools.changes.lock().await;
            let now = service.read_tools(&caller, scope.clone()).await?;
            let asked = now
                .stored
                .suggestion
                .filter(|asked| asked.view == view && asked.stands.waits())
                .ok_or(ConversationError::ViewChanged)?;
            if added.iter().any(|tool| !asked.tools.contains(tool)) {
                return Err(ConversationError::InvalidInput);
            }
            let change = SettingsChange::ToolSuggestionAnswer {
                channel: channel.clone(),
                view,
                before: now.stored.channel,
                added: added.clone(),
            };
            let (organization, owner) = (&caller.organization_id, &caller.principal_id);
            let write = async {
                let answered = store
                    .answer_suggestion(organization, owner, &channel, view, added)
                    .await?;
                answered.then_some(()).ok_or(ConversationError::ViewChanged)
            };
            service.change_tools(&caller, change, write).await?;
            service.read_tools(&caller, scope).await
        })
        .await
    }

    async fn chat_tools(
        &self,
        chat: &ConversationId,
    ) -> Result<Option<(ChatTools, StoredTools)>, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), chat)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let OwnerRef::Person(person) = record.owner().subject() else {
            return Ok(None);
        };
        let channel = match self.channel_store() {
            Some(store) => match store.channel_of(chat).await? {
                Some(id) => store.get(&id).await?,
                None => None,
            },
            None => None,
        };
        let of = ChatTools {
            organization: record.organization().clone(),
            person: person.clone(),
            may_ask: channel.as_ref().is_some_and(|channel| {
                !channel.id().is_default()
                    && channel.made_for_app().is_none()
                    && channel.owner() == record.owner()
            }),
            channel: channel
                .map(|channel| channel.id().clone())
                .filter(|id| !id.is_default()),
        };
        let stored = self
            .tool_store()?
            .tools(&of.organization, &of.person, of.channel.as_ref())
            .await?;
        Ok(Some((of, stored)))
    }

    pub async fn tools_told(&self, chat: &ConversationId) -> Result<ToolsTold, ConversationError> {
        let Some((of, stored)) = self.chat_tools(chat).await? else {
            return Ok(ToolsTold::default());
        };
        let off = |tool: &ProjectTool| stored.way(*tool) == ToolWay::Off;
        Ok(ToolsTold {
            off: ProjectTool::ALL.into_iter().filter(off).collect(),
            to_suggest: if of.may_ask {
                stored.to_suggest()
            } else {
                Vec::new()
            },
        })
    }

    pub async fn tools_to_tell(&self, chat: &ConversationId) -> ToolsTold {
        self.tools_told(chat).await.unwrap_or_else(|why| {
            tracing::warn!(
                ?why,
                "what a chat's agent is told of the tools could not be read"
            );
            ToolsTold::default()
        })
    }

    pub async fn suggest_tools(
        &self,
        source: &AgentToolSource,
        call: &str,
        tools: Vec<ProjectTool>,
        why: &str,
    ) -> Result<ViewRecord, SuggestError> {
        let card = agent_view::suggesting_tools(&tools, why).map_err(|_| SuggestError::Invalid)?;
        let card = serde_json::to_string(&card).map_err(|_| SuggestError::Invalid)?;
        let card = ViewBody::new(card).map_err(|_| SuggestError::Invalid)?;
        let (service, source, call) = (self.clone(), source.clone(), call.to_owned());
        to_its_end(async move { service.show_suggestion(&source, &call, tools, card).await })
            .await
            .map_err(SuggestError::from)?
    }

    async fn show_suggestion(
        &self,
        source: &AgentToolSource,
        call: &str,
        tools: Vec<ProjectTool>,
        card: ViewBody,
    ) -> Result<ViewRecord, SuggestError> {
        if !source.owner_initiated() {
            return Err(SuggestError::NotThePerson);
        }
        let store = self.tool_store()?;
        let _change = self.inner.creating.tools.changes.lock().await;
        let (of, stored) = self
            .chat_tools(source.conversation())
            .await?
            .ok_or(SuggestError::NotHere)?;
        let channel = of.channel.filter(|_| of.may_ask);
        let channel = channel.ok_or(SuggestError::NotHere)?;
        if !stored.suggests {
            return Err(SuggestError::TurnedOff);
        }
        if !stored.may_ask() {
            return Err(SuggestError::AskedAlready);
        }
        let to_suggest = stored.to_suggest();
        if let Some(tool) = tools.iter().find(|tool| !to_suggest.contains(tool)) {
            return Err(SuggestError::NotNeeded(*tool));
        }
        let stands = |stands| ToolSuggestion {
            view: view_of_call(source, call),
            tools: tools.clone(),
            stands,
        };
        let keep =
            |suggestion| store.set_suggestion(&of.organization, &of.person, &channel, suggestion);
        keep(Some(stands(SuggestionStands::Showing))).await?;
        let shown = self.record_view(source, call, ViewWrite::Show(card)).await;
        match shown {
            Ok(record) => {
                if keep(Some(stands(SuggestionStands::Open))).await.is_err() {
                    tracing::warn!("a shown suggestion of tools still says it is being shown");
                }
                Ok(record)
            }
            Err(error) => {
                if keep(None).await.is_err() {
                    tracing::warn!("a suggestion of tools that was not shown is still on record");
                }
                Err(SuggestError::View(error))
            }
        }
    }
}
