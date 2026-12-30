use super::ArtifactOwner;
use crate::domain::{FirstLine, FoldedName, FolderId, Place, ProjectId};
use nessa_agent_ports::agent_execution::sessions::{
    ArtifactId, ArtifactName, ArtifactSource, PublishedFile,
};
use nessa_auth_ports::domain::OrganizationId;
use nessa_conversation_core::ConversationId;
use nessa_types::app_identity::ExtensionAppId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LibraryPlace {
    pub at: u64,
    pub seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryOrder {
    Newest { below: Option<u64> },
    Recent { below: Option<LibraryPlace> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryWalk {
    pub organization: Option<OrganizationId>,
    pub person: String,
    pub order: LibraryOrder,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedArtifact {
    pub id: ArtifactId,
    pub owner: ArtifactOwner,
    pub name: ArtifactName,
    pub title: Option<FirstLine>,
    pub made_in: Option<ConversationId>,
    pub chats: Vec<ConversationId>,
    pub change: u64,
    pub version: u32,
    pub file: PublishedFile,
    pub source: ArtifactSource,
    pub recorded_at_ms: u64,
    pub opened_at_ms: Option<u64>,
    pub at: LibraryPlace,
    pub place: Place,
    pub project: Option<ProjectId>,
}

impl ListedArtifact {
    pub fn named_with(&self, part: &FoldedName) -> bool {
        named_with(&self.name, self.title.as_ref(), part)
    }
}

pub(crate) fn named_with(
    name: &ArtifactName,
    title: Option<&FirstLine>,
    part: &FoldedName,
) -> bool {
    FoldedName::of(name.as_str()).holds(part)
        || title.is_some_and(|title| title.folded().holds(part))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryPage {
    pub rows: Vec<ListedArtifact>,
    pub more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FacetsBound {
    pub artifacts: usize,
    pub facets: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LibraryFacet {
    pub owner: ArtifactOwner,
    pub conversation: Option<ConversationId>,
    pub media_type: String,
    pub app: Option<ExtensionAppId>,
    pub folder: Option<FolderId>,
    pub project: Option<ProjectId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedMark {
    pub person: String,
    pub artifact: ArtifactId,
    pub at_ms: u64,
    pub forward_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marked {
    Written,
    Kept,
}
