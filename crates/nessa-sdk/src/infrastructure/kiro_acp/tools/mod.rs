//! Translates Kiro's tool frames into the shared execution vocabulary.
//!
//! ```text
//! ACP session/update -> wire -> ToolCallUpdate
//!                        |
//!                 retained tool names -> ToolReviewInput
//! ```
//! Arrows show translation. Kiro reports tool calls in the protocol's own
//! shape and names each tool in `_meta.kiro.toolName` on the announcement. Its
//! permission requests carry the arguments but no kind and no tool name, so
//! the name the announcement gave is kept and a later request is reviewed
//! under it.
pub(super) mod wire;
