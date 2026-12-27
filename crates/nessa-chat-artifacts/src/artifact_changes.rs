use crate::artifacts::store_error;
use crate::{supervised, ChatArtifacts};
use nessa_agent_ports::agent_execution::{permissions::ActionContext, sessions::ArtifactId};
use nessa_artifacts::application::{ChatLink, UnlinkBy};
use nessa_auth_core::Owner;
use nessa_chat_ports::{ChatArtifactAction, ChatCaller, ChatPortError};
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

impl ChatArtifacts {
    pub async fn delete_artifact(
        &self,
        caller: ChatCaller,
        artifact: ArtifactId,
    ) -> Result<(), ChatPortError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.facts().admit().await?;
            let actor = match service.facts().writing_app(&caller)? {
                Some(app) => Self::written_by(&caller, &app).actor()?,
                None => caller.actor()?,
            };
            let _admitted = match service.admit_artifact_deletion(&caller, artifact).await {
                Err(ChatPortError::ArtifactNotFound)
                    if matches!(
                        service.artifact_there(artifact).await,
                        Err(ChatPortError::ArtifactNotFound)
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
    ) -> Result<(), ChatPortError> {
        let at_ms = self.facts().now_ms();
        let removed = self.artifacts()?.delete(artifact, actor, at_ms).await;
        for chat in removed.map_err(store_error)?.outcome.chats {
            self.facts().notify_changed(&chat);
        }
        Ok(())
    }

    pub async fn link_artifact(
        &self,
        caller: ChatCaller,
        artifact: ArtifactId,
        chat: ConversationId,
    ) -> Result<bool, ChatPortError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.facts().admit().await?;
            service.link_admitted(&caller, artifact, &chat).await
        })
        .await
    }

    pub(crate) async fn link_admitted(
        &self,
        caller: &ChatCaller,
        artifact: ArtifactId,
        chat: &ConversationId,
    ) -> Result<bool, ChatPortError> {
        let actor = caller.actor()?;
        let _admitted = self
            .admit_artifact_change(ChatArtifactAction::ArtifactLink, caller, artifact)
            .await?;
        self.admit_chat_of_link(ChatArtifactAction::Act, caller, chat)
            .await?;
        let linked = self
            .artifacts()?
            .link(artifact, chat.clone(), actor, self.facts().now_ms())
            .await
            .map_err(store_error)?;
        if linked.applied {
            self.artifacts_changed(artifact).await;
        }
        Ok(linked.applied)
    }

    pub(crate) async fn link_asked_artifact_inner(
        &self,
        chat: &ConversationId,
        caller: &ChatCaller,
        artifact: ArtifactId,
    ) -> Result<(), ChatPortError> {
        match self.link_admitted(caller, artifact, chat).await {
            Ok(_)
            | Err(
                ChatPortError::ArtifactNotFound
                | ChatPortError::NotFound
                | ChatPortError::Deleted
                | ChatPortError::Unauthorized,
            ) => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub(crate) async fn admit_chat_of_link(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        chat: &ConversationId,
    ) -> Result<(), ChatPortError> {
        self.facts().admit_chat(action, chat, caller, false).await?;
        Ok(())
    }

    pub async fn unlink_artifact(
        &self,
        caller: ChatCaller,
        artifact: ArtifactId,
        chat: ConversationId,
    ) -> Result<bool, ChatPortError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.facts().admit().await?;
            let actor = caller.actor()?;
            let steady = service.facts().owners_steady().await;
            let standing = match service
                .admit_owned(
                    ChatArtifactAction::ArtifactUnlink,
                    &caller,
                    artifact,
                    &steady,
                )
                .await
            {
                Err(ChatPortError::ArtifactNotFound) => {
                    service
                        .admit_chat_of_link(ChatArtifactAction::ArtifactUnlink, &caller, &chat)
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
                    service.facts().now_ms(),
                )
                .await
                .map_err(store_error)?;
            if unlinked.applied {
                service.facts().notify_changed(&chat);
                service.artifacts_changed(artifact).await;
            }
            Ok(unlinked.applied)
        })
        .await
    }

    pub async fn artifact_chats(
        &self,
        caller: &ChatCaller,
        id: ArtifactId,
        after: Option<ConversationId>,
    ) -> Result<ArtifactChatsPage, ChatPortError> {
        let _admission = self.facts().admit().await?;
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
                    .ok_or(ChatPortError::InvalidInput)?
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

    pub(crate) async fn delete_owned_artifacts(
        &self,
        caller: &ChatCaller,
        owner: &Owner,
    ) -> Result<(), ChatPortError> {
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
                let steady = self.facts().owners_steady().await;
                let artifact = match self.artifact_as_owned(each.id, &steady).await {
                    Err(ChatPortError::ArtifactNotFound) => continue,
                    artifact => artifact?.0,
                };
                if &artifact.owner.owner != owner {
                    continue;
                }
                if !self.may_through(ChatArtifactAction::ArtifactDelete, caller, &artifact.owner)? {
                    return Err(ChatPortError::ArtifactNotFound);
                }
                match self.remove_artifact(each.id, caller.actor()?).await {
                    Ok(()) | Err(ChatPortError::ArtifactNotFound) => {}
                    Err(error) => return Err(error),
                }
            }
            after = Some(last);
        }
    }
}
