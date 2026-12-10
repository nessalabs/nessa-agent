use nessa_protocol::nessa_cloud::devices::{validate_name, MAX_NAME_BYTES};

/// The name a phone uses when it has none of its own, or one the record
/// rules refuse.
pub const DEFAULT_PHONE_NAME: &str = "iPhone";

/// The name this phone gives the directory and the gateways it introduces
/// itself to: `raw` trimmed, cut on a character boundary to the record's
/// byte limit, or [`DEFAULT_PHONE_NAME`] when what is left is empty or
/// refused by [`validate_name`].
pub fn phone_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut end = trimmed.len().min(MAX_NAME_BYTES);
    while !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    let cut = trimmed[..end].trim_end();
    if validate_name(cut).is_ok() {
        cut.to_owned()
    } else {
        DEFAULT_PHONE_NAME.to_owned()
    }
}
