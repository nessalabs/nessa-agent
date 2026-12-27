//! Nessa's directory tools (#1461): a remote subject's list, read and write
//! in the one folder this computer granted it. The folder is walked from a
//! held handle first, so whether the path stays inside is a fact the
//! decision is given. One [`DirectoryAccess::decide_and_audit`] decides and
//! records each call, and the effect runs through the walked handle while
//! that decision is held, only under the grant revision the walk used. A
//! write first asks this computer's owner; only the owner's allow counts.
use super::super::sending::running::running_turn;
use super::super::ConversationService;
use crate::application::app_reviews::{
    fits, new_review_id, ReviewAnswerer, ReviewAsk, ReviewEnd, APP_REVIEW_DEADLINE,
};
use crate::application::drive_tools::{directory_subject, DIRECTORY_TOOL_SERVER};
use crate::application::{
    DirectoryAccess, DirectoryAnswerer, DirectoryApproval, DirectoryCall, DirectoryChange,
    DirectoryEntry, DirectoryFiles, DirectoryOperation, DirectoryStoreError, DirectoryTarget,
    McpAppRef, WalkRefusal, WalkedPath,
};
use crate::domain::ToolSource;
use crate::domain::{
    DirectoryCapabilities, DirectoryCapability, DirectoryConstraint, DirectoryGrant,
    DirectoryResource, DirectorySubject, DirectorySubjectKind, MAX_DIRECTORY_PATH_BYTES,
};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_conversation_core::ConversationId;
use std::sync::Arc;
use tokio::sync::watch;

/// The most entries one list answers.
pub const MAX_DIRECTORY_LIST_ENTRIES: usize = 1000;
/// The largest file one read answers.
pub const MAX_DIRECTORY_READ_BYTES: u64 = 1024 * 1024;
/// The most content one write takes. Smaller than a read: the whole write
/// arrives as one built-in MCP message, which has to fit
/// `MAX_BUILT_IN_LINE_BYTES` however the harness escapes it.
pub const MAX_DIRECTORY_WRITE_BYTES: usize = 256 * 1024;
const _: () = assert!(
    nessa_mcp_servers::application::MAX_BUILT_IN_LINE_BYTES
        == 64 * 1024 + 12 * (MAX_DIRECTORY_WRITE_BYTES + MAX_DIRECTORY_PATH_BYTES)
);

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

/// The environment a folder on this computer is named in.
pub(super) const LOCAL_ENVIRONMENT: &str = "local";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderGrantError {
    Invalid,
    NotAllowed,
    NotRecorded,
    Unusable(WalkRefusal),
    Conflict,
    Unavailable,
    Gone,
    TooMany,
}

fn receiver_subject(receiver: &str) -> Result<DirectorySubject, FolderGrantError> {
    DirectorySubject::new(DirectorySubjectKind::Receiver, receiver.to_owned())
        .map_err(|_| FolderGrantError::Invalid)
}

pub(super) fn call_of(change: &DirectoryChange) -> DirectoryCall {
    DirectoryCall {
        conversation: String::new(),
        call: change.request.clone(),
        initiator: change.initiator.clone(),
        surface: change.surface.clone(),
    }
}

/// Ask the folder policy whether `change`'s caller may `action` the grant
/// of `subject`, and record the answer.
pub(super) fn manage(
    directory: &DirectoryAccess,
    subject: &DirectorySubject,
    action: &'static str,
    named: &str,
    paired: bool,
    target: DirectoryTarget,
    change: &DirectoryChange,
) -> Result<(), FolderGrantError> {
    let operation = DirectoryOperation::Manage {
        action,
        paired,
        owns_target: target.owned,
        target_active: target.active,
    };
    let call = call_of(change);
    let decided = directory.decide_and_audit(subject, &operation, named, &call, None);
    match (decided.allowed, decided.recorded) {
        (true, _) => Ok(()),
        (false, false) => Err(FolderGrantError::NotRecorded),
        (false, true) => Err(FolderGrantError::NotAllowed),
    }
}

impl From<DirectoryStoreError> for FolderGrantError {
    fn from(error: DirectoryStoreError) -> Self {
        match error {
            DirectoryStoreError::Unavailable => Self::Unavailable,
            DirectoryStoreError::Conflict => Self::Conflict,
        }
    }
}

/// How much of a write the owner's review shows.
const MAX_SHOWN_WRITE_BYTES: usize = 4096;

