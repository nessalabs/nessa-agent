//! Nessa's directory tools (#1461): a remote subject's list, read and write
//! in the one folder this computer granted it. The folder is walked from a
//! held handle first, so whether the path stays inside is a fact the
//! decision is given. One [`DirectoryAccess::decide_and_audit`] decides and
//! records each call, and the effect runs through the walked handle while
//! that decision is held, only under the grant revision the walk used. A
//! write first asks this computer's owner; only the owner's allow counts.
use super::running::running_turn;
use super::ConversationService;
use crate::application::app_reviews::{new_review_id, ReviewAsk, ReviewEnd, APP_REVIEW_DEADLINE};
use crate::application::drive_tools::{directory_subject, DIRECTORY_TOOL_SERVER};
use crate::application::{
    DirectoryAccess, DirectoryCall, DirectoryEntry, DirectoryFiles, DirectoryOperation, McpAppRef,
    WalkRefusal, WalkedPath,
};
use crate::domain::{DirectoryConstraint, DirectorySubject};
use nessa_protocol::conversation::domain::ConversationId;
use std::sync::Arc;
use tokio::sync::watch;

/// The most entries one list answers.
pub const MAX_DIRECTORY_LIST_ENTRIES: usize = 1000;
/// The largest file one read answers.
pub const MAX_DIRECTORY_READ_BYTES: u64 = 1024 * 1024;

pub enum DirectoryToolRequest {
    List { path: String },
    Read { path: String },
    Write { path: String, content: String },
}

