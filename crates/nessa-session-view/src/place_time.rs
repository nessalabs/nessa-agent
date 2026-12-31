use chrono::{DateTime, FixedOffset};

pub const PLACE_TIME_PATTERN: &str =
    "^20[0-9]{2}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}[+-][0-9]{2}:[0-9]{2}$";
const PLACE_TIME_CHARS: usize = 25;

pub(crate) type PlaceTime = DateTime<FixedOffset>;

pub(crate) fn place_time(text: &str) -> Option<PlaceTime> {
    (text.len() == PLACE_TIME_CHARS && text.starts_with("20") && text.as_bytes()[10] == b'T')
        .then(|| DateTime::parse_from_rfc3339(text).ok())
        .flatten()
}
