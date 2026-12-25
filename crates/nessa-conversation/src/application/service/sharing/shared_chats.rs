use super::super::{
    list_entries, listed_ids, ConversationCaller, ConversationError, ConversationService,
};
use crate::application::{ListedConversation, Reader};
use crate::domain::{ChannelId, ConversationRefusal};
use nessa_session_view::view::ConversationListEntry;

pub const MAX_SHARED_CHATS: usize = 200;

/// The chats of one project a caller may read, newest first, and whether
/// the answer left none out.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedChats {
    pub chats: Vec<ConversationListEntry>,
    pub complete: bool,
}

impl ConversationService {
    pub async fn shared_chats(
        &self,
        caller: &ConversationCaller,
        channel: &str,
    ) -> Result<SharedChats, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let none = SharedChats {
            chats: Vec::new(),
            complete: true,
        };
        let (Ok(channel), Some(store)) = (ChannelId::new(channel), self.channel_store()) else {
            return Ok(none);
        };
        let ids = store.conversations_in(&channel).await?;
        if ids.is_empty() {
            return Ok(none);
        }
        let listed = self
            .inner
            .listing
            .listed(&ids, false, &Reader::Owner)
            .await?;
        let mut admitted: Vec<ListedConversation> = Vec::with_capacity(listed.len());
        for row in listed {
            match self.access().admit_reader(&row.conversation, caller) {
                Ok(()) => admitted.push(row),
                Err(ConversationRefusal::NotFound | ConversationRefusal::Deleted) => {}
                Err(ConversationRefusal::Unavailable) => return Err(ConversationError::Metadata),
            }
        }
        admitted.sort_by(|left, right| {
            right
                .summary
                .updated_at_ms()
                .cmp(&left.summary.updated_at_ms())
                .then_with(|| {
                    left.conversation
                        .id()
                        .to_string()
                        .cmp(&right.conversation.id().to_string())
                })
        });
        let complete = admitted.len() <= MAX_SHARED_CHATS;
        admitted.truncate(MAX_SHARED_CHATS);
        let running = self.running_ids(&admitted).await;
        let channels = self.listed_channels(listed_ids(&admitted)).await?;
        Ok(SharedChats {
            chats: list_entries(
                &admitted,
                &running,
                &channels,
                &Reader::Owner,
                &self.asks_for_list(caller),
            ),
            complete,
        })
    }
}
