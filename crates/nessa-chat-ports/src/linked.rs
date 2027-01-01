use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedChatArtifact {
    pub id: ArtifactId,
    pub name: String,
    pub media_type: String,
    pub version: u32,
    pub size: u64,
    pub digest: Sha256Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadLinkedArtifact {
    pub name: String,
    pub version: u32,
    pub bytes: Vec<u8>,
}
