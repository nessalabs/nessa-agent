mod blob_name;

pub use blob_name::BlobName;
pub(crate) use nessa_artifacts_core::WriteAsk;
pub use nessa_artifacts_core::{
    Refusal, WholeWriter, MAX_ARTIFACT_BYTES, MAX_CHAT_BYTES, MAX_CHAT_LINKS, MAX_OWNER_BYTES,
    MAX_VERSIONS,
};

pub const MAX_RECEIPTS: u64 = 4096;

const _: () =
    assert!(MAX_VERSIONS == nessa_sdk::domain::agent_execution::prompts::ArtifactId::MAX_VERSIONS);