/// What the owner's review of a write shows: its path, its size and the
/// longest start of `content`, cut on a character boundary and at most
/// [`MAX_SHOWN_WRITE_BYTES`], whose review fits once encoded. `None` when
/// not even the path fits.
fn shown_write(review: &str, app: &McpAppRef, path: &str, content: &str) -> Option<String> {
    let shown = |end: usize| {
        serde_json::json!({"path": path, "bytes": content.len(), "content": &content[..end]})
            .to_string()
    };
    let fitting = |end: usize| {
        fits(
            review,
            ReviewAsk::WriteFolder,
            app,
            DIRECTORY_TOOL_SERVER,
            "directory_write",
            &shown(end),
        )
    };
    let ends: Vec<usize> = content
        .char_indices()
        .map(|(at, _)| at)
        .chain([content.len()])
        .take_while(|end| *end <= MAX_SHOWN_WRITE_BYTES)
        .collect();
    let fitting_ends = ends.partition_point(|end| fitting(*end));
    fitting_ends.checked_sub(1).map(|last| shown(ends[last]))
}

pub(super) fn code(refusal: WalkRefusal) -> String {
    match refusal {
        WalkRefusal::Leaves => "outside_folder",
        WalkRefusal::Missing => "not_found",
        WalkRefusal::Exists => "file_exists",
        WalkRefusal::Changed => "file_changed",
        WalkRefusal::NotFolder => "not_a_folder",
        WalkRefusal::Special => "not_a_file",
        WalkRefusal::TooLarge => "too_large",
        WalkRefusal::Io => "unreadable",
        WalkRefusal::Unsupported => "unsupported",
    }
    .to_owned()
}

impl ConversationService {
    pub(in crate::application::service) fn directory_files(
        &self,
    ) -> Option<Arc<dyn DirectoryFiles>> {
        self.inner.tools.directory_files.get().cloned()
    }

    /// Bind this computer's directory grants and the folder they open:
    /// every call of a constrained subject's turn is then decided by them.
    pub fn bind_directory_access(
        &self,
        directory: Arc<DirectoryAccess>,
        files: Arc<dyn DirectoryFiles>,
    ) {
        let _ = self.inner.directory.set(directory);
        let _ = self.inner.tools.directory_files.set(files);
    }

    pub(super) fn directory(
        &self,
    ) -> Result<(Arc<DirectoryAccess>, Arc<dyn DirectoryFiles>), String> {
        match (
            self.inner.directory.get().cloned(),
            self.inner.tools.directory_files.get().cloned(),
        ) {
            (Some(directory), Some(files)) => Ok((directory, files)),
            _ => Err("directory_unavailable".to_owned()),
        }
    }

    /// Share the folder at `path` with the paired `receiver`, replacing the
    /// one it held, when the folder policy allows `change`'s caller to:
    /// `paired` is whether that caller is a paired session, `target` what
    /// the pairing it named is. Then every open conversation of `receiver`
    /// whose agent cannot keep the grant is stopped. The answer is the
    /// grant's revision.
    pub async fn share_folder(
        &self,
        receiver: &str,
        path: String,
        capabilities: Vec<DirectoryCapability>,
        change: DirectoryChange,
        paired: bool,
        target: DirectoryTarget,
    ) -> Result<i64, FolderGrantError> {
        let (directory, files) = self
            .directory()
            .map_err(|_| FolderGrantError::NotRecorded)?;
        let subject = receiver_subject(receiver)?;
        let grant = DirectoryCapabilities::new(&capabilities)
            .and_then(|capabilities| DirectoryGrant::new(capabilities, Vec::new()))
            .map_err(|_| FolderGrantError::Invalid)?;
        let actor = ActionContext::new(&change.initiator, &change.surface, &change.request)
            .map_err(|_| FolderGrantError::Invalid)?;
        let revision = nessa_telemetry::blocking(move || {
            manage(
                &directory, &subject, "share", "share", paired, target, &change,
            )?;
            let folder = files.folder(&path).map_err(FolderGrantError::Unusable)?;
            let resource = DirectoryResource::from_canonical(LOCAL_ENVIRONMENT.into(), folder)
                .map_err(|_| FolderGrantError::Invalid)?;
            directory
                .share(&subject, &resource, &grant, &change)
                .map_err(FolderGrantError::from)
        })
        .await
        .map_err(|_| FolderGrantError::Unavailable)??;
        self.stop_unkept_turns(receiver, &actor).await;
        Ok(revision)
    }

