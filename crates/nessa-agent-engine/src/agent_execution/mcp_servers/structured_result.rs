//! An MCP tool result's structured content as observed content, for every
//! adapter that reads one.
use crate::bounded_json::json_fits;
use nessa_agent_domain::agent_execution::{
    tools::{ToolContent, MAX_STRUCTURED_RESULT_BYTES},
    ExecutionError,
};
use serde_json::Value;

/// The text a structured result past the domain's bound
/// ([`MAX_STRUCTURED_RESULT_BYTES`]) is replaced by: said, not silently dropped.
pub const STRUCTURED_RESULT_OMITTED: &str = "[structured tool result omitted: too large]";

/// A tool result's `structuredContent`, as observed content: its JSON text,
/// or [`STRUCTURED_RESULT_OMITTED`] past [`MAX_STRUCTURED_RESULT_BYTES`] in
/// place of JSON cut short (at and past the bound:
/// `s2_a_structured_result_past_the_bound_is_kept_as_said_never_cut`).
/// Counted before it is written out, so a result of any size costs no more
/// than the bound.
///
/// # Errors
///
/// What [`ToolContent::structured`] refuses. The stand-in then keeps nothing;
/// Codex's adapter refuses the frame.
pub fn structured_result(structured: &Value) -> Result<ToolContent, ExecutionError> {
    if !json_fits(structured, MAX_STRUCTURED_RESULT_BYTES) {
        return Ok(ToolContent::text(STRUCTURED_RESULT_OMITTED));
    }
    ToolContent::structured(structured.to_string())
}
