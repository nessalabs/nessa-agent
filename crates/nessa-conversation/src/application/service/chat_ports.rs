use super::{
    load_conversation, ConversationCaller, ConversationError, ConversationFolder,
    ConversationService, Inner,
};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    LibraryRefusal, ListedConversation, Reader, RequestShape,
};
use crate::domain::{ChannelId, Conversation, ConversationRefusal};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{LeaseWrite, StorageError};
use nessa_auth_ports::application::ports::Clock;
use nessa_auth_ports::domain::{AppNamespace, Owner, OwnerRef};
use nessa_chat_ports::{
    ChatAdmission, ChatArtifactAction, ChatCaller, ChatFacts, ChatFolder, ChatLibraryDecision,
    ChatLibraryReach, ChatOwner, ChatOwnersSteady, ChatPortError, LeaseWriteWork, WritingApp,
};
use nessa_conversation_core::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

pub const OWNER_ARTIFACT_READ: &str = "owner.artifact_read";

pub const APP_ARTIFACT_READS: [&str; 2] = ["app.own_artifacts_read", "app.person_artifacts_read"];

pub const SHARE_READ: &str = "share.read";

#[derive(Clone)]
pub struct ChatFactsHost {
    inner: Weak<Inner>,
    clock: Arc<dyn Clock>,
}

impl ChatFactsHost {
    pub(super) fn new(inner: Weak<Inner>, clock: Arc<dyn Clock>) -> Self {
        Self { inner, clock }
    }

    fn upgrade(&self) -> Result<Arc<Inner>, ChatPortError> {
        self.inner.upgrade().ok_or(ChatPortError::Unavailable)
    }

    fn view(&self) -> Result<ConversationService, ChatPortError> {
        Ok(ConversationService {
            inner: self.upgrade()?,
        })
    }

    fn library_reach(
        inner: &Inner,
        conversation: &Conversation,
        caller: &ConversationCaller,
    ) -> LibraryReachOutcome {
        let ask = AccessAsk::person(
            AccessAction::ArtifactRead,
            conversation,
            &caller.organization_id,
            &caller.principal_id,
        );
        match inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { policies } => {
                let by = |id: &str| policies.iter().any(|policy| policy == id);
                if by(OWNER_ARTIFACT_READ) || APP_ARTIFACT_READS.into_iter().any(by) {
                    LibraryReachOutcome::By(match conversation.owner().subject() {
                        OwnerRef::Person(_) => ChatLibraryReach::Own,
                        OwnerRef::Group(_) => ChatLibraryReach::Group,
                    })
                } else if by(SHARE_READ) {
                    LibraryReachOutcome::By(ChatLibraryReach::Share)
                } else {
                    LibraryReachOutcome::Not
                }
            }
            AccessDecision::Deny(AccessDenial::Unavailable) => LibraryReachOutcome::Unsure,
            AccessDecision::Deny(_) => LibraryReachOutcome::Not,
        }
    }
}

enum LibraryReachOutcome {
    By(ChatLibraryReach),
    Not,
    Unsure,
}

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

fn access_action(action: ChatArtifactAction) -> AccessAction {
    match action {
        ChatArtifactAction::Act => AccessAction::Act,
        ChatArtifactAction::ArtifactRead => AccessAction::ArtifactRead,
        ChatArtifactAction::ArtifactEdit => AccessAction::ArtifactEdit,
        ChatArtifactAction::ArtifactRevise => AccessAction::ArtifactRevise,
        ChatArtifactAction::ArtifactDelete => AccessAction::ArtifactDelete,
        ChatArtifactAction::ArtifactLink => AccessAction::ArtifactLink,
        ChatArtifactAction::ArtifactUnlink => AccessAction::ArtifactUnlink,
        ChatArtifactAction::ArtifactComment => AccessAction::ArtifactComment,
        ChatArtifactAction::ArtifactArrange => AccessAction::ArtifactArrange,
        ChatArtifactAction::LibraryRead => AccessAction::LibraryRead,
        ChatArtifactAction::LibraryEdit => AccessAction::LibraryEdit,
    }
}

pub(super) fn app_of_namespace(namespace: &AppNamespace) -> Option<ExtensionAppId> {
    match namespace {
        AppNamespace::Nessa => None,
        AppNamespace::Extension(app) => Some(app.clone()),
    }
}