    /// Stop each open conversation `receiver` holds a grant on whose agent
    /// cannot keep a folder grant: a turn admitted there before the share
    /// would run unbounded. Each closes under its submission lock, so a
    /// message admitted on its way lands first and goes with it; one after
    /// the share is refused at admission.
    async fn stop_unkept_turns(&self, receiver: &str, actor: &ActionContext) {
        let Some(drive) = self.inner.drive.get() else {
            return;
        };
        let open: Vec<ConversationId> = {
            let conversations = self.inner.conversations.lock().await;
            conversations
                .iter()
                .filter(|(_, slot)| {
                    slot.value
                        .get()
                        .and_then(|live| live.as_ref().ok())
                        .is_some_and(|live| {
                            !live
                                .tool_source
                                .is_some_and(ToolSource::keeps_folder_grants)
                        })
                })
                .map(|(id, _)| id.clone())
                .collect()
        };
        for id in open {
            if !matches!(drive.grants.held_grant(&id, receiver).await, Ok(None)) {
                if let Err(error) = self.stop_after_submissions(&id, actor).await {
                    tracing::warn!(conversation = %id, ?error, "a turn a folder grant cannot hold is not confirmed stopped");
                }
            }
        }
    }

    /// Revoke the folder `receiver` holds, when the folder policy allows
    /// `change`'s caller to; `None` when it held none.
    pub async fn revoke_folder(
        &self,
        receiver: &str,
        change: DirectoryChange,
        paired: bool,
        target: DirectoryTarget,
    ) -> Result<Option<i64>, FolderGrantError> {
        let (directory, _) = self
            .directory()
            .map_err(|_| FolderGrantError::NotRecorded)?;
        let subject = receiver_subject(receiver)?;
        nessa_telemetry::blocking(move || {
            manage(
                &directory, &subject, "revoke", "revoke", paired, target, &change,
            )?;
            directory
                .revoke(&subject, &change)
                .map_err(FolderGrantError::from)
        })
        .await
        .map_err(|_| FolderGrantError::Unavailable)?
    }

    /// Every receiver that holds or held a folder, when the folder policy
    /// allows `change`'s caller to list them.
    pub async fn folder_grants(
        &self,
        change: DirectoryChange,
        paired: bool,
    ) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, FolderGrantError> {
        let (directory, _) = self
            .directory()
            .map_err(|_| FolderGrantError::NotRecorded)?;
        let caller =
            DirectorySubject::new(DirectorySubjectKind::Principal, change.initiator.clone())
                .map_err(|_| FolderGrantError::Invalid)?;
        let anyone = DirectoryTarget {
            owned: false,
            active: false,
        };
        nessa_telemetry::blocking(move || {
            manage(&directory, &caller, "list", "list", paired, anyone, &change)?;
            let mut held = directory.list().map_err(FolderGrantError::from)?;
            held.retain(|(subject, _)| subject.kind() != DirectorySubjectKind::Project);
            Ok(held)
        })
        .await
        .map_err(|_| FolderGrantError::Unavailable)?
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
        if request.path().len() > MAX_DIRECTORY_PATH_BYTES {
            return Err("path_too_long".to_owned());
        }
        if let DirectoryToolRequest::Write { content, .. } = &request {
            if content.len() > MAX_DIRECTORY_WRITE_BYTES {
                return Err("too_large".to_owned());
            }
        }
        let (directory, files) = self.directory()?;
        let live = self.live(source).await.ok_or_else(unavailable)?;
        let snapshot = live
            .agent
            .session()
            .snapshot()
            .await
            .ok_or_else(unavailable)?;
        let (_, execution, actor, initiation) =
            running_turn(&snapshot, call).ok_or_else(unavailable)?;
        let subject = directory_subject(&initiation).ok_or("no_folder_grant")?;
        let path = request.path().to_owned();
        let (walk, subject) = {
            let directory = directory.clone();
            nessa_telemetry::blocking(move || {
                Walk::new(&directory, files.as_ref(), &subject, &path).map(|walk| (walk, subject))
            })
            .await
            .map_err(|_| unavailable())??
        };
        let approval = match &request {
            // Nothing to ask the owner about without a live grant or a path
            // inside it; the decision refuses it.
            DirectoryToolRequest::Write { path, content } if walk.may_ask() => {
                self.review_write(&live, execution.as_str(), call, path, content, &mut stop)
                    .await
            }
            _ => DirectoryApproval::not_asked(),
        };
        let call = DirectoryCall {
            conversation: source.to_string(),
            call: call.to_owned(),
            initiator: subject.id().to_owned(),
            surface: actor.surface_id().to_owned(),
        };
        nessa_telemetry::blocking(move || {
            walk.finish(&directory, &subject, request, approval, &call)
        })
        .await
        .map_err(|_| unavailable())?
    }

