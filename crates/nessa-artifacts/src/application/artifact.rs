use crate::domain::{shown_title, Heading, Place};
use nessa_auth::domain::{AppNamespace, Owner};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource, PublishedFile},
};
use nessa_sdk::domain::common::value_objects::MediaType;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArtifactOwner {
    pub owner: Owner,
    pub app: AppNamespace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionDraft {
    pub media_type: MediaType,
    pub source: ArtifactSource,
    pub author: ActionContext,
    pub contributors: Vec<ActionContext>,
    pub recorded_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactVersion {
    pub number: u32,
    pub file: PublishedFile,
    pub source: ArtifactSource,
    pub author: ActionContext,
    pub contributors: Vec<ActionContext>,
    pub recorded_at_ms: u64,
    pub replaced: Option<ArtifactReplacement>,
    pub comment: Option<ArtifactId>,
    pub heading: Option<Heading>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub id: ArtifactId,
    pub owner: ArtifactOwner,
    pub name: ArtifactName,
    pub renamed: bool,
    pub place: Place,
    pub made_in: Option<ConversationId>,
    pub created_at_ms: u64,
    pub change: u64,
    pub held: u64,
    pub newest: ArtifactVersion,
}

impl Artifact {
    pub fn title(&self) -> Option<&Heading> {
        shown_title(self.renamed, self.newest.heading.as_ref())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLink {
    pub conversation: ConversationId,
    pub name: Option<ArtifactName>,
    pub linked_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedArtifact {
    pub link: ChatLink,
    pub artifact: Artifact,
}
