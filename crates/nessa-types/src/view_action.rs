/// Most bytes in a button's id.
pub const MAX_VIEW_ACTION_ID_BYTES: usize = 32;

/// The ids [`is_view_action_id`] takes, as a JSON Schema pattern.
pub const VIEW_ACTION_ID_PATTERN: &str = "^[a-z0-9_-]{1,32}$";

/// Whether `id` can name a button: 1 to [`MAX_VIEW_ACTION_ID_BYTES`]
/// lowercase letters, digits, `_` or `-`. A view is shown and a press on it is
/// taken by this one rule.
///
/// # Examples
///
/// ```
/// use nessa_types::view_action::{is_view_action_id, MAX_VIEW_ACTION_ID_BYTES};
///
/// assert!(is_view_action_id("make-it_2"));
/// assert!(is_view_action_id(&"a".repeat(MAX_VIEW_ACTION_ID_BYTES)));
/// assert!(!is_view_action_id(&"a".repeat(MAX_VIEW_ACTION_ID_BYTES + 1)));
/// assert!(!is_view_action_id("Send it"));
/// assert!(!is_view_action_id(""));
/// ```
pub fn is_view_action_id(id: &str) -> bool {
    (1..=MAX_VIEW_ACTION_ID_BYTES).contains(&id.len())
        && id
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pattern_says_what_the_rule_says() {
        let named: String = (0..=127u8)
            .map(char::from)
            .filter(|character| is_view_action_id(&character.to_string()))
            .collect();
        assert_eq!(named, "-0123456789_abcdefghijklmnopqrstuvwxyz");
        assert_eq!(
            VIEW_ACTION_ID_PATTERN,
            format!("^[a-z0-9_-]{{1,{MAX_VIEW_ACTION_ID_BYTES}}}$")
        );
    }
}