fn namespace_of_app(app: Option<&ExtensionAppId>) -> AppNamespace {
    match app {
        Some(app) => AppNamespace::Extension(app.clone()),
        None => AppNamespace::Nessa,
    }
}

fn chat_owner(record: &Conversation) -> ChatOwner {
    ChatOwner {
        owner: record.owner().clone(),
        app: app_of_namespace(record.app_namespace()),
        deleted: record.deletion().is_some(),
    }
}

pub(super) fn port_error(error: ConversationError) -> ChatPortError {
    match error {
        ConversationError::NotFound => ChatPortError::NotFound,
        ConversationError::Deleted => ChatPortError::Deleted,
        ConversationError::ChannelNotFound => ChatPortError::ProjectNotFound,
        ConversationError::ArtifactNotFound => ChatPortError::ArtifactNotFound,
        ConversationError::AttachmentNotFound => ChatPortError::AttachmentNotFound,
        ConversationError::CommentTargetGone => ChatPortError::CommentTargetGone,
        ConversationError::CommentsFull => ChatPortError::CommentsFull,
        ConversationError::CommentRateLimited => ChatPortError::CommentRateLimited,
        ConversationError::StaleVersion => ChatPortError::StaleVersion,
        ConversationError::ReplaceRequired => ChatPortError::ReplaceRequired,
        ConversationError::NotADocument => ChatPortError::NotADocument,
        ConversationError::VersionCap => ChatPortError::VersionCap,
        ConversationError::Quota => ChatPortError::Quota,
        ConversationError::OutputsFull => ChatPortError::OutputsFull,
        ConversationError::IdempotencyConflict => ChatPortError::IdempotencyConflict,
        ConversationError::Library(LibraryRefusal::FolderNotFound) => {
            ChatPortError::LibraryFolderNotFound
        }
        ConversationError::Library(LibraryRefusal::FolderLoop) => ChatPortError::LibraryFolderLoop,
        ConversationError::Library(LibraryRefusal::Full) => ChatPortError::LibraryFull,
        ConversationError::Library(LibraryRefusal::OtherOwner) => ChatPortError::LibraryOtherOwner,
        ConversationError::Library(LibraryRefusal::KindChanged) => {
            ChatPortError::LibraryKindChanged
        }
        ConversationError::InvalidInput => ChatPortError::InvalidInput,
        ConversationError::MethodUnavailable => ChatPortError::MethodUnavailable,
        ConversationError::Storage(StorageError::Corrupt(detail)) => ChatPortError::Corrupt(detail),
        ConversationError::Storage(detail) => ChatPortError::Storage(detail.to_string()),
        ConversationError::Unavailable => ChatPortError::Unavailable,
        ConversationError::AfterItBegan(inner) => {
            ChatPortError::OnceItHappened(Box::new(port_error(*inner)))
        }
        _ => ChatPortError::Unavailable,
    }
}

pub(super) fn from_port_error(error: ChatPortError) -> ConversationError {
    match error {
        ChatPortError::NotFound => ConversationError::NotFound,
        ChatPortError::Deleted => ConversationError::Deleted,
        ChatPortError::ProjectNotFound => ConversationError::ChannelNotFound,
        ChatPortError::ArtifactNotFound => ConversationError::ArtifactNotFound,
        ChatPortError::AttachmentNotFound => ConversationError::AttachmentNotFound,
        ChatPortError::CommentTargetGone => ConversationError::CommentTargetGone,
        ChatPortError::CommentsFull => ConversationError::CommentsFull,
        ChatPortError::CommentRateLimited => ConversationError::CommentRateLimited,
        ChatPortError::StaleVersion => ConversationError::StaleVersion,
        ChatPortError::ReplaceRequired => ConversationError::ReplaceRequired,
        ChatPortError::NotADocument => ConversationError::NotADocument,
        ChatPortError::VersionCap => ConversationError::VersionCap,
        ChatPortError::Quota => ConversationError::Quota,
        ChatPortError::OutputsFull => ConversationError::OutputsFull,
        ChatPortError::IdempotencyConflict => ConversationError::IdempotencyConflict,
        ChatPortError::LibraryFolderNotFound => {
            ConversationError::Library(LibraryRefusal::FolderNotFound)
        }
        ChatPortError::LibraryFolderLoop => ConversationError::Library(LibraryRefusal::FolderLoop),
        ChatPortError::LibraryFull => ConversationError::Library(LibraryRefusal::Full),
        ChatPortError::LibraryOtherOwner => ConversationError::Library(LibraryRefusal::OtherOwner),
        ChatPortError::LibraryKindChanged => {
            ConversationError::Library(LibraryRefusal::KindChanged)
        }
        ChatPortError::Unauthorized => ConversationError::NotFound,
        ChatPortError::InvalidInput => ConversationError::InvalidInput,
        ChatPortError::MethodUnavailable => ConversationError::MethodUnavailable,
        ChatPortError::Retiring | ChatPortError::Unavailable | ChatPortError::LeaseEnded => {
            ConversationError::Unavailable
        }
        ChatPortError::Corrupt(detail) => ConversationError::Storage(StorageError::Corrupt(detail)),
        ChatPortError::Storage(detail) => ConversationError::Storage(StorageError::Io(detail)),
        ChatPortError::OnceItHappened(inner) => {
            ConversationError::once_it_happened(from_port_error(*inner))
        }
    }
}

