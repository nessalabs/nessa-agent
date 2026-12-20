//! Pure UTF-8 and JSON-encoded string slicing and byte-budget helpers.

/// Longest valid UTF-8 prefix of `value` whose byte length is at most `bytes`.
pub fn clipped(value: &str, bytes: usize) -> &str {
    let mut end = value.len().min(bytes);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

/// Byte length of `character` inside a JSON string literal (excluding outer quotes).
pub const fn json_char_encoded_len(character: char) -> usize {
    match character {
        '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
        character if (character as u32) < 0x20 => 6,
        character => character.len_utf8(),
    }
}

/// Shortest prefix of `text`, ending on a char boundary, whose JSON string
/// encoding (without quotes) is at least `bytes` long; `None` when that takes
/// all of `text`.
pub fn encoded_prefix(text: &str, bytes: usize) -> Option<usize> {
    let mut encoded: usize = 0;
    for (at, character) in text.char_indices() {
        if encoded >= bytes {
            return Some(at);
        }
        encoded = encoded.saturating_add(json_char_encoded_len(character));
    }
    None
}

/// Longest prefix of `text`, ending on a char boundary, whose JSON string
/// encoding (without outer quotes) is at most `max` bytes.
pub fn clipped_encoded(text: &str, max: usize) -> &str {
    let mut encoded: usize = 0;
    for (at, character) in text.char_indices() {
        let next = encoded.saturating_add(json_char_encoded_len(character));
        if next > max {
            return &text[..at];
        }
        encoded = next;
    }
    text
}

/// Running byte size after one entry changed from `before` bytes to `after`.
pub const fn resized(size: usize, before: usize, after: usize) -> usize {
    size.saturating_sub(before).saturating_add(after)
}

/// Running byte size after an entry of `entry_bytes` leaves a JSON list,
/// accounting for the separating comma.
pub const fn removed_size(size: usize, entry_bytes: usize) -> usize {
    size.saturating_sub(entry_bytes.saturating_add(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipped_respects_utf8_boundaries() {
        let s = "aé🚀z";
        assert_eq!(clipped(s, 0), "");
        assert_eq!(clipped(s, 1), "a");
        assert_eq!(clipped(s, 2), "a");
        assert_eq!(clipped(s, 3), "aé");
        assert_eq!(clipped(s, 6), "aé");
        assert_eq!(clipped(s, 7), "aé🚀");
        assert_eq!(clipped(s, 100), s);
    }

    #[test]
    fn clipped_encoded_counts_json_escapes() {
        assert_eq!(clipped_encoded("a\"b", 2), "a");
        assert_eq!(clipped_encoded("a\"b", 3), "a\"");
        assert_eq!(clipped_encoded("\u{0001}x", 5), "");
        assert_eq!(clipped_encoded("\u{0001}x", 6), "\u{0001}");
        assert_eq!(clipped_encoded("\u{0001}x", 7), "\u{0001}x");
    }

    #[test]
    fn encoded_prefix_handles_escapes_and_exhaustion() {
        assert_eq!(encoded_prefix("a\"bc", 1), Some(1));
        assert_eq!(encoded_prefix("a\"bc", 2), Some(2));
        assert_eq!(encoded_prefix("a\"bc", 3), Some(2));
        assert_eq!(encoded_prefix("a\"bc", 4), Some(3));
        assert_eq!(encoded_prefix("a\"bc", 5), None);
    }
}