    /// Ask this computer's owner to allow the write, and wait for the
    /// answer. Whose answer allows it is the folder policy's to decide.
    async fn review_write(
        &self,
        live: &super::super::LiveConversation,
        execution: &str,
        call: &str,
        path: &str,
        content: &str,
        stop: &mut watch::Receiver<bool>,
    ) -> DirectoryApproval {
        let app = McpAppRef {
            execution_id: execution.to_owned(),
            tool_id: call.to_owned(),
            instance_id: DIRECTORY_TOOL_SERVER.to_owned(),
        };
        let review = new_review_id();
        let ended = |answer, answerer: Option<&ReviewAnswerer>| DirectoryApproval {
            review: review.clone(),
            answer,
            answerer: answerer.map(|by| DirectoryAnswerer {
                principal: by.principal_id.as_str().to_owned(),
                owner: by.owner,
            }),
        };
        let Some(shown) = shown_write(&review, &app, path, content) else {
            return ended("not_asked", None);
        };
        let Ok(waiting) = live.app_reviews.open(
            live.app_epoch,
            review.clone(),
            ReviewAsk::WriteFolder,
            &app,
            DIRECTORY_TOOL_SERVER,
            "directory_write",
            &shown,
        ) else {
            return ended("withdrawn", None);
        };
        let waited = waiting.ended(APP_REVIEW_DEADLINE);
        tokio::pin!(waited);
        let end = tokio::select! {
            end = &mut waited => end,
            _ = stop.wait_for(|stopped| *stopped) => return ended("withdrawn", None),
        };
        match &end {
            ReviewEnd::Allowed(by) | ReviewEnd::AllowedForApp(by) => ended("allowed", Some(by)),
            ReviewEnd::Denied(by) => ended("denied", Some(by)),
            ReviewEnd::Expired => ended("expired", None),
            ReviewEnd::Withdrawn { .. } => ended("withdrawn", None),
        }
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
        approval: DirectoryApproval,
        call: &DirectoryCall,
    ) -> Result<DirectoryToolAnswer, String> {
        let approval = matches!(request, DirectoryToolRequest::Write { .. }).then_some(approval);
        self.carry_out(
            directory,
            subject,
            approval,
            request.path(),
            call,
            |walked| match &request {
                DirectoryToolRequest::List { .. } => walked
                    .list(MAX_DIRECTORY_LIST_ENTRIES)
                    .map(DirectoryToolAnswer::Listed),
                DirectoryToolRequest::Read { .. } => walked
                    .read(MAX_DIRECTORY_READ_BYTES)
                    .map(DirectoryToolAnswer::Read),
                DirectoryToolRequest::Write { content, .. } => walked
                    .write(content.as_bytes())
                    .map(|()| DirectoryToolAnswer::Written),
            },
        )
    }

    pub(crate) fn carry_out<T>(
        self,
        directory: &DirectoryAccess,
        subject: &DirectorySubject,
        approval: Option<DirectoryApproval>,
        target: &str,
        call: &DirectoryCall,
        effect: impl FnOnce(&dyn WalkedPath) -> Result<T, WalkRefusal>,
    ) -> Result<T, String> {
        let operation = |within| match approval.clone() {
            Some(approval) => DirectoryOperation::Write { within, approval },
            None => DirectoryOperation::Read { within },
        };
        let _change = approval.is_some().then(|| directory.one_change_at_a_time());
        let decided = directory.decide_and_audit(
            subject,
            &operation(self.within()),
            target,
            call,
            Some(self.revision),
        );
        if let Some(refusal) = decided.refusal() {
            return Err(refusal);
        }
        let ran = self.walked.and_then(|walked| effect(walked.as_ref()));
        drop(decided);
        match ran {
            // The final name led outside only when it was opened: that is
            // decided and recorded as the outside path it was.
            Err(WalkRefusal::Leaves) => {
                let decided = directory.decide_and_audit(
                    subject,
                    &operation(false),
                    target,
                    call,
                    Some(self.revision),
                );
                Err(decided
                    .refusal()
                    .unwrap_or_else(|| code(WalkRefusal::Leaves)))
            }
            ran => ran.map_err(code),
        }
    }
}

#[cfg(all(test, unix))]
#[path = "../../../../tests/conversation/directory_tools.rs"]
pub(super) mod tests;
