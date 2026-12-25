use nessa_protocol::nessa_cloud::device_name::{validate_name, MAX_NAME_BYTES};
use regex::Regex;

const DEFAULT_PHONE_NAME: &str = "iPhone";

const SHOWS_SOMETHING: &str = r"[^\p{C}\p{Z}\p{Default_Ignorable_Code_Point}\x{2800}]";

pub(crate) fn phone_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut end = trimmed.len().min(MAX_NAME_BYTES);
    while !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    let cut = trimmed[..end].trim_end();
    if validate_name(cut).is_ok() && shows_something(cut) {
        cut.to_owned()
    } else {
        DEFAULT_PHONE_NAME.to_owned()
    }
}

fn shows_something(name: &str) -> bool {
    Regex::new(SHOWS_SOMETHING).is_ok_and(|pattern| pattern.is_match(name))
}
