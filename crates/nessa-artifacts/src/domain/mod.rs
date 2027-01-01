mod blob_name;
mod comments;
mod file_name;
mod first_line;
mod place;

pub use blob_name::BlobName;
pub use comments::{
    admit_change, anchor_admitted, anchorable, fill_reply_page, fill_thread_page, outdated,
    ArtifactCommentLimits, CommentAnchor, CommentAuthor, CommentAuthorKind, CommentChange,
    CommentId, CommentRefusal, CommentReply, CommentText, CommentThread, CommentValueError,
    ReplyPage, ThreadPage, VersionText, ANCHORABLE_MEDIA_TYPE,
};
pub use file_name::FoldedName;
pub use first_line::{first_line_shows, shown_title, FirstLine, Opening};
pub use nessa_artifacts_core::investigation;
pub(crate) use nessa_artifacts_core::WriteAsk;
pub use nessa_artifacts_core::{
    Refusal, RoomLeft, WholeWriter, MAX_ARTIFACT_BYTES, MAX_CHAT_BYTES, MAX_CHAT_LINKS,
    MAX_FOLDERS, MAX_FOLDER_DEPTH, MAX_OWNER_BYTES, MAX_VERSIONS,
};
pub use place::{FolderId, Place, ProjectId};

pub const MAX_RECEIPTS: u64 = 4096;

const _: () =
    assert!(MAX_VERSIONS == nessa_agent_domain::agent_execution::prompts::ArtifactId::MAX_VERSIONS);
