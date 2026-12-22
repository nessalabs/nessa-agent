use super::VersionDraft;
use crate::domain::{BlobName, WriteAsk};
use nessa_auth::domain::Owner;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteTarget {
    Named {
        conversation: ConversationId,
        owner: Owner,
        name: ArtifactName,
        fresh: ArtifactId,
    },
    Unlinked {
        owner: Owner,
        name: ArtifactName,
        fresh: ArtifactId,
    },
    Artifact {
        id: ArtifactId,
        conversation: Option<ConversationId>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactWrite {
    pub target: WriteTarget,
    pub ask: WriteAsk,
    pub request: Option<String>,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedArtifact {
    pub id: ArtifactId,
    pub change: u64,
    pub blobs: Vec<BlobName>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatArtifacts {
    Keep,
    Delete,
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
    Deleted,
    OwnerMoved,
}

impl AuditAction {
    pub(crate) const ALL: [Self; 6] = [
        Self::Created,
        Self::Versioned,
        Self::Linked,
        Self::Unlinked,
        Self::Deleted,
        Self::OwnerMoved,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Versioned => "versioned",
            Self::Linked => "linked",
            Self::Unlinked => "unlinked",
            Self::Deleted => "deleted",
            Self::OwnerMoved => "owner_moved",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEntry {
    pub action: AuditAction,
    pub artifact: ArtifactId,
    pub conversation: Option<ConversationId>,
    pub chat_deleted: bool,
    pub by: ActionContext,
    pub at_ms: u64,
    pub before: Option<String>,
    pub after: Option<String>,
}
