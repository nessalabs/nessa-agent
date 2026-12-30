/// The highest whole number that every client reads exactly.
pub const MAX_WIRE_INTEGER: u64 = 9_007_199_254_740_991;
/// The most bytes in the cursor of a list.
pub const MAX_CURSOR_BYTES: usize = 512;
/// The most bytes in the id of a change that may be sent twice.
pub const MAX_REQUEST_ID_BYTES: usize = 256;

/// How many bytes `text` takes once written as a JSON string, its quotes
/// included: what [`MAX_MESSAGE_JSON_BYTES`](crate::limits::MAX_MESSAGE_JSON_BYTES)
/// bounds.
pub fn json_bytes(text: &str) -> usize {
    serde_json::to_string(text).map_or(usize::MAX, |json| json.len())
}
