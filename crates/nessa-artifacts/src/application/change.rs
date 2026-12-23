use super::{ArtifactOwner, VersionDraft};
use crate::domain::{CommentId, Place, ProjectId};
use crate::domain::{WholeWriter, WriteAsk};
use nessa_auth::domain::Owner;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactReplacement},
};
use nessa_sdk::domain::common::value_objects::Sha256Digest;
use sha2::{Digest, Sha256};

pub(crate) fn owner_text(owner: &Owner) -> String {
    format!(
        "{}/{}",
        owner.organization().as_str(),
        owner.subject().cedar_id()
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteRequest {
    id: String,
    ask: Sha256Digest,
}

impl WriteRequest {
    pub const MAX_ID_BYTES: usize = 256;

    pub fn new(id: impl Into<String>, ask: &[u8]) -> Option<Self> {
        let id = id.into();
        let fits =
            !id.is_empty() && id.len() <= Self::MAX_ID_BYTES && !id.chars().any(char::is_control);
        fits.then(|| Self {
            id,
            ask: Sha256Digest::from_bytes(Sha256::digest(ask).into()),
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn ask(&self) -> &Sha256Digest {
        &self.ask
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RequestScope {
    Chat(ConversationId),
    Maker(String),
    Artifact(ArtifactId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteTarget {
    Named {
        conversation: ConversationId,
        owner: ArtifactOwner,
        name: ArtifactName,
        fresh: ArtifactId,
        project: Option<ProjectId>,
    },
    Unlinked {
        owner: ArtifactOwner,
        name: ArtifactName,
        fresh: ArtifactId,
        place: Place,
    },
    Artifact {
        id: ArtifactId,
        chat: Option<WritingChat>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WritingChat {
    pub conversation: ConversationId,
    pub owner: Owner,
}

impl WriteTarget {
    pub(crate) fn request_scope(&self, principal: &str) -> RequestScope {
        match self {
            Self::Named { conversation, .. } => RequestScope::Chat(conversation.clone()),
            Self::Unlinked { .. } => RequestScope::Maker(principal.to_owned()),
            Self::Artifact { id, chat } => match chat {
                Some(chat) => RequestScope::Chat(chat.conversation.clone()),
                None => RequestScope::Artifact(*id),
            },
        }
    }

    pub(crate) fn chat(&self) -> Option<(&ConversationId, &Owner)> {
        match self {
            Self::Named {
                conversation,
                owner,
                ..
            } => Some((conversation, &owner.owner)),
            Self::Artifact { chat, .. } => {
                chat.as_ref().map(|chat| (&chat.conversation, &chat.owner))
            }
            Self::Unlinked { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionAsk {
    Publish,
    Whole {
        base: u32,
        by: WholeWriter,
        replaced: Option<ArtifactReplacement>,
    },
    Patch {
        from: u32,
        comment: Option<ArtifactId>,
    },
}

impl VersionAsk {
    pub(crate) fn rule(&self) -> WriteAsk {
        match self {
            Self::Publish => WriteAsk::Publish,
            Self::Whole { base, by, replaced } => WriteAsk::Whole {
                base: *base,
                by: *by,
                replaces: replaced.is_some(),
            },
            Self::Patch { from, .. } => WriteAsk::Patch { from: *from },
        }
    }

    pub(crate) fn replaced(&self) -> Option<&ArtifactReplacement> {
        match self {
            Self::Whole { replaced, .. } => replaced.as_ref(),
            Self::Publish | Self::Patch { .. } => None,
        }
    }

    pub(crate) fn comment(&self) -> Option<ArtifactId> {
        match self {
            Self::Patch { comment, .. } => *comment,
            Self::Publish | Self::Whole { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactWrite {
    pub target: WriteTarget,
    pub ask: VersionAsk,
    pub request: Option<WriteRequest>,
    pub version: VersionDraft,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub id: ArtifactId,
    pub version: u32,
    pub change: u64,
    pub added: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changed {
    pub id: ArtifactId,
    pub change: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnlinkBy {
    ArtifactOwner,
    ChatOwner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Linked {
    pub changed: Changed,
    pub applied: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedArtifact {
    pub id: ArtifactId,
    pub change: u64,
    pub chats: Vec<ConversationId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatArtifacts {
    Keep,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FencedChat {
    pub conversation: ConversationId,
    pub artifacts: ChatArtifacts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Released {
    pub unlinked: Vec<Changed>,
    pub removed: Vec<RemovedArtifact>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditAction {
    Created,
    Versioned,
    Linked,
    Unlinked,
    NameTaken,
    Deleted,
    OwnerMoved,
    Renamed,
    Moved,
    ThreadResolved,
    ThreadReopened,
}

impl AuditAction {
    pub(crate) const ALL: [Self; 11] = [
        Self::Created,
        Self::Versioned,
        Self::Linked,
        Self::Unlinked,
        Self::NameTaken,
        Self::Deleted,
        Self::OwnerMoved,
        Self::Renamed,
        Self::Moved,
        Self::ThreadResolved,
        Self::ThreadReopened,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Versioned => "versioned",
            Self::Linked => "linked",
            Self::Unlinked => "unlinked",
            Self::NameTaken => "name_taken",
            Self::Deleted => "deleted",
            Self::OwnerMoved => "owner_moved",
            Self::Renamed => "renamed",
            Self::Moved => "moved",
            Self::ThreadResolved => "thread_resolved",
            Self::ThreadReopened => "thread_reopened",
        }
    }
}

pub(crate) fn thread_turned(
    thread: &CommentId,
    was: bool,
    resolved: bool,
) -> (AuditAction, String, String) {
    let state = |resolved| if resolved { "resolved" } else { "open" };
    (
        if resolved {
            AuditAction::ThreadResolved
        } else {
            AuditAction::ThreadReopened
        },
        format!("{thread} {}", state(was)),
        format!("{thread} {}", state(resolved)),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEntry {
    pub action: AuditAction,
    pub artifact: ArtifactId,
    pub change: u64,
    pub conversation: Option<ConversationId>,
    pub chat_deleted: bool,
    pub by: ActionContext,
    pub at_ms: u64,
    pub before: Option<String>,
    pub after: Option<String>,
}
