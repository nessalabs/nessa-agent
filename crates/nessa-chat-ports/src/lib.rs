#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![forbid(unsafe_code)]

mod folder_files;

pub use folder_files::{
    artifact_kind, media_type_for, ArtifactKind, FileChunks, FolderFile, FolderFileRefusal,
    FolderFiles, FolderPath, PublishFuture, MARKDOWN_MEDIA_TYPE,
};

use async_trait::async_trait;
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, LeaseWrite, ShownArtifacts},
};
use nessa_auth_core::{OrganizationId, Owner, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::ConversationView;
use nessa_types::app_identity::ExtensionAppId;
use std::any::Any;
use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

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

    pub fn actor(&self) -> Result<ActionContext, ChatPortError> {
        ActionContext::new(
            self.principal_id.as_str(),
            &self.surface_id,
            &self.action_id,
        )
        .map_err(|_| ChatPortError::InvalidInput)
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
pub struct ChatOwner {
    pub owner: Owner,
    pub app: Option<ExtensionAppId>,
    pub deleted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatArtifactAction {
    Act,
    ArtifactRead,
    ArtifactEdit,
    ArtifactRevise,
    ArtifactDelete,
    ArtifactLink,
    ArtifactUnlink,
    ArtifactComment,
    ArtifactArrange,
    LibraryRead,
    LibraryEdit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatLibraryReach {
    Own,
    Group,
    Share,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatLibraryDecision {
    Admitted {
        reach: ChatLibraryReach,
        project: Option<String>,
        title: Option<String>,
    },
    Denied,
    Unsure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatPortError {
    NotFound,
    Deleted,
    ProjectNotFound,
    ArtifactNotFound,
    AttachmentNotFound,
    CommentTargetGone,
    CommentsFull,
    CommentRateLimited,
    StaleVersion,
    ReplaceRequired,
    NotADocument,
    VersionCap,
    Quota,
    OutputsFull,
    IdempotencyConflict,
    LibraryFolderNotFound,
    LibraryFolderLoop,
    LibraryFull,
    LibraryOtherOwner,
    LibraryKindChanged,
    Unauthorized,
    InvalidInput,
    MethodUnavailable,
    Retiring,
    Unavailable,
    LeaseEnded,
    Storage(String),
    Corrupt(String),
    OnceItHappened(Box<ChatPortError>),
}

impl ChatPortError {
    pub fn once_it_happened(self) -> Self {
        match self {
            Self::OnceItHappened(_) => self,
            other => Self::OnceItHappened(Box::new(other)),
        }
    }
}

impl Display for ChatPortError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => formatter.write_str("conversation not found"),
            Self::Deleted => formatter.write_str("conversation deleted"),
            Self::ProjectNotFound => formatter.write_str("project not found"),
            Self::ArtifactNotFound => formatter.write_str("artifact not found"),
            Self::AttachmentNotFound => formatter.write_str("attachment not found"),
            Self::CommentTargetGone => formatter.write_str("comment target gone"),
            Self::CommentsFull => formatter.write_str("comments full"),
            Self::CommentRateLimited => formatter.write_str("comment rate limited"),
            Self::StaleVersion => formatter.write_str("stale version"),
            Self::ReplaceRequired => formatter.write_str("replace required"),
            Self::NotADocument => formatter.write_str("not a document"),
            Self::VersionCap => formatter.write_str("version cap"),
            Self::Quota => formatter.write_str("quota exceeded"),
            Self::OutputsFull => formatter.write_str("outputs full"),
            Self::IdempotencyConflict => formatter.write_str("idempotency conflict"),
            Self::LibraryFolderNotFound => formatter.write_str("library folder not found"),
            Self::LibraryFolderLoop => formatter.write_str("library folder loop"),
            Self::LibraryFull => formatter.write_str("library full"),
            Self::LibraryOtherOwner => formatter.write_str("library other owner"),
            Self::LibraryKindChanged => formatter.write_str("library kind changed"),
            Self::Unauthorized => formatter.write_str("unauthorized"),
            Self::InvalidInput => formatter.write_str("invalid input"),
            Self::MethodUnavailable => formatter.write_str("method unavailable"),
            Self::Retiring => formatter.write_str("service retiring"),
            Self::Unavailable => formatter.write_str("unavailable"),
            Self::LeaseEnded => formatter.write_str("lease ended"),
            Self::Storage(detail) => write!(formatter, "storage error: {detail}"),
            Self::Corrupt(detail) => write!(formatter, "corrupt storage: {detail}"),
            Self::OnceItHappened(inner) => write!(formatter, "after write: {inner}"),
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
        formatter
            .debug_struct("ChatAdmission")
            .finish_non_exhaustive()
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
    pub app: Option<ExtensionAppId>,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectLeft {
    pub project_id: String,
    pub by: ActionContext,
    pub left_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatWritten {
    pub id: ArtifactId,
    pub version: u32,
    pub change: u64,
    pub added: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatRevise {
    pub conversation: ConversationId,
    pub caller: ChatCaller,
    pub artifact: ArtifactId,
    pub base_version: u32,
    pub digest: String,
    pub size: u64,
    pub replace: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatRevisePreflight {
    AlreadyWritten(ChatWritten),
    Ready { media_type: String },
}

pub const MAX_APP_ARTIFACT_BYTES: usize = 8 * 1024;
pub const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;
const APP_ARTIFACT_TYPES: [&str; 2] = ["text/markdown", "text/plain"];

fn validate_app_artifact(
    name: &str,
    media_type: &str,
    content: &[u8],
) -> Result<(ArtifactName, MediaType), ChatPortError> {
    let name = ArtifactName::new(name.to_owned()).map_err(|_| ChatPortError::InvalidInput)?;
    if !APP_ARTIFACT_TYPES.contains(&media_type)
        || content.is_empty()
        || content.len() > MAX_APP_ARTIFACT_BYTES
    {
        return Err(ChatPortError::InvalidInput);
    }
    let media_type = MediaType::parse(media_type).map_err(|_| ChatPortError::InvalidInput)?;
    Ok((name, media_type))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppArtifactSave {
    pub app: ExtensionAppId,
    pub person: PrincipalId,
    pub name: String,
    pub media_type: String,
    pub content: Vec<u8>,
}

impl AppArtifactSave {
    pub fn checked(&self) -> Result<(ArtifactName, MediaType), ChatPortError> {
        validate_app_artifact(&self.name, &self.media_type, &self.content)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatAppArtifactSave {
    pub conversation: ConversationId,
    pub caller: ChatCaller,
    pub app: ExtensionAppId,
    pub person: PrincipalId,
    pub name: String,
    pub media_type: String,
    pub content: Vec<u8>,
}

impl ChatAppArtifactSave {
    pub fn checked(&self) -> Result<(ArtifactName, MediaType), ChatPortError> {
        validate_app_artifact(&self.name, &self.media_type, &self.content)
    }
}

pub type LeaseWriteWork = Pin<Box<dyn Future<Output = Box<dyn Any + Send>> + Send>>;

pub type ReadHeldBytes = Box<
    dyn FnOnce() -> Pin<Box<dyn Future<Output = Result<Vec<u8>, ChatPortError>> + Send>> + Send,
>;

#[async_trait]
pub trait ChatFacts: Send + Sync {
    async fn admit(&self) -> Result<ChatAdmission, ChatPortError>;

    async fn owners_steady(&self) -> ChatOwnersSteady;

    async fn retired(&self);

    fn is_retiring(&self) -> bool;

    fn now_ms(&self) -> u64;

    fn notify_changed(&self, conversation: &ConversationId);

    async fn is_running(&self, conversation: &ConversationId) -> bool;

    async fn while_lease_writes(
        &self,
        conversation: &ConversationId,
        lease: &LeaseWrite,
        work: LeaseWriteWork,
    ) -> Result<Box<dyn Any + Send>, ChatPortError>;

    async fn folder(&self, conversation: &ConversationId) -> Result<ChatFolder, ChatPortError>;

    async fn conversation_owner(
        &self,
        conversation: &ConversationId,
    ) -> Result<Option<ChatOwner>, ChatPortError>;

    async fn admit_chat(
        &self,
        action: ChatArtifactAction,
        conversation: &ConversationId,
        caller: &ChatCaller,
        use_answerer: bool,
    ) -> Result<ChatOwner, ChatPortError>;

    fn may_on_artifact(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        caller_app: Option<&ExtensionAppId>,
        owner: &Owner,
        owner_app: Option<&ExtensionAppId>,
    ) -> Result<bool, ChatPortError>;

    fn may_in_library(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        owner: &Owner,
    ) -> Result<bool, ChatPortError>;

    async fn library_conversations(
        &self,
        caller: &ChatCaller,
        conversations: Vec<ConversationId>,
    ) -> Result<HashMap<ConversationId, ChatLibraryDecision>, ChatPortError>;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedChatArtifact {
    pub id: ArtifactId,
    pub name: String,
    pub media_type: String,
    pub version: u32,
    pub size: u64,
    pub digest: Sha256Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadLinkedArtifact {
    pub name: String,
    pub version: u32,
    pub bytes: Vec<u8>,
}

#[async_trait]
pub trait ChatParts: Send + Sync {
    async fn owner_changed(&self, event: &OwnerChanged) -> Result<(), ChatPortError>;

    async fn chat_deleted(&self, event: &ChatDeleted) -> Result<(), ChatPortError>;

    async fn leave_project(&self, event: &ProjectLeft) -> Result<(), ChatPortError>;

    async fn owner_deleted(&self, caller: &ChatCaller, owner: &Owner) -> Result<(), ChatPortError>;

    async fn show_in_view(&self, conversation: &ConversationId, view: &mut ConversationView);

    fn shown_artifacts(&self, conversation: &ConversationId) -> Option<Arc<dyn ShownArtifacts>>;

    async fn linked_artifacts(
        &self,
        conversation: &ConversationId,
    ) -> Result<Vec<LinkedChatArtifact>, ChatPortError>;

    async fn read_linked_artifact(
        &self,
        conversation: &ConversationId,
        artifact: ArtifactId,
        version: Option<u32>,
        max_bytes: usize,
    ) -> Result<ReadLinkedArtifact, ChatPortError>;

    async fn link_asked_artifact(
        &self,
        conversation: &ConversationId,
        caller: &ChatCaller,
        artifact: ArtifactId,
    ) -> Result<(), ChatPortError>;

    async fn thread_held(
        &self,
        conversation: &ConversationId,
        artifact: ArtifactId,
        thread: &str,
    ) -> Result<bool, ChatPortError>;

    async fn artifact_version_numbers(
        &self,
        conversation: &ConversationId,
        caller: &ChatCaller,
        artifact: ArtifactId,
    ) -> Result<Vec<u32>, ChatPortError>;

    async fn revise_preflight(
        &self,
        ask: &ChatRevise,
    ) -> Result<ChatRevisePreflight, ChatPortError>;

    async fn revise_artifact(
        &self,
        ask: ChatRevise,
        read_bytes: ReadHeldBytes,
    ) -> Result<ChatWritten, ChatPortError>;

    async fn save_app_artifact(
        &self,
        save: ChatAppArtifactSave,
    ) -> Result<ChatWritten, ChatPortError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DisabledChatParts;

#[async_trait]
impl ChatParts for DisabledChatParts {
    async fn owner_changed(&self, _event: &OwnerChanged) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn chat_deleted(&self, _event: &ChatDeleted) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn leave_project(&self, _event: &ProjectLeft) -> Result<(), ChatPortError> {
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

    fn shown_artifacts(&self, _conversation: &ConversationId) -> Option<Arc<dyn ShownArtifacts>> {
        None
    }

    async fn linked_artifacts(
        &self,
        _conversation: &ConversationId,
    ) -> Result<Vec<LinkedChatArtifact>, ChatPortError> {
        Ok(Vec::new())
    }

    async fn read_linked_artifact(
        &self,
        _conversation: &ConversationId,
        _artifact: ArtifactId,
        _version: Option<u32>,
        _max_bytes: usize,
    ) -> Result<ReadLinkedArtifact, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn link_asked_artifact(
        &self,
        _conversation: &ConversationId,
        _caller: &ChatCaller,
        _artifact: ArtifactId,
    ) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn thread_held(
        &self,
        _conversation: &ConversationId,
        _artifact: ArtifactId,
        _thread: &str,
    ) -> Result<bool, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn artifact_version_numbers(
        &self,
        _conversation: &ConversationId,
        _caller: &ChatCaller,
        _artifact: ArtifactId,
    ) -> Result<Vec<u32>, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn revise_preflight(
        &self,
        _ask: &ChatRevise,
    ) -> Result<ChatRevisePreflight, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn revise_artifact(
        &self,
        _ask: ChatRevise,
        _read_bytes: ReadHeldBytes,
    ) -> Result<ChatWritten, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn save_app_artifact(
        &self,
        _save: ChatAppArtifactSave,
    ) -> Result<ChatWritten, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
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

        fn now_ms(&self) -> u64 {
            1_000
        }

        fn notify_changed(&self, _conversation: &ConversationId) {}

        async fn is_running(&self, _conversation: &ConversationId) -> bool {
            false
        }

        async fn while_lease_writes(
            &self,
            _conversation: &ConversationId,
            _lease: &LeaseWrite,
            _work: LeaseWriteWork,
        ) -> Result<Box<dyn Any + Send>, ChatPortError> {
            Err(ChatPortError::LeaseEnded)
        }

        async fn folder(
            &self,
            _conversation: &ConversationId,
        ) -> Result<ChatFolder, ChatPortError> {
            Ok(ChatFolder::Missing)
        }

        async fn conversation_owner(
            &self,
            _conversation: &ConversationId,
        ) -> Result<Option<ChatOwner>, ChatPortError> {
            Ok(None)
        }

        async fn admit_chat(
            &self,
            _action: ChatArtifactAction,
            _conversation: &ConversationId,
            _caller: &ChatCaller,
            _use_answerer: bool,
        ) -> Result<ChatOwner, ChatPortError> {
            Err(ChatPortError::NotFound)
        }

        fn may_on_artifact(
            &self,
            _action: ChatArtifactAction,
            _caller: &ChatCaller,
            _caller_app: Option<&ExtensionAppId>,
            _owner: &Owner,
            _owner_app: Option<&ExtensionAppId>,
        ) -> Result<bool, ChatPortError> {
            Ok(false)
        }

        fn may_in_library(
            &self,
            _action: ChatArtifactAction,
            _caller: &ChatCaller,
            _owner: &Owner,
        ) -> Result<bool, ChatPortError> {
            Ok(false)
        }

        async fn library_conversations(
            &self,
            _caller: &ChatCaller,
            _conversations: Vec<ConversationId>,
        ) -> Result<HashMap<ConversationId, ChatLibraryDecision>, ChatPortError> {
            Ok(HashMap::new())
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
    async fn disabled_chat_parts_hooks_succeed_explicitly() {
        let parts = DisabledChatParts;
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
            app: None,
            disposition: ChatDeletionDisposition::KeepArtifacts,
            by: by.clone(),
            requested_at_ms: 2,
        };
        assert_eq!(parts.chat_deleted(&deleted).await, Ok(()));

        let left = ProjectLeft {
            project_id: "ch_abcdefghij".to_owned(),
            by,
            left_at_ms: 3,
        };
        assert_eq!(parts.leave_project(&left).await, Ok(()));
        assert_eq!(parts.owner_deleted(&caller, &owner).await, Ok(()));
    }
}
