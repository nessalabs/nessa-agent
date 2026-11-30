//! A conversation's folder, and the change of the repository that holds it
//! (#1568, `docs/design/change-review.md`). One function owns "this
//! conversation's folder" and admits nothing; each caller admits first:
//! `terminal_place` for a terminal, the `changes_*` methods for a person,
//! and the agent tools through `admit_agent_tool`.
use super::{
    load_conversation, ConversationCaller, ConversationError, ConversationFolder,
    ConversationService,
};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    AgentToolSource, RequestShape,
};
use nessa_changes::application::{
    ChangesError, ChangesRead, ChangesService, FileAnswer, FileRequest, StoredGuide,
};
use nessa_changes::domain::ChangeVersion;
use nessa_protocol::conversation::domain::ConversationId;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

/// Why a changes call was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangesFailure {
    /// The conversation is not one the caller may see.
    NotFound,
    /// Changes are not served here, or metadata did not answer.
    Unavailable,
    Changes(ChangesError),
}

impl From<ConversationError> for ChangesFailure {
    fn from(error: ConversationError) -> Self {
        match error {
            ConversationError::NotFound => Self::NotFound,
            _ => Self::Unavailable,
        }
    }
}

impl From<ChangesError> for ChangesFailure {
    fn from(error: ChangesError) -> Self {
        Self::Changes(error)
    }
}

/// What `changes.read` answers: the change, or why there is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversationChanges {
    Read(ChangesRead),
    Elsewhere,
}

impl ConversationService {
    /// Serve changes with `changes`.
    pub fn bind_changes(&self, changes: Arc<ChangesService>) {
        let _ = self.inner.changes.set(changes);
    }

    /// `changes.read` for a person.
    ///
    /// # Errors
    /// `NotFound` when Cedar `changes.read` refuses or the conversation does
    /// not exist; git failures as [`ChangesError`].
    /// `page` names a kept listing by its version; without one the change
    /// is listed afresh.
    pub async fn read_changes(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        page: Option<&str>,
    ) -> Result<ConversationChanges, ChangesFailure> {
        self.admit_changes(caller, id, AccessAction::ChangesRead)
            .await?;
        self.changes_of(id, page).await
    }

    /// `changes.file` for a person.
    pub async fn read_change_file(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        request: FileRequest,
    ) -> Result<FileAnswer, ChangesFailure> {
        self.admit_changes(caller, id, AccessAction::ChangesRead)
            .await?;
        let (changes, folder) = self.folder_for_changes(id).await?;
        Ok(changes.file(&folder, request).await?)
    }

    /// `changes.guide.read` for a person: `None` when the folder is in no
    /// repository, else its root and the guide kept for it.
    pub async fn read_change_guide(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<Option<(PathBuf, Option<StoredGuide>)>, ChangesFailure> {
        self.admit_changes(caller, id, AccessAction::ChangesRead)
            .await?;
        let changes = self.changes_service()?;
        match self.conversation_folder(id).await? {
            ConversationFolder::Folder(folder) => Ok(changes.guide(&folder).await?),
            ConversationFolder::Elsewhere | ConversationFolder::Missing => Ok(None),
        }
    }

    /// `changes.guide.set` for a person.
    pub async fn set_change_guide(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesFailure> {
        self.admit_changes(caller, id, AccessAction::ChangesGuideWrite)
            .await?;
        self.write_guide(id, version, guide).await
    }

    /// `read_changes`, for the agent turn `source` admitted.
    pub async fn agent_read_changes(
        &self,
        source: &AgentToolSource,
        page: Option<&str>,
    ) -> Result<ConversationChanges, ChangesFailure> {
        self.changes_of(source.conversation(), page).await
    }

    /// `set_change_guide`, for the agent turn `source` admitted.
    pub async fn agent_set_change_guide(
        &self,
        source: &AgentToolSource,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesFailure> {
        self.write_guide(source.conversation(), version, guide)
            .await
    }

    async fn changes_of(
        &self,
        id: &ConversationId,
        page: Option<&str>,
    ) -> Result<ConversationChanges, ChangesFailure> {
        let changes = self.changes_service()?;
        Ok(match self.conversation_folder(id).await? {
            ConversationFolder::Folder(folder) => ConversationChanges::Read(match page {
                None => changes.read(&folder).await?,
                Some(version) => changes.read_page(&folder, version).await?,
            }),
            ConversationFolder::Elsewhere => ConversationChanges::Elsewhere,
            ConversationFolder::Missing => ConversationChanges::Read(ChangesRead::FolderMissing),
        })
    }

    async fn write_guide(
        &self,
        id: &ConversationId,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesFailure> {
        let (changes, folder) = self.folder_for_changes(id).await?;
        let writer = id.to_string();
        let stored = changes.set_guide(&folder, &writer, version, guide).await?;
        let live = match load_conversation(self.inner.metadata.as_ref(), id).await {
            Ok(record) => record.is_some_and(|record| record.deletion().is_none()),
            Err(error) => {
                let _ = changes.forget_guides_of(&writer).await;
                return Err(error.into());
            }
        };
        if !live {
            changes.forget_guides_of(&writer).await?;
            return Err(ChangesFailure::NotFound);
        }
        Ok(stored)
    }

    async fn folder_for_changes(
        &self,
        id: &ConversationId,
    ) -> Result<(Arc<ChangesService>, PathBuf), ChangesFailure> {
        let changes = self.changes_service()?;
        match self.conversation_folder(id).await? {
            ConversationFolder::Folder(folder) => Ok((changes, folder)),
            ConversationFolder::Elsewhere | ConversationFolder::Missing => {
                Err(ChangesFailure::Changes(ChangesError::Unavailable))
            }
        }
    }

    fn changes_service(&self) -> Result<Arc<ChangesService>, ChangesFailure> {
        self.inner
            .changes
            .get()
            .cloned()
            .ok_or(ChangesFailure::Unavailable)
    }

    async fn admit_changes(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        action: AccessAction,
    ) -> Result<(), ChangesFailure> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ChangesFailure::NotFound)?;
        let ask = AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            action,
            resource: AccessResource::of(&record),
            held: None,
            request: RequestShape::default(),
            target: None,
        };
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => Ok(()),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ChangesFailure::Unavailable),
            AccessDecision::Deny(_) => Err(ChangesFailure::NotFound),
        }
    }
}
