#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![forbid(unsafe_code)]

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_auth_core::{OrganizationId, Owner, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::ConversationView;
use nessa_types::app_identity::ExtensionAppId;
use std::any::Any;
use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatCaller {
    pub organization_id: OrganizationId,
    pub principal_id: PrincipalId,
    pub surface_id: String,
    pub action_id: String,
    pub person: Option<PrincipalId>,
}

impl ChatCaller {
    pub fn answerer(&self) -> &PrincipalId {
        self.person.as_ref().unwrap_or(&self.principal_id)
    }

    pub fn owner(&self) -> Owner {
        Owner::person(self.organization_id.clone(), self.principal_id.clone())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatFolder {
    Folder(PathBuf),
    Elsewhere,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WritingApp {
    pub app: ExtensionAppId,
    pub acts_for: PrincipalId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatPortError {
    NotFound,
    ProjectNotFound,
    Unauthorized,
    InvalidInput,
    Retiring,
    Unavailable,
    Storage(String),
}

impl Display for ChatPortError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => formatter.write_str("conversation not found"),
            Self::ProjectNotFound => formatter.write_str("project not found"),
            Self::Unauthorized => formatter.write_str("unauthorized"),
            Self::InvalidInput => formatter.write_str("invalid input"),
            Self::Retiring => formatter.write_str("service retiring"),
            Self::Unavailable => formatter.write_str("unavailable"),
            Self::Storage(detail) => write!(formatter, "storage error: {detail}"),
        }
    }
}

impl Error for ChatPortError {}

#[must_use = "admission holds only while this guard is kept"]
pub struct ChatAdmission {
    _held: Box<dyn Any + Send + Sync>,
}

impl fmt::Debug for ChatAdmission {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("ChatAdmission").finish_non_exhaustive()
    }
}

impl ChatAdmission {
    pub fn new<T: Send + Sync + 'static>(guard: T) -> Self {
        Self {
            _held: Box::new(guard),
        }
    }
}

#[must_use = "owners stay steady only while this guard is kept"]
pub struct ChatOwnersSteady {
    _held: Box<dyn Any + Send + Sync>,
}

impl fmt::Debug for ChatOwnersSteady {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChatOwnersSteady")
            .finish_non_exhaustive()
    }
}

