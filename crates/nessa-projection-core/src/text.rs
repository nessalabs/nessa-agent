//! Pure text classification and line-counting invariants for change inspection.

/// The most bytes of a file the listing reads and hashes; a bigger file is
/// listed by its size and modification time instead.
pub const MAX_HASHED_BYTES: u64 = 1024 * 1024;
/// The most bytes of one side `changes.readFile` answers with as text.
pub const MAX_TEXT_BYTES: u64 = 524_288;
/// Prefix length scanned for NUL bytes when classifying binary content (git rule).
pub const BINARY_SNIFF_BYTES: usize = 8000;

/// Whether `bytes` are binary as git decides it: a NUL in the first 8,000 bytes.
pub fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_SNIFF_BYTES).any(|byte| *byte == 0)
}

/// How many lines `bytes` hold: a last line without a newline counts.
pub fn line_count(bytes: &[u8]) -> u64 {
    let newlines = bytes.iter().filter(|byte| **byte == b'\n').count() as u64;
    match bytes.last() {
        None | Some(b'\n') => newlines,
        Some(_) => newlines.saturating_add(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_count_basics() {
        assert_eq!(line_count(b""), 0);
        assert_eq!(line_count(b"\n"), 1);
        assert_eq!(line_count(b"a"), 1);
        assert_eq!(line_count(b"a\n"), 1);
        assert_eq!(line_count(b"a\nb"), 2);
        assert_eq!(line_count(b"a\nb\n"), 2);
    }

    #[test]
    fn binary_detection_only_checks_first_8000_bytes() {
        assert!(!is_binary(b"hello world"));
        assert!(is_binary(b"hel\0lo"));
        let mut buf = vec![b'a'; 8001];
        buf[8000] = 0;
        assert!(!is_binary(&buf));
        buf[7999] = 0;
        assert!(is_binary(&buf));
    }
}
