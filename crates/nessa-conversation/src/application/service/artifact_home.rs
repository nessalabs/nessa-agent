use super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::application::{AccessAction, ArtifactListingIndex, Replaced};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

const MOST_OWED: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactHome {
    pub conversation: ConversationId,
    pub name: String,
}

impl ConversationService {
    pub async fn artifact_home(
        &self,
        caller: &ConversationCaller,
        artifact: &ArtifactId,
    ) -> Result<ArtifactHome, ConversationError> {
        caller.actor()?;
        let index = self
            .inner
            .artifact_listing
            .get()
            .cloned()
            .ok_or(ConversationError::MethodUnavailable)?;
        let id = artifact.to_string();
        let located = match index.store().locate(&id).await? {
            Some(located) => located,
            None => {
                let whole = self.catch_up(&index).await?;
                match index.store().locate(&id).await? {
                    Some(located) => located,
                    None if whole => return Err(ConversationError::ArtifactNotFound),
                    None => return Err(ConversationError::DeferredSourceUnavailable),
                }
            }
        };
        let conversation = ConversationId::new(&located.conversation)
            .map_err(|_| ConversationError::ArtifactNotFound)?;
        let record = load_conversation(self.inner.metadata.as_ref(), &conversation)
            .await?
            .ok_or(ConversationError::ArtifactNotFound)?;
        self.access().admit_to(
            AccessAction::ArtifactRead,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        Ok(ArtifactHome {
            conversation,
            name: located.name,
        })
    }

    async fn catch_up(&self, index: &ArtifactListingIndex) -> Result<bool, ConversationError> {
        let owed = index.store().owed_first(MOST_OWED + 1).await?;
        let mut whole = owed.len() <= MOST_OWED;
        for conversation in owed.iter().take(MOST_OWED) {
            whole &= matches!(
                self.drain_listing(index, conversation).await,
                Ok(Replaced::Cleared)
            );
        }
        Ok(whole)
    }
}
