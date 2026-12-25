use super::super::{load_conversation, supervised, ConversationService};
use super::artifacts::store_error;
use crate::application::{AccessAction, ConversationCaller, ConversationError};
use nessa_agent_ports::agent_execution::{permissions::ActionContext, sessions::ArtifactId};
use nessa_artifacts::application::{ChatLink, UnlinkBy};
use nessa_auth::domain::Owner;
use nessa_conversation_core::ConversationId;

const OWNED_PAGE: usize = 256;

pub const ARTIFACT_CHATS_PAGE: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactChatRow {
    pub link: ChatLink,
    pub made: bool,
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactChatsPage {
    pub rows: Vec<ArtifactChatRow>,
    pub next: Option<ConversationId>,
}

impl ConversationService {
    pub async fn delete_artifact(
        &self,
        caller: ConversationCaller,
        artifact: ArtifactId,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            let actor = match service.writing_app(&caller)? {
                Some(app) => Self::written_by(&caller, &app).actor()?,
                None => caller.actor()?,
            };
            let _admitted = match service.admit_artifact_deletion(&caller, artifact).await {
                Err(ConversationError::ArtifactNotFound)
                    if matches!(
                        service.artifact_there(artifact).await,
                        Err(ConversationError::ArtifactNotFound)
                    ) =>
                {
                    None
                }
                admitted => Some(admitted?),
            };
            service.remove_artifact(artifact, actor).await
        })
        .await
    }

    async fn remove_artifact(
        &self,
        artifact: ArtifactId,
        actor: ActionContext,
    ) -> Result<(), ConversationError> {
        let at_ms = self.inner.clock.unix_milliseconds();
        let removed = self.artifacts()?.delete(artifact, actor, at_ms).await;
        for chat in removed.map_err(store_error)?.outcome.chats {
            self.inner.live_changes.publish(&chat);
        }
        Ok(())
    }

    pub async fn link_artifact(
        &self,
        caller: ConversationCaller,
        artifact: ArtifactId,
        chat: ConversationId,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            service.link_admitted(&caller, artifact, &chat).await
        })
        .await
    }

    pub(in crate::application::service) async fn link_admitted(
        &self,
        caller: &ConversationCaller,
        artifact: ArtifactId,
        chat: &ConversationId,
    ) -> Result<bool, ConversationError> {
        let actor = caller.actor()?;
        let _admitted = self
            .admit_artifact_change(AccessAction::ArtifactLink, caller, artifact)
            .await?;
        self.admit_chat_of_link(AccessAction::Act, caller, chat)
            .await?;
        let linked = self
            .artifacts()?
            .link(
                artifact,
                chat.clone(),
                actor,
                self.inner.clock.unix_milliseconds(),
            )
            .await
            .map_err(store_error)?;
        if linked.applied {
            self.artifacts_changed(artifact).await;
        }
        Ok(linked.applied)
    }

    pub(in crate::application::service) async fn link_asked_artifact(
        &self,
        chat: &ConversationId,
        caller: &ConversationCaller,
        artifact: ArtifactId,
    ) -> Result<(), ConversationError> {
        match self.link_admitted(caller, artifact, chat).await {
            Ok(_)
            | Err(
                ConversationError::ArtifactNotFound
                | ConversationError::NotFound
                | ConversationError::Deleted,
            ) => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub(in crate::application::service) async fn admit_chat_of_link(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        chat: &ConversationId,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), chat)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            action,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        Ok(())
    }

    pub async fn unlink_artifact(
        &self,
        caller: ConversationCaller,
        artifact: ArtifactId,
        chat: ConversationId,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            let actor = caller.actor()?;
            let steady = service.inner.owner_moves.steady().await;
            let standing = match service
                .admit_owned(AccessAction::ArtifactUnlink, &caller, artifact, &steady)
                .await
            {
                Err(ConversationError::ArtifactNotFound) => {
                    service
                        .admit_chat_of_link(AccessAction::ArtifactUnlink, &caller, &chat)
                        .await?;
                    UnlinkBy::ChatOwner
                }
                admitted => {
                    admitted?;
                    UnlinkBy::ArtifactOwner
                }
            };
            let unlinked = service
                .artifacts()?
                .unlink(
                    artifact,
                    chat.clone(),
                    actor,
                    standing,
                    service.inner.clock.unix_milliseconds(),
                )
                .await
                .map_err(store_error)?;
            if unlinked.applied {
                service.inner.live_changes.publish(&chat);
                service.artifacts_changed(artifact).await;
            }
            Ok(unlinked.applied)
        })
        .await
    }

    pub async fn artifact_chats(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
        after: Option<ConversationId>,
    ) -> Result<ArtifactChatsPage, ConversationError> {
        let _admission = self.admit().await?;
        let artifact = self.readable_artifact(caller, id).await?;
        let mut links = self.artifacts()?.chats(id).await.map_err(store_error)?;
        links.sort_by_key(|link| {
            (
                artifact.made_in.as_ref() != Some(&link.conversation),
                link.linked_at_ms,
                link.conversation.to_string(),
            )
        });
        let start = match &after {
            Some(after) => {
                1 + links
                    .iter()
                    .position(|link| &link.conversation == after)
                    .ok_or(ConversationError::InvalidInput)?
            }
            None => 0,
        };
        let mut rows = Vec::new();
        let mut last = None;
        for batch in links[start..].chunks(ARTIFACT_CHATS_PAGE) {
            let titles = self
                .readable_titles(caller, batch.iter().map(|link| link.conversation.clone()))
                .await?;
            for link in batch {
                if rows.len() == ARTIFACT_CHATS_PAGE {
                    return Ok(ArtifactChatsPage { rows, next: last });
                }
                last = Some(link.conversation.clone());
                if let Some(title) = titles.get(&link.conversation) {
                    rows.push(ArtifactChatRow {
                        made: artifact.made_in.as_ref() == Some(&link.conversation),
                        link: link.clone(),
                        title: title.clone(),
                    });
                }
            }
        }
        Ok(ArtifactChatsPage { rows, next: None })
    }

    pub(in crate::application::service) async fn delete_owned_artifacts(
        &self,
        caller: &ConversationCaller,
        owner: &Owner,
    ) -> Result<(), ConversationError> {
        let Some(store) = self.artifact_store() else {
            return Ok(());
        };
        let mut after = None;
        loop {
            let page = store
                .owned(owner.clone(), after, OWNED_PAGE)
                .await
                .map_err(store_error)?;
            let Some(last) = page.last().map(|changed| changed.id) else {
                return Ok(());
            };
            for each in page {
                let steady = self.inner.owner_moves.steady().await;
                let artifact = match self.artifact_as_owned(each.id, &steady).await {
                    Err(ConversationError::ArtifactNotFound) => continue,
                    artifact => artifact?.0,
                };
                if &artifact.owner.owner != owner {
                    continue;
                }
                let app = &artifact.owner.app;
                if !self.may_through(AccessAction::ArtifactDelete, caller, app, &artifact.owner)? {
                    return Err(ConversationError::ArtifactNotFound);
                }
                match self.remove_artifact(each.id, caller.actor()?).await {
                    Ok(()) | Err(ConversationError::ArtifactNotFound) => {}
                    Err(error) => return Err(error),
                }
            }
            after = Some(last);
        }
    }
}