impl ChatOwnersSteady {
    pub fn new<T: Send + Sync + 'static>(guard: T) -> Self {
        Self {
            _held: Box::new(guard),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatDeletionDisposition {
    KeepArtifacts,
    DeleteArtifacts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatDeleted {
    pub conversation: ConversationId,
    pub owner: Owner,
    pub disposition: ChatDeletionDisposition,
    pub by: ActionContext,
    pub requested_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerChanged {
    pub conversation: ConversationId,
    pub to: Owner,
    pub by: ActionContext,
    pub moved_at_ms: u64,
}

#[async_trait]
pub trait ChatFacts: Send + Sync {
    async fn admit(&self) -> Result<ChatAdmission, ChatPortError>;

    async fn owners_steady(&self) -> ChatOwnersSteady;

    async fn retired(&self);

    fn is_retiring(&self) -> bool;

    async fn is_running(&self, conversation: &ConversationId) -> bool;

    async fn folder(&self, conversation: &ConversationId) -> Result<ChatFolder, ChatPortError>;

    async fn project_owner(
        &self,
        caller: &ChatCaller,
        project_id: &str,
    ) -> Result<Option<Owner>, ChatPortError>;

    async fn listed_projects(
        &self,
        conversations: Vec<ConversationId>,
    ) -> Result<HashMap<ConversationId, String>, ChatPortError>;

    fn writing_app(&self, caller: &ChatCaller) -> Result<Option<WritingApp>, ChatPortError>;
}

#[async_trait]
pub trait ChatParts: Send + Sync {
    async fn owner_changed(&self, _event: &OwnerChanged) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn chat_deleted(&self, _event: &ChatDeleted) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn owner_deleted(
        &self,
        _caller: &ChatCaller,
        _owner: &Owner,
    ) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn show_in_view(&self, _conversation: &ConversationId, _view: &mut ConversationView) {}

    async fn project_has_items(&self, _project_id: &str) -> Result<bool, ChatPortError> {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    struct StubChatFacts {
        admission: Arc<RwLock<()>>,
        owner_moves: Arc<RwLock<()>>,
        retiring: bool,
    }

    #[async_trait]
    impl ChatFacts for StubChatFacts {
        async fn admit(&self) -> Result<ChatAdmission, ChatPortError> {
            if self.retiring {
                return Err(ChatPortError::Retiring);
            }
            let guard = self.admission.clone().read_owned().await;
            Ok(ChatAdmission::new(guard))
        }

        async fn owners_steady(&self) -> ChatOwnersSteady {
            let guard = self.owner_moves.clone().read_owned().await;
            ChatOwnersSteady::new(guard)
        }

        async fn retired(&self) {}

        fn is_retiring(&self) -> bool {
            self.retiring
        }

        async fn is_running(&self, _conversation: &ConversationId) -> bool {
            false
        }

        async fn folder(&self, _conversation: &ConversationId) -> Result<ChatFolder, ChatPortError> {
            Ok(ChatFolder::Missing)
        }

        async fn project_owner(
            &self,
            _caller: &ChatCaller,
            _project_id: &str,
        ) -> Result<Option<Owner>, ChatPortError> {
            Ok(None)
        }

        async fn listed_projects(
            &self,
            _conversations: Vec<ConversationId>,
        ) -> Result<HashMap<ConversationId, String>, ChatPortError> {
            Ok(HashMap::new())
        }

        fn writing_app(&self, _caller: &ChatCaller) -> Result<Option<WritingApp>, ChatPortError> {
            Ok(None)
        }
    }

    struct NoopParts;

    #[async_trait]
    impl ChatParts for NoopParts {}

    #[tokio::test]
    async fn owners_steady_holds_shared_lock_until_dropped() {
        let lock = Arc::new(RwLock::new(()));
        let facts = StubChatFacts {
            admission: Arc::new(RwLock::new(())),
            owner_moves: lock.clone(),
            retiring: false,
        };

        let steady = facts.owners_steady().await;
        assert!(lock.try_write().is_err());

        drop(steady);
        assert!(lock.try_write().is_ok());
    }

    #[tokio::test]
    async fn admit_holds_lock_and_refuses_when_retiring() {
        let admission = Arc::new(RwLock::new(()));
        let facts = StubChatFacts {
            admission: admission.clone(),
            owner_moves: Arc::new(RwLock::new(())),
            retiring: false,
        };

        let guard = facts.admit().await.expect("admitted");
        assert!(admission.try_write().is_err());
        drop(guard);
        assert!(admission.try_write().is_ok());

        let retiring = StubChatFacts {
            admission: Arc::new(RwLock::new(())),
            owner_moves: Arc::new(RwLock::new(())),
            retiring: true,
        };
        assert_eq!(retiring.admit().await.unwrap_err(), ChatPortError::Retiring);
        assert!(retiring.is_retiring());
    }

    #[tokio::test]
    async fn default_chat_parts_hooks_succeed_as_noops() {
        let parts = NoopParts;
        let org = OrganizationId::new("org-1").expect("org");
        let principal = PrincipalId::new("user-1").expect("principal");
        let owner = Owner::person(org.clone(), principal.clone());
        let caller = ChatCaller {
            organization_id: org,
            principal_id: principal,
            surface_id: "web".to_owned(),
            action_id: "act-1".to_owned(),
            person: None,
        };
        let by = ActionContext::new("user-1", "web", "act-1").expect("actor");
        let conversation =
            ConversationId::new("00000000-0000-4000-8000-000000000001").expect("conv");

        let moved = OwnerChanged {
            conversation: conversation.clone(),
            to: owner.clone(),
            by: by.clone(),
            moved_at_ms: 1,
        };
        assert_eq!(parts.owner_changed(&moved).await, Ok(()));

        let deleted = ChatDeleted {
            conversation,
            owner: owner.clone(),
            disposition: ChatDeletionDisposition::KeepArtifacts,
            by,
            requested_at_ms: 2,
        };
        assert_eq!(parts.chat_deleted(&deleted).await, Ok(()));
        assert_eq!(parts.owner_deleted(&caller, &owner).await, Ok(()));
        assert_eq!(parts.project_has_items("default").await, Ok(false));
    }
}
