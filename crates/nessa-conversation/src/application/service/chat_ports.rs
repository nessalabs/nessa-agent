use super::{ConversationCaller, ConversationError, ConversationFolder, ConversationService};
use crate::domain::ChannelId;
use async_trait::async_trait;
use nessa_auth::domain::Owner;
use nessa_chat_ports::{
    ChatAdmission, ChatCaller, ChatFacts, ChatFolder, ChatOwnersSteady, ChatPortError, WritingApp,
};
use nessa_conversation_core::ConversationId;
use std::collections::HashMap;

impl From<&ChatCaller> for ConversationCaller {
    fn from(caller: &ChatCaller) -> Self {
        Self {
            organization_id: caller.organization_id.clone(),
            principal_id: caller.principal_id.clone(),
            surface_id: caller.surface_id.clone(),
            action_id: caller.action_id.clone(),
            person: caller.person.clone(),
        }
    }
}

impl From<&ConversationCaller> for ChatCaller {
    fn from(caller: &ConversationCaller) -> Self {
        Self {
            organization_id: caller.organization_id.clone(),
            principal_id: caller.principal_id.clone(),
            surface_id: caller.surface_id.clone(),
            action_id: caller.action_id.clone(),
            person: caller.person.clone(),
        }
    }
}

impl From<ConversationFolder> for ChatFolder {
    fn from(folder: ConversationFolder) -> Self {
        match folder {
            ConversationFolder::Folder(path) => Self::Folder(path),
            ConversationFolder::Elsewhere => Self::Elsewhere,
            ConversationFolder::Missing => Self::Missing,
        }
    }
}

fn port_error(error: ConversationError) -> ChatPortError {
    match error {
        ConversationError::NotFound | ConversationError::Deleted => ChatPortError::NotFound,
        ConversationError::ChannelNotFound => ChatPortError::ProjectNotFound,
        ConversationError::InvalidInput => ChatPortError::InvalidInput,
        ConversationError::Storage(detail) => ChatPortError::Storage(detail.to_string()),
        ConversationError::Unavailable => ChatPortError::Unavailable,
        _ => ChatPortError::Unavailable,
    }
}

#[async_trait]
impl ChatFacts for ConversationService {
    async fn admit(&self) -> Result<ChatAdmission, ChatPortError> {
        let permit = self.inner.admission.clone().read_owned().await;
        if self.inner.retirement.get().is_some() {
            return Err(ChatPortError::Retiring);
        }
        Ok(ChatAdmission::new(permit))
    }

    async fn owners_steady(&self) -> ChatOwnersSteady {
        ChatOwnersSteady::new(self.inner.owner_moves.steady().await)
    }

    async fn retired(&self) {
        ConversationService::retired(self).await;
    }

    fn is_retiring(&self) -> bool {
        self.inner.retirement.get().is_some()
    }

    async fn is_running(&self, conversation: &ConversationId) -> bool {
        self.live(conversation).await.is_some()
    }

    async fn folder(&self, conversation: &ConversationId) -> Result<ChatFolder, ChatPortError> {
        self.conversation_folder(conversation)
            .await
            .map(ChatFolder::from)
            .map_err(port_error)
    }

    async fn project_owner(
        &self,
        caller: &ChatCaller,
        project_id: &str,
    ) -> Result<Option<Owner>, ChatPortError> {
        let channel = ChannelId::new(project_id).map_err(|_| ChatPortError::InvalidInput)?;
        let caller = ConversationCaller::from(caller);
        self.channel_use_owner(&caller, &channel)
            .await
            .map_err(port_error)
    }

    async fn listed_projects(
        &self,
        conversations: Vec<ConversationId>,
    ) -> Result<HashMap<ConversationId, String>, ChatPortError> {
        let channels = self
            .listed_channels(conversations)
            .await
            .map_err(port_error)?;
        Ok(channels
            .into_iter()
            .map(|(conversation, channel)| (conversation, channel.as_str().to_owned()))
            .collect())
    }

    fn writing_app(&self, caller: &ChatCaller) -> Result<Option<WritingApp>, ChatPortError> {
        let caller = ConversationCaller::from(caller);
        let reach = ConversationService::writing_app(self, &caller).map_err(port_error)?;
        Ok(reach.map(|app| WritingApp {
            app: app.app,
            acts_for: app.acts_for,
        }))
    }
}
