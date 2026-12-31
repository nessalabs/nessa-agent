use nessa_agent_ports::agent_execution::sessions::{ArtifactId, PublishedFile};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageKeep {
    pub person: String,
    pub artifact: ArtifactId,
    pub version: u32,
    pub title: String,
    pub most: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeping {
    Kept,
    Full,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPage {
    pub artifact: ArtifactId,
    pub version: u32,
    pub title: String,
    pub file: PublishedFile,
}
