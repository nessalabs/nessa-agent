use crate::domain::{CommentAuthor, CommentChange, CommentRefusal, CommentThread};
use async_trait::async_trait;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentWrite {
    pub conversation: ConversationId,
    pub artifact: ArtifactId,
    pub principal: String,
    pub request: String,
    pub author: CommentAuthor,
    pub at_ms: u64,
    pub change: CommentChange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentsRead {
    pub threads: Vec<CommentThread>,
    pub changes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentWritten {
    pub thread: CommentThread,
    pub changes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentStoreError {
    Refused(CommentRefusal),
    ChatGone,
    Conflict,
    Corrupt(String),
    Unavailable(String),
    Deposed,
}

#[async_trait]
pub trait ArtifactCommentStore: Send + Sync {
    async fn read(
        &self,
        conversation: &ConversationId,
        artifact: &ArtifactId,
    ) -> Result<CommentsRead, CommentStoreError>;

    async fn write(&self, write: CommentWrite) -> Result<CommentWritten, CommentStoreError>;

    async fn remove_artifact(
        &self,
        conversation: &ConversationId,
        artifact: &ArtifactId,
    ) -> Result<(), CommentStoreError>;

    async fn erase_conversation(
        &self,
        conversation: &ConversationId,
        at_ms: u64,
    ) -> Result<(), CommentStoreError>;
}
