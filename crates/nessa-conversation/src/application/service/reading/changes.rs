use super::super::{
    load_conversation, sending::kept_turns::turn_name, ConversationCaller, ConversationError,
    ConversationFolder, ConversationService,
};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    AgentToolSource, ChangesAuditRecord, RequestShape,
};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_changes::application::{
    ChangesError, ChangesRead, ChangesService, ChatTurns, ComparedWith, FileAnswer, FileRequest,
    OtherChange, ReadyChange, StoredGuide, TurnFacts,
};
use nessa_changes::domain::{ChangeVersion, ObjectId, PullChange, PullName};
use nessa_conversation_core::ConversationId;
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangesFailure {
    NotFound,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversationChanges {
    Read(ChangesRead),
    Elsewhere,
}

impl ConversationService {
    pub async fn read_changes(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        page: Option<&str>,
    ) -> Result<ConversationChanges, ChangesFailure> {
        self.admit_changes(caller, id, AccessAction::ChangesRead)
            .await?;
        self.changes_of(id, page, Some(caller)).await
    }

    pub async fn read_turn_changes(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        turn: &ExecutionId,
    ) -> Result<ConversationChanges, ChangesFailure> {
        self.admit_changes(caller, id, AccessAction::ChangesRead)
            .await?;
        let changes = self.changes_service()?;
        let turns = self.turn_changes().ok_or(ChangesFailure::Unavailable)?;
        let name = turn_name(id, turn).ok_or(ChangesFailure::Unavailable)?;
        let read = match self.conversation_folder(id).await? {
            ConversationFolder::Folder(folder) => changes.read_turn(&folder, &turns, &name).await?,
            ConversationFolder::Elsewhere => return Ok(ConversationChanges::Elsewhere),
            ConversationFolder::Missing => ChangesRead::FolderMissing,
        };
        self.told_to(Some(caller), read).await
    }

    async fn told_to(
        &self,
        person: Option<&ConversationCaller>,
        read: ChangesRead,
    ) -> Result<ConversationChanges, ChangesFailure> {
        Ok(ConversationChanges::Read(match read {
            ChangesRead::Ready(ready) => {
                ChangesRead::Ready(self.only_chats_seen_by(person, ready).await?)
            }
            read => read,
        }))
    }

    async fn only_chats_seen_by(
        &self,
        person: Option<&ConversationCaller>,
        ready: Arc<ReadyChange>,
    ) -> Result<Arc<ReadyChange>, ChangesFailure> {
        let Some(facts) = ready.turn.clone() else {
            return Ok(ready);
        };
        let mut seen: HashMap<String, bool> = HashMap::new();
        for chat in facts.others.iter().filter_map(|other| other.chat.as_ref()) {
            if !seen.contains_key(chat) {
                let is_seen = match person {
                    Some(person) => self.sees(person, chat).await?,
                    None => false,
                };
                seen.insert(chat.clone(), is_seen);
            }
        }
        let others = facts.others.into_iter().map(|other| OtherChange {
            chat: other.chat.filter(|chat| seen.get(chat) == Some(&true)),
            path: other.path,
        });
        let turn = Some(TurnFacts {
            others: others.collect(),
            is_whole: facts.is_whole,
        });
        Ok(Arc::new(ReadyChange {
            turn,
            ..ReadyChange::clone(&ready)
        }))
    }

    async fn sees(&self, caller: &ConversationCaller, chat: &str) -> Result<bool, ChangesFailure> {
        let Ok(chat) = ConversationId::new(chat) else {
            return Ok(false);
        };
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), &chat).await? else {
            return Ok(false);
        };
        let (organization, principal) = (&caller.organization_id, &caller.principal_id);
        let located = self.access().locates(&record, organization, principal);
        located.map_err(|_| ChangesFailure::Unavailable)
    }

    pub async fn list_kept_turns(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<ChatTurns, ChangesFailure> {
        self.admit_changes(caller, id, AccessAction::ChangesRead)
            .await?;
        let turns = self.turn_changes().ok_or(ChangesFailure::Unavailable)?;
        let ConversationFolder::Folder(folder) = self.conversation_folder(id).await? else {
            return Ok(ChatTurns::default());
        };
        let kept = turns.turns(&folder, &id.to_string()).await;
        Ok(kept.map_err(ChangesError::from)?)
    }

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

    pub async fn agent_read_changes(
        &self,
        source: &AgentToolSource,
        page: Option<&str>,
    ) -> Result<ConversationChanges, ChangesFailure> {
        self.changes_of(source.conversation(), page, None).await
    }

    pub async fn agent_set_change_guide(
        &self,
        source: &AgentToolSource,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesFailure> {
        self.write_guide(source.conversation(), version, guide)
            .await
    }

    pub async fn pull_guide(&self, pull: &PullName) -> Result<Option<StoredGuide>, ChangesFailure> {
        Ok(self.changes_service()?.pull_guide(pull).await?)
    }

    pub async fn agent_set_pull_guide<Failed: From<ChangesFailure> + From<ChangesError>>(
        &self,
        source: &AgentToolSource,
        name: &PullName,
        read: impl Future<Output = Result<PullChange, Failed>> + Send,
        version: &str,
        guide: Value,
    ) -> Result<(), Failed> {
        let changes = self.changes_service()?;
        let id = source.conversation();
        changes
            .set_pull_guide(name, read, &id.to_string(), version, guide)
            .await?;
        Ok(self.kept_while_there(&changes, id).await?)
    }

    async fn changes_of(
        &self,
        id: &ConversationId,
        page: Option<&str>,
        person: Option<&ConversationCaller>,
    ) -> Result<ConversationChanges, ChangesFailure> {
        let changes = self.changes_service()?;
        let read = match self.conversation_folder(id).await? {
            ConversationFolder::Folder(folder) => match page {
                None => {
                    let with = self.compared_with(id, &folder).await?;
                    changes.read(&folder, with.as_ref()).await?
                }
                Some(version) => changes.read_page(&folder, version).await?,
            },
            ConversationFolder::Elsewhere => return Ok(ConversationChanges::Elsewhere),
            ConversationFolder::Missing => ChangesRead::FolderMissing,
        };
        self.told_to(person, read).await
    }

    async fn write_guide(
        &self,
        id: &ConversationId,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesFailure> {
        let (changes, folder) = self.folder_for_changes(id).await?;
        let with = self.compared_with(id, &folder).await?;
        let stored = changes
            .set_guide(&folder, with.as_ref(), &id.to_string(), version, guide)
            .await?;
        self.kept_while_there(&changes, id).await?;
        Ok(stored)
    }

    async fn kept_while_there(
        &self,
        changes: &ChangesService,
        id: &ConversationId,
    ) -> Result<(), ChangesFailure> {
        let writer = id.to_string();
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
        Ok(())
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

    pub(in crate::application::service) async fn compared_with(
        &self,
        id: &ConversationId,
        folder: &Path,
    ) -> Result<Option<ComparedWith>, ChangesFailure> {
        let Some(copies) = self.inner.environment.working_copies() else {
            return Ok(None);
        };
        let holder = self
            .copy_holder(id)
            .map_err(|_| ChangesFailure::Unavailable)?;
        if copies.folder(&holder)?.as_deref() != Some(folder) {
            return Ok(None);
        }
        let start = copies.start_of_work(holder).await?;
        Ok(start.and_then(|start| {
            Some(ComparedWith {
                branch: start.branch,
                base: ObjectId::parse(&start.base)?,
            })
        }))
    }

    fn changes_service(&self) -> Result<Arc<ChangesService>, ChangesFailure> {
        self.inner
            .reading
            .changes
            .clone()
            .ok_or(ChangesFailure::Unavailable)
    }

    pub(in crate::application::service) async fn admit_changes(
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
                app_namespace: &nessa_auth_ports::domain::AppNamespace::DEFAULT,
            },
            action,
            resource: AccessResource::of(&record),
            held: None,
            request: RequestShape::default(),
            target: None,
        };
        let (answer, allowed, policies, reason) = match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { policies } => (Ok(()), true, policies, None),
            AccessDecision::Deny(AccessDenial::Forbidden { policies }) => (
                Err(ChangesFailure::NotFound),
                false,
                policies,
                Some("forbidden"),
            ),
            AccessDecision::Deny(AccessDenial::NotPermitted) => (
                Err(ChangesFailure::NotFound),
                false,
                Vec::new(),
                Some("not_permitted"),
            ),
            AccessDecision::Deny(AccessDenial::Unavailable) => (
                Err(ChangesFailure::Unavailable),
                false,
                Vec::new(),
                Some("policy_unavailable"),
            ),
        };
        let audit = self
            .inner
            .reading
            .changes_audit
            .as_ref()
            .ok_or(ChangesFailure::Unavailable)?;
        audit
            .record(ChangesAuditRecord {
                conversation: id.clone(),
                action: match action {
                    AccessAction::ChangesGuideWrite => "changes.guide_write",
                    _ => "changes.read",
                },
                organization: caller.organization_id.as_str().to_owned(),
                principal: caller.principal_id.as_str().to_owned(),
                surface: caller.surface_id.clone(),
                action_id: caller.action_id.clone(),
                allowed,
                policies: policies.iter().map(ToString::to_string).collect(),
                reason: reason.map(str::to_owned),
            })
            .await
            .map_err(|_| ChangesFailure::Unavailable)?;
        answer
    }
}

#[cfg(test)]
#[path = "../../../../tests/conversation/changes_admission.rs"]
mod tests;
