use crate::domain::{
    CommentAuthor, CommentChange, CommentId, CommentRefusal, CommentReply, CommentThread,
};
use async_trait::async_trait;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;
use std::collections::HashMap;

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
    pub more: bool,
    pub changes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepliesRead {
    pub newest_first: Vec<CommentReply>,
    pub more: bool,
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
        after: Option<u64>,
    ) -> Result<CommentsRead, CommentStoreError>;

    async fn replies(
        &self,
        conversation: &ConversationId,
        artifact: &ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<RepliesRead, CommentStoreError>;

    async fn change_counts(
        &self,
        conversation: &ConversationId,
    ) -> Result<HashMap<ArtifactId, u64>, CommentStoreError>;

    /// How many threads each artifact of `conversation` holds that are not
    /// resolved; an artifact with none is left out.
    async fn open_threads(
        &self,
        conversation: &ConversationId,
    ) -> Result<HashMap<ArtifactId, u32>, CommentStoreError>;

    /// Whether the store holds `thread` on `artifact`, resolved or not.
    async fn holds_thread(
        &self,
        conversation: &ConversationId,
        artifact: &ArtifactId,
        thread: CommentId,
    ) -> Result<bool, CommentStoreError>;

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
