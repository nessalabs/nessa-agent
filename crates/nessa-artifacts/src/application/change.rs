use super::VersionDraft;
use crate::domain::WriteAsk;
use nessa_auth::domain::Owner;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName},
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
}

impl AuditAction {
    pub(crate) const ALL: [Self; 7] = [
        Self::Created,
        Self::Versioned,
        Self::Linked,
        Self::Unlinked,
        Self::NameTaken,
        Self::Deleted,
        Self::OwnerMoved,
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
        }
    }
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
