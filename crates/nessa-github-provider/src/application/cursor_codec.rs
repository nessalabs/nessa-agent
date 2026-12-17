//! The opaque cursor the gateway saves for a scope: a bookmark as URL-safe
//! base64 of JSON. Anything that does not decode is an expired cursor.
use crate::domain::sync::cursor::Bookmark;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    repository: u64,
    name: String,
    since: Option<i64>,
    began: Option<i64>,
    after: Option<String>,
    rounds: u32,
}

pub fn encode(bookmark: &Bookmark) -> Option<String> {
    let saved = Saved {
        repository: bookmark.repository(),
        name: bookmark.name().to_owned(),
        since: bookmark.since(),
        began: bookmark.began(),
        after: bookmark.after().map(str::to_owned),
        rounds: bookmark.rounds(),
    };
    serde_json::to_vec(&saved)
        .ok()
        .map(|bytes| URL_SAFE_NO_PAD.encode(bytes))
}

pub fn decode(cursor: &str) -> Option<Bookmark> {
    let bytes = URL_SAFE_NO_PAD.decode(cursor).ok()?;
    let saved: Saved = serde_json::from_slice(&bytes).ok()?;
    Bookmark::restore(
        saved.repository,
        saved.name,
        saved.since,
        saved.began,
        saved.after,
        saved.rounds,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bookmark_survives_its_cursor_and_garbage_does_not_decode() {
        let bookmark = Bookmark::restore(
            7,
            "acme/api".into(),
            Some(10),
            Some(20),
            Some("p2".into()),
            3,
        )
        .unwrap();
        let cursor = encode(&bookmark).unwrap();
        assert!(cursor
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        assert_eq!(decode(&cursor), Some(bookmark));
        for garbage in ["", "!!", "e30", &URL_SAFE_NO_PAD.encode(br#"{"repository":0,"name":"a/b","since":null,"began":null,"after":null,"rounds":0}"#)] {
            assert_eq!(decode(garbage), None, "{garbage}");
        }
    }
}
