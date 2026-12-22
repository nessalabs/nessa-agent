use crate::domain::{CommentAuthor, CommentAuthorKind, CommentChange, CommentReply, CommentThread};
use nessa_sdk::application::agent_execution::{permissions::ActionContext, sessions::ArtifactId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentWrite {
    pub artifact: ArtifactId,
    pub by: ActionContext,
    pub written_by: CommentAuthorKind,
    pub execution: Option<String>,
    pub at_ms: u64,
    pub change: CommentChange,
}

impl CommentWrite {
    pub fn author(&self) -> CommentAuthor {
        CommentAuthor {
            kind: self.written_by,
            person: self.by.principal_id().to_owned(),
            surface: self.by.surface_id().to_owned(),
            execution: self.execution.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentsRead {
    pub threads: Vec<CommentThread>,
    pub more: bool,
    pub newest: u32,
    pub change: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepliesRead {
    pub newest_first: Vec<CommentReply>,
    pub more: bool,
    pub change: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentWritten {
    pub thread: CommentThread,
    pub newest: u32,
    pub change: u64,
    pub added: bool,
}
