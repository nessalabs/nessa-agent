/// The highest whole number that every client reads exactly.
pub const MAX_WIRE_INTEGER: u64 = 9_007_199_254_740_991;
/// The most bytes in the cursor of a list.
pub const MAX_CURSOR_BYTES: usize = 512;
/// The most bytes in the id of a change that may be sent twice.
pub const MAX_REQUEST_ID_BYTES: usize = 256;