impl From<ChatPortError> for ConversationError {
    fn from(error: ChatPortError) -> Self {
        from_port_error(error)
    }
}

fn refusal_to_port(refusal: ConversationRefusal) -> ChatPortError {
    match refusal {
        ConversationRefusal::NotFound => ChatPortError::NotFound,
        ConversationRefusal::Deleted => ChatPortError::Deleted,
        ConversationRefusal::Unavailable => ChatPortError::Unavailable,
    }
}

#[async_trait]
impl ChatFacts for ChatFactsHost {
    async fn admit(&self) -> Result<ChatAdmission, ChatPortError> {
        let inner = self.upgrade()?;
        let permit = inner.admission.clone().read_owned().await;
        if inner.retirement.get().is_some() {
            return Err(ChatPortError::Retiring);
        }
        Ok(ChatAdmission::new(permit))
    }

    async fn owners_steady(&self) -> ChatOwnersSteady {
        match self.inner.upgrade() {
            Some(inner) => ChatOwnersSteady::new(inner.owner_moves.steady().await),
            None => ChatOwnersSteady::new(()),
        }
    }

    async fn retired(&self) {
        if let Some(inner) = self.inner.upgrade() {
            ConversationService { inner }.retired().await;
        }
    }

    fn is_retiring(&self) -> bool {
        self.inner
            .upgrade()
            .is_none_or(|inner| inner.retirement.get().is_some())
    }

    fn now_ms(&self) -> u64 {
        self.clock.unix_milliseconds()
    }

    fn notify_changed(&self, conversation: &ConversationId) {
        if let Some(inner) = self.inner.upgrade() {
            inner.live_changes.publish(conversation);
        }
    }

    async fn is_running(&self, conversation: &ConversationId) -> bool {
        match self.inner.upgrade() {
            Some(inner) => ConversationService { inner }
                .live(conversation)
                .await
                .is_some(),
            None => false,
        }
    }

    async fn while_lease_writes(
        &self,
        conversation: &ConversationId,
        lease: &LeaseWrite,
        work: LeaseWriteWork,
    ) -> Result<Box<dyn Any + Send>, ChatPortError> {
        let live = self
            .view()?
            .live(conversation)
            .await
            .ok_or(ChatPortError::LeaseEnded)?;
        live.agent
            .session()
            .while_lease_writes(lease, work)
            .await
            .map_err(|_| ChatPortError::LeaseEnded)
    }

    async fn folder(&self, conversation: &ConversationId) -> Result<ChatFolder, ChatPortError> {
        self.view()?
            .conversation_folder(conversation)
            .await
            .map(ChatFolder::from)
            .map_err(port_error)
    }

    async fn conversation_owner(
        &self,
        conversation: &ConversationId,
    ) -> Result<Option<ChatOwner>, ChatPortError> {
        let inner = self.upgrade()?;
        let record = load_conversation(inner.metadata.as_ref(), conversation)
            .await
            .map_err(port_error)?;
        Ok(record.as_ref().map(chat_owner))
    }

