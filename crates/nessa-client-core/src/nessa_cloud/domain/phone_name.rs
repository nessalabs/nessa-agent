use nessa_protocol::nessa_cloud::devices::{validate_name, MAX_NAME_BYTES};
use regex::Regex;
use std::sync::LazyLock;

/// The name a phone uses when it has none of its own, or one nobody could
/// read in a list.
pub const DEFAULT_PHONE_NAME: &str = "iPhone";

static SEEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[^\p{C}\p{Z}\p{Default_Ignorable_Code_Point}\x{2800}]")
        .expect("the pattern is written here")
});

/// The name this phone signs in and introduces itself with: `raw` trimmed
/// and cut on a character boundary, or [`DEFAULT_PHONE_NAME`] when what is
/// left is refused by [`validate_name`] or shows nothing.
pub fn phone_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut end = trimmed.len().min(MAX_NAME_BYTES);
    while !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    let cut = trimmed[..end].trim_end();
    if validate_name(cut).is_ok() && SEEN.is_match(cut) {
        cut.to_owned()
    } else {
        DEFAULT_PHONE_NAME.to_owned()
    }
}