impl DirectoryToolRequest {
    fn path(&self) -> &str {
        match self {
            Self::List { path } | Self::Read { path } | Self::Write { path, .. } => path,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DirectoryToolAnswer {
    Listed(Vec<DirectoryEntry>),
    Read(Vec<u8>),
    Written,
}

fn code(refusal: WalkRefusal) -> String {
    match refusal {
        WalkRefusal::Leaves => "outside_folder",
        WalkRefusal::Missing => "not_found",
        WalkRefusal::Special => "not_a_file",
        WalkRefusal::TooLarge => "too_large",
        WalkRefusal::Io => "unreadable",
        WalkRefusal::Unsupported => "unsupported",
    }
    .to_owned()
}

impl ConversationService {
    /// Bind this computer's directory grants and the folder they open:
    /// every call of a constrained subject's turn is then decided by them.
    pub fn bind_directory_access(
        &self,
        directory: Arc<DirectoryAccess>,
        files: Arc<dyn DirectoryFiles>,
    ) {
        let _ = self.inner.directory.set(directory);
        let _ = self.inner.directory_files.set(files);
    }

    /// Run `request` for the subject whose running turn in `source` made
    /// `call`. The answer is an error code the agent is shown.
    pub async fn directory_tool(
        &self,
        source: &ConversationId,
        call: &str,
        request: DirectoryToolRequest,
        mut stop: watch::Receiver<bool>,
    ) -> Result<DirectoryToolAnswer, String> {
        let unavailable = || "directory_unavailable".to_owned();
        if let DirectoryToolRequest::Write { content, .. } = &request {
            if content.len() as u64 > MAX_DIRECTORY_READ_BYTES {
                return Err("too_large".to_owned());
            }
        }
        let (Some(directory), Some(files)) = (
            self.inner.directory.get().cloned(),
            self.inner.directory_files.get().cloned(),
        ) else {
            return Err(unavailable());
        };
        let live = self.live(source).await.ok_or_else(unavailable)?;
        let snapshot = live
            .agent
            .session_manager()
            .snapshot()
            .await
            .ok_or_else(unavailable)?;
        let (_, execution, actor, initiation) =
            running_turn(&snapshot, call).ok_or_else(unavailable)?;
        let subject = directory_subject(&initiation).ok_or("no_folder_grant")?;
        let path = request.path().to_owned();
        let (walk, subject) = {
            let directory = directory.clone();
            tokio::task::spawn_blocking(move || {
                Walk::new(&directory, files.as_ref(), &subject, &path).map(|walk| (walk, subject))
            })
            .await
            .map_err(|_| unavailable())??
        };
        let owner_approved = match &request {
            // Nothing to ask the owner about without a live grant or a path
            // inside it; the decision refuses it.
            DirectoryToolRequest::Write { path, content } if walk.may_ask() => {
                self.owner_allows_write(&live, execution.as_str(), call, path, content, &mut stop)
                    .await
            }
            _ => false,
        };
        let call = DirectoryCall {
            conversation: source.to_string(),
            call: call.to_owned(),
            initiator: subject.id().to_owned(),
            surface: actor.surface_id().to_owned(),
        };
        tokio::task::spawn_blocking(move || {
            walk.finish(&directory, &subject, request, owner_approved, &call)
        })
        .await
        .map_err(|_| unavailable())?
    }

    /// Ask this computer's owner to allow the write, and wait for them.
    async fn owner_allows_write(
        &self,
        live: &super::LiveConversation,
        execution: &str,
        call: &str,
        path: &str,
        content: &str,
        stop: &mut watch::Receiver<bool>,
    ) -> bool {
        let shown = serde_json::json!({"path": path, "bytes": content.len()}).to_string();
        let app = McpAppRef {
            execution_id: execution.to_owned(),
            tool_id: call.to_owned(),
            instance_id: DIRECTORY_TOOL_SERVER.to_owned(),
        };
        let Ok(waiting) = live.app_reviews.open(
            live.app_epoch,
            new_review_id(),
            ReviewAsk::WriteFolder,
            &app,
            DIRECTORY_TOOL_SERVER,
            "directory_write",
            &shown,
        ) else {
            return false;
        };
        let ended = waiting.ended(APP_REVIEW_DEADLINE);
        tokio::pin!(ended);
        let end = tokio::select! {
            end = &mut ended => end,
            _ = stop.wait_for(|stopped| *stopped) => return false,
        };
        matches!(end, ReviewEnd::Allowed(_))
    }
}

/// The folder walked under the grant revision it was read at.
pub(crate) struct Walk {
    revision: Option<i64>,
    walked: Result<Box<dyn WalkedPath>, WalkRefusal>,
}

impl Walk {
    pub(crate) fn new(
        directory: &DirectoryAccess,
        files: &dyn DirectoryFiles,
        subject: &DirectorySubject,
        path: &str,
    ) -> Result<Self, String> {
        Ok(match directory.constraint(subject) {
            Ok(Some(DirectoryConstraint::Live {
                resource, revision, ..
            })) => Self {
                revision: Some(revision),
                walked: files.walk(resource.canonical_path(), path),
            },
            Ok(_) => Self {
                revision: None,
                walked: Err(WalkRefusal::Missing),
            },
            Err(_) => return Err("directory_unavailable".to_owned()),
        })
    }

    fn within(&self) -> bool {
        !matches!(self.walked, Err(WalkRefusal::Leaves))
    }

    fn may_ask(&self) -> bool {
        self.revision.is_some() && self.within()
    }

    /// Decide and record the call, then run it through the walked handle
    /// while the decision is held, only under the revision walked.
    pub(crate) fn finish(
        self,
        directory: &DirectoryAccess,
        subject: &DirectorySubject,
        request: DirectoryToolRequest,
        owner_approved: bool,
        call: &DirectoryCall,
    ) -> Result<DirectoryToolAnswer, String> {
        let within = self.within();
        let operation = match request {
            DirectoryToolRequest::Write { .. } => DirectoryOperation::Write {
                within,
                owner_approved,
            },
            _ => DirectoryOperation::Read { within },
        };
        let decided = directory.decide_and_audit(subject, &operation, request.path(), call);
        if let Some(refusal) = decided.refusal() {
            return Err(refusal);
        }
        // A grant changed since the walk may name another folder.
        if decided
            .constraint
            .as_ref()
            .map(DirectoryConstraint::revision)
            != self.revision
        {
            return Err("grant_changed".to_owned());
        }
        let ran = self.walked.and_then(|walked| match &request {
            DirectoryToolRequest::List { .. } => walked
                .list(MAX_DIRECTORY_LIST_ENTRIES)
                .map(DirectoryToolAnswer::Listed),
            DirectoryToolRequest::Read { .. } => walked
                .read(MAX_DIRECTORY_READ_BYTES)
                .map(DirectoryToolAnswer::Read),
            DirectoryToolRequest::Write { content, .. } => walked
                .write(content.as_bytes())
                .map(|()| DirectoryToolAnswer::Written),
        });
        drop(decided);
        match ran {
            // The final name led outside only when it was opened: that is
            // decided and recorded as the outside path it was.
            Err(WalkRefusal::Leaves) => {
                let outside = match operation {
                    DirectoryOperation::Write { owner_approved, .. } => DirectoryOperation::Write {
                        within: false,
                        owner_approved,
                    },
                    _ => DirectoryOperation::Read { within: false },
                };
                let decided = directory.decide_and_audit(subject, &outside, request.path(), call);
                Err(decided
                    .refusal()
                    .unwrap_or_else(|| code(WalkRefusal::Leaves)))
            }
            ran => ran.map_err(code),
        }
    }
}

#[cfg(all(test, unix))]
#[path = "../../../tests/conversation/directory_tools.rs"]
mod tests;
