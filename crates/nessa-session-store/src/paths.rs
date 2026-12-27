//! Exact legacy JSONL name calculation for refusal before record-stream creation.
use data_encoding::BASE32HEX_NOPAD;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use std::path::{Path, PathBuf};

pub(super) struct SessionPaths {
    pub(super) journal: PathBuf,
}
impl SessionPaths {
    pub(super) fn new(root: &Path, id: &SessionId) -> Self {
        let stem = format!(
            "s-{}",
            BASE32HEX_NOPAD
                .encode(id.as_str().as_bytes())
                .to_ascii_lowercase()
        );
        Self {
            journal: root.join(format!("{stem}.jsonl")),
        }
    }
}
