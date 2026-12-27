//! Canonical channel identifier format and validation rules.

/// The channel every conversation not made in another channel lives in.
pub const DEFAULT_CHANNEL_ID: &str = "default";

const CHANNEL_PREFIX: &str = "ch_";
const CHANNEL_RANDOM_CHARS: usize = 10;
const CHANNEL_ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Returns whether `value` is a valid non-default project channel identifier
/// (`ch_` followed by ten lowercase base32 characters).
pub fn is_valid_project_channel_id(value: &str) -> bool {
    let Some(rest) = value.strip_prefix(CHANNEL_PREFIX) else {
        return false;
    };
    rest.len() == CHANNEL_RANDOM_CHARS && rest.bytes().all(|b| CHANNEL_ALPHABET.contains(&b))
}

/// Returns whether `value` is a valid channel identifier (either
/// [`DEFAULT_CHANNEL_ID`] or a project channel identifier).
pub fn is_valid_channel_id(value: &str) -> bool {
    value == DEFAULT_CHANNEL_ID || is_valid_project_channel_id(value)
}

/// Formats a new project channel identifier from ten random bytes; only the
/// low five bits of each byte are used.
pub fn format_channel_id_from_random(bytes: [u8; 10]) -> String {
    let mut value = String::with_capacity(CHANNEL_PREFIX.len() + CHANNEL_RANDOM_CHARS);
    value.push_str(CHANNEL_PREFIX);
    for byte in bytes {
        value.push(CHANNEL_ALPHABET[usize::from(byte & 0x1f)] as char);
    }
    value
}

#[cfg(test)]
mod tests {
    use super::{
        format_channel_id_from_random, is_valid_channel_id, is_valid_project_channel_id,
        DEFAULT_CHANNEL_ID,
    };

    #[test]
    fn default_and_project_channel_ids_follow_canonical_format() {
        assert!(is_valid_channel_id(DEFAULT_CHANNEL_ID));
        assert!(!is_valid_project_channel_id(DEFAULT_CHANNEL_ID));

        let generated = format_channel_id_from_random([0, 1, 2, 3, 4, 25, 26, 27, 30, 31]);
        assert_eq!(generated, "ch_abcdez2367");
        assert!(is_valid_project_channel_id(&generated));
        assert!(is_valid_channel_id(&generated));

        for invalid in [
            "",
            "ch_",
            "ch_short",
            "ch_abcdefghijk",
            "ch_ABCDEFGH23",
            "ch_abcdefg018",
            "ch_abcdefg999",
            "other_abcdefgh23",
        ] {
            assert!(!is_valid_project_channel_id(invalid), "{invalid:?}");
            assert!(!is_valid_channel_id(invalid), "{invalid:?}");
        }
    }
}