    async fn admit_chat(
        &self,
        action: ChatArtifactAction,
        conversation: &ConversationId,
        caller: &ChatCaller,
        use_answerer: bool,
    ) -> Result<ChatOwner, ChatPortError> {
        let inner = self.upgrade()?;
        let record = load_conversation(inner.metadata.as_ref(), conversation)
            .await
            .map_err(port_error)?
            .ok_or(ChatPortError::NotFound)?;
        let principal = if use_answerer {
            caller.answerer()
        } else {
            &caller.principal_id
        };
        ConversationService { inner }
            .access()
            .admit_to(
                access_action(action),
                &record,
                &caller.organization_id,
                principal,
            )
            .map_err(refusal_to_port)?;
        Ok(chat_owner(&record))
    }

    fn may_on_artifact(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        caller_app: Option<&ExtensionAppId>,
        owner: &Owner,
        owner_app: Option<&ExtensionAppId>,
    ) -> Result<bool, ChatPortError> {
        let inner = self.upgrade()?;
        let caller_ns = namespace_of_app(caller_app);
        let owner_ns = namespace_of_app(owner_app);
        let decision = inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &caller_ns,
            },
            action: access_action(action),
            resource: AccessResource::Artifact {
                owner,
                app_namespace: &owner_ns,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ChatPortError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    fn may_in_library(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        owner: &Owner,
    ) -> Result<bool, ChatPortError> {
        let inner = self.upgrade()?;
        let decision = inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: access_action(action),
            resource: AccessResource::Library {
                owner,
                app_namespace: &AppNamespace::DEFAULT,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ChatPortError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    async fn library_conversations(
        &self,
        caller: &ChatCaller,
        conversations: Vec<ConversationId>,
    ) -> Result<HashMap<ConversationId, ChatLibraryDecision>, ChatPortError> {
        if conversations.is_empty() {
            return Ok(HashMap::new());
        }
        let inner = self.upgrade()?;
        let caller = ConversationCaller::from(caller);
        let mut found: HashMap<ConversationId, ListedConversation> = HashMap::new();
        for archived in [false, true] {
            for listed in inner
                .listing
                .listed(&conversations, archived, &Reader::Owner)
                .await
                .map_err(port_error)?
            {
                found.insert(listed.conversation.id().clone(), listed);
            }
        }
        let mut admitted: Vec<(ConversationId, ChatLibraryReach, Option<String>)> = Vec::new();
        let mut decisions: HashMap<ConversationId, ChatLibraryDecision> = HashMap::new();
        for conversation in &conversations {
            let Some(listed) = found.get(conversation) else {
                decisions.insert(conversation.clone(), ChatLibraryDecision::Denied);
                continue;
            };
            match Self::library_reach(&inner, &listed.conversation, &caller) {
                LibraryReachOutcome::By(reach) => {
                    admitted.push((
                        conversation.clone(),
                        reach,
                        listed
                            .summary
                            .title()
                            .map(|title| title.as_str().to_owned()),
                    ));
                }
                LibraryReachOutcome::Not => {
                    decisions.insert(conversation.clone(), ChatLibraryDecision::Denied);
                }
                LibraryReachOutcome::Unsure => {
                    decisions.insert(conversation.clone(), ChatLibraryDecision::Unsure);
                }
            }
        }
        let channels = ConversationService { inner }
            .listed_channels(admitted.iter().map(|(id, _, _)| id.clone()).collect())
            .await
            .map_err(port_error)?;
        for (conversation, reach, title) in admitted {
            let project = channels
                .get(&conversation)
                .map(|channel| channel.as_str().to_owned());
            decisions.insert(
                conversation,
                ChatLibraryDecision::Admitted {
                    reach,
                    project,
                    title,
                },
            );
        }
        Ok(decisions)
    }

    async fn project_owner(
        &self,
        caller: &ChatCaller,
        project_id: &str,
    ) -> Result<Option<Owner>, ChatPortError> {
        let channel = ChannelId::new(project_id).map_err(|_| ChatPortError::InvalidInput)?;
        let caller = ConversationCaller::from(caller);
        self.view()?
            .channel_use_owner(&caller, &channel)
            .await
            .map_err(port_error)
    }

    async fn listed_projects(
        &self,
        conversations: Vec<ConversationId>,
    ) -> Result<HashMap<ConversationId, String>, ChatPortError> {
        let channels = self
            .view()?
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
        let reach = self.view()?.writing_app(&caller).map_err(port_error)?;
        Ok(reach.map(|app| WritingApp {
            app: app.app,
            acts_for: app.acts_for,
        }))
    }
}
