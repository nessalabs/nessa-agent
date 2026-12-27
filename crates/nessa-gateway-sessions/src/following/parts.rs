use nessa_contract_sessions::limits::MAX_LISTED_CONVERSATIONS;
use nessa_product_values::limits::MAX_PAYLOAD_BYTES;
use serde::Serialize;

const AROUND: usize = 4 * 1024;

pub(super) fn in_parts<T: Serialize>(items: Vec<T>) -> Vec<Vec<T>> {
    let room = (MAX_PAYLOAD_BYTES as usize).saturating_sub(AROUND);
    let mut parts = vec![Vec::new()];
    let mut used = 0;
    for item in items {
        let bytes = serde_json::to_string(&item).map_or(room, |json| json.len() + 1);
        let last = parts.last_mut().expect("there is a part");
        if last.is_empty() || (used + bytes <= room && last.len() < MAX_LISTED_CONVERSATIONS) {
            last.push(item);
            used += bytes;
        } else {
            parts.push(vec![item]);
            used = bytes;
        }
    }
    parts
}

pub(super) fn text_in_parts(text: &str) -> Vec<String> {
    let room = (MAX_PAYLOAD_BYTES as usize).saturating_sub(AROUND);
    let mut parts = vec![String::new()];
    let mut used = 0;
    for letter in text.chars() {
        let bytes = match letter {
            '"' | '\\' => 2,
            letter if letter.is_control() => 6,
            letter => letter.len_utf8(),
        };
        if used + bytes > room {
            parts.push(String::new());
            used = 0;
        }
        let last = parts.last_mut().expect("there is a part");
        last.push(letter);
        used += bytes;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_protocol::protocol::{EventFrame, OutgoingMessage};
    use serde_json::{json, Value};

    fn fits(payload: &Value) -> bool {
        let frame = EventFrame::push("follows.changed", payload, u64::MAX, u64::MAX)
            .expect("a JSON value serializes");
        OutgoingMessage::Event(frame)
            .to_wire_text()
            .is_ok_and(|text| text.len() <= MAX_PAYLOAD_BYTES as usize)
    }

    #[test]
    fn a_full_part_fits_a_frame_with_the_longest_names() {
        let room = MAX_PAYLOAD_BYTES as usize - AROUND;
        let chats = "x".repeat(room - 2);
        let frame = json!({
            "followId": "f".repeat(64),
            "place": "p".repeat(1024),
            "whole": true,
            "more": true,
            "change": {"shared": {"part": 4095, "of": 4096, "complete": false, "sessions": [chats]}},
        });
        assert!(fits(&frame));
    }

    #[test]
    fn spec_answer_003_every_part_of_a_text_fits_a_frame() {
        assert_eq!(text_in_parts(""), [""]);
        for letter in [
            "a", "é", "😀", "\"", "\\", "\n", "\u{1}", "\u{7f}", "\u{85}",
        ] {
            let text = letter.repeat(80_000);
            let parts = text_in_parts(&text);
            assert!(parts.len() > 1);
            assert_eq!(parts.concat(), text);
            for part in parts {
                let frame = json!({
                    "followId": "f".repeat(64),
                    "whole": true,
                    "more": true,
                    "change": {
                        "state": "ended",
                        "outcome": "request_limit",
                        "turnId": "\u{1}".repeat(256),
                        "text": part
                    },
                });
                assert!(fits(&frame));
            }
        }
    }

    #[test]
    fn every_part_fits_and_nothing_is_left_out() {
        assert_eq!(in_parts(Vec::<String>::new()), [Vec::<String>::new()]);
        let long: Vec<_> = (0..400).map(|n| format!("{n:0>600}")).collect();
        let parts = in_parts(long.clone());
        assert!(parts.len() > 1);
        for part in &parts {
            let bytes = serde_json::to_string(part).unwrap().len();
            assert!(!part.is_empty() && bytes + AROUND <= MAX_PAYLOAD_BYTES as usize + 2);
        }
        assert_eq!(parts.concat(), long);
        let short = in_parts(vec![1; MAX_LISTED_CONVERSATIONS + 1]);
        assert_eq!(
            short.iter().map(Vec::len).collect::<Vec<_>>(),
            [MAX_LISTED_CONVERSATIONS, 1]
        );
    }
}
