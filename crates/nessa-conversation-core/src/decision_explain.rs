//! Pure decision-explanation constants, UTF-8 boundary truncation, and UTC day bucketing.

/// Milliseconds in one UTC day.
pub const DAY_MS: u64 = 86_400_000;

/// Window after settlement during which the settler may record or replace a reason (10 minutes).
pub const EXPLAIN_WINDOW_MS: u64 = 10 * 60 * 1_000;

/// Find the largest UTF-8 character boundary in `bytes` at or below `max_bytes` (`O(1)` time/space).
#[must_use]
pub fn utf8_floor_boundary(bytes: &[u8], max_bytes: usize) -> usize {
    if bytes.len() <= max_bytes {
        return bytes.len();
    }
    let mut end = max_bytes;
    while end > 0 && (bytes[end] & 0xc0) == 0x80 {
        end -= 1;
    }
    end
}

/// Trim `raw` and keep the longest valid UTF-8 prefix fitting `max_bytes` (`O(n)` trim, `O(1)` boundary/space).
#[must_use]
pub fn cut_utf8_prefix(raw: &str, max_bytes: usize) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let end = utf8_floor_boundary(trimmed.as_bytes(), max_bytes);
    let kept = trimmed[..end].trim_end();
    (!kept.is_empty()).then_some(kept)
}

/// UTC day start containing `at_ms` (`O(1)` time/space).
#[must_use]
pub const fn day_bucket_start(at_ms: u64, day_ms: u64) -> u64 {
    if day_ms == 0 {
        return at_ms;
    }
    (at_ms / day_ms) * day_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_utf8_prefix_keeps_char_boundaries_and_trims() {
        assert_eq!(cut_utf8_prefix("   ", 10), None);
        assert_eq!(cut_utf8_prefix("  hello  ", 10), Some("hello"));
        assert_eq!(cut_utf8_prefix("a\u{201C}b", 3), Some("a"));
        assert_eq!(cut_utf8_prefix("a\u{201C}b", 4), Some("a\u{201C}"));
    }

    #[test]
    fn day_bucket_start_aligns_to_day_ms() {
        assert_eq!(day_bucket_start(DAY_MS * 3 + 42_000, DAY_MS), DAY_MS * 3);
        assert_eq!(day_bucket_start(0, DAY_MS), 0);
    }
}
