//! A post as stored: its turn, how many events the turn had, and its text,
//! read back through the same value rules that built it. One shape serves
//! the semantic stream and the checkpoint; a checkpoint of a conversation
//! that shows everything writes no `posts`.
//!
//! ```text
//! PostRecord ──encode──▶ WirePost ──decode──▶ PostRecord
//! ```
use super::tools::corrupt;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_ports::agent_execution::sessions::{PostRecord, PostText, StorageError};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WirePost {
    turn: String,
    after_events: usize,
    text: String,
}

impl From<&PostRecord> for WirePost {
    fn from(value: &PostRecord) -> Self {
        Self {
            turn: value.turn.as_str().to_owned(),
            after_events: value.after_events,
            text: value.text.as_str().to_owned(),
        }
    }
}

impl WirePost {
    pub(super) fn decode(self) -> Result<PostRecord, StorageError> {
        Ok(PostRecord {
            turn: ExecutionId::new(self.turn).map_err(|_| corrupt("post turn"))?,
            after_events: self.after_events,
            text: PostText::new(self.text).map_err(|_| corrupt("post text"))?,
        })
    }
}

#[cfg(test)]
#[path = "../../tests/session_records/posts.rs"]
mod tests;
