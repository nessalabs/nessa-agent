use super::super::ConversationService;
use crate::application::AgentToolSource;
use nessa_agent_ports::agent_execution::sessions::{PostRecordError, PostText};

/// Why `post_message` did not record a post.
#[derive(Debug)]
pub enum PostWriteError {
    /// The conversation is not open here, so its history is not held.
    Unavailable,
    /// Recorded, but not yet saved: the next save carries it.
    NotSaved,
    /// The conversation shows everything its agent says.
    ShowsEverything,
    /// The turn made as many posts as a turn may.
    TooMany,
}

impl PostWriteError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable => "post_unavailable",
            Self::NotSaved => "post_not_saved",
            Self::ShowsEverything => "chat_shows_everything",
            Self::TooMany => "too_many_posts",
        }
    }
}

impl ConversationService {
    /// Record `text`, posted by the turn of the conversation `source`
    /// admitted, and make it the conversation's last line in a list.
    pub async fn agent_post(
        &self,
        source: &AgentToolSource,
        text: PostText,
    ) -> Result<(), PostWriteError> {
        let live = self
            .live(&source.source)
            .await
            .ok_or(PostWriteError::Unavailable)?;
        let recorded = live
            .agent
            .session()
            .record_post(source.execution.clone(), text.clone())
            .await;
        self.inner.live_changes.publish(&source.source);
        recorded.map_err(|error| match error {
            PostRecordError::Storage(_) => PostWriteError::NotSaved,
            PostRecordError::ShowsEverything => PostWriteError::ShowsEverything,
            PostRecordError::TooMany => PostWriteError::TooMany,
            PostRecordError::NotLoaded | PostRecordError::UnknownTurn => {
                PostWriteError::Unavailable
            }
        })?;
        drop(live);
        self.summarize_reply(&source.source, text.as_str()).await;
        Ok(())
    }
}
