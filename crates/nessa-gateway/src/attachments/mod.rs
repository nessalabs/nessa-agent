pub use nessa_conversation::attachments as conversation;
pub mod http;

pub use conversation::{ConversationHolds, RepositoryOwnership};

#[cfg(test)]
#[path = "../../tests/attachments/adapters.rs"]
mod adapter_tests;
