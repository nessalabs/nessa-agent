/// The most bytes of a file the listing reads and hashes; a bigger file is
/// listed by its size and modification time instead.
pub const MAX_HASHED_BYTES: u64 = 1024 * 1024;
/// The most bytes of one side `changes.file` answers with as text.
pub const MAX_TEXT_BYTES: u64 = 524_288;

/// Whether `bytes` are binary as git decides it: a NUL in the first 8,000.
pub fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8000).any(|byte| *byte == 0)
}

/// How many lines `bytes` hold: a last line without a newline counts.
pub fn line_count(bytes: &[u8]) -> u64 {
    let newlines = bytes.iter().filter(|byte| **byte == b'\n').count() as u64;
    match bytes.last() {
        None | Some(b'\n') => newlines,
        Some(_) => newlines + 1,
    }
}
