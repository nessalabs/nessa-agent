use nessa_cloud_sealing::{bound, Field};
use ring::digest::{digest, SHA256};

const PURPOSE: &str = "nessa page key";

#[must_use]
pub fn key_for_room(room: &str) -> String {
    let named = digest(&SHA256, &bound(&[Field::Text(PURPOSE), Field::Text(room)]));
    named.as_ref()[..16]
        .iter()
        .fold(String::from("key_"), |text, byte| {
            format!("{text}{byte:02x}")
        })
}
