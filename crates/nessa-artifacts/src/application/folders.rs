use super::Changed;
use crate::domain::{FolderId, Place, ProjectId};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName},
};
use nessa_auth_ports::domain::{OrganizationId, Owner};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub id: FolderId,
    pub owner: Owner,
    pub name: ArtifactName,
    pub place: Place,
    pub project: Option<ProjectId>,
    pub change: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedFolder {
    pub seq: u64,
    pub folder: Folder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderWalk {
    pub organization: Option<OrganizationId>,
    pub project: Option<ProjectId>,
    pub after: u64,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arrange {
    NewFolder {
        owner: Owner,
        name: ArtifactName,
        place: Place,
        fresh: FolderId,
    },
    RenameFolder {
        id: FolderId,
        expected: ArtifactName,
        name: ArtifactName,
    },
    MoveFolder {
        id: FolderId,
        place: Place,
    },
    DeleteFolder {
        id: FolderId,
    },
    RenameArtifact {
        id: ArtifactId,
        expected: ArtifactName,
        name: ArtifactName,
        same_kind: bool,
    },
    MoveArtifact {
        id: ArtifactId,
        place: Place,
    },
}

impl Arrange {
    pub(crate) fn digest(&self) -> Sha256Digest {
        let ask = match self {
            Self::NewFolder { name, place, .. } => vec![
                "new_folder".into(),
                name.as_str().to_owned(),
                place.to_string(),
            ],
            Self::RenameFolder { id, expected, name } => vec![
                "rename_folder".into(),
                id.to_string(),
                expected.as_str().to_owned(),
                name.as_str().to_owned(),
            ],
            Self::MoveFolder { id, place } => {
                vec!["move_folder".into(), id.to_string(), place.to_string()]
            }
            Self::DeleteFolder { id } => vec!["delete_folder".into(), id.to_string()],
            Self::RenameArtifact {
                id, expected, name, ..
            } => vec![
                "rename_artifact".into(),
                id.to_string(),
                expected.as_str().to_owned(),
                name.as_str().to_owned(),
            ],
            Self::MoveArtifact { id, place } => {
                vec!["move_artifact".into(), id.to_string(), place.to_string()]
            }
        };
        Sha256Digest::from_bytes(Sha256::digest(ask.join("\n")).into())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangeAsk {
    pub arrange: Arrange,
    pub by: ActionContext,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arranged {
    pub item: String,
    pub name: ArtifactName,
    pub place: Place,
    pub change: u64,
    pub applied: bool,
    pub emptied: Vec<Changed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderAction {
    Made,
    Renamed,
    Moved,
    OwnerMoved,
    Deleted,
}

impl FolderAction {
    pub(crate) const ALL: [Self; 5] = [
        Self::Made,
        Self::Renamed,
        Self::Moved,
        Self::OwnerMoved,
        Self::Deleted,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Made => "made",
            Self::Renamed => "renamed",
            Self::Moved => "moved",
            Self::OwnerMoved => "owner_moved",
            Self::Deleted => "deleted",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderAuditEntry {
    pub action: FolderAction,
    pub folder: FolderId,
    pub change: u64,
    pub by: ActionContext,
    pub at_ms: u64,
    pub before: Option<String>,
    pub after: Option<String>,
}
