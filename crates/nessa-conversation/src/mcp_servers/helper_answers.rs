use nessa_projection::transcript::fit_within;
use nessa_protocol::product::generated::TranscriptTurn;
use serde_json::{json, Value};

use super::conversation_tools::{fits, most_that_fits};

#[derive(Clone, Copy)]
enum Shorten {
    Text,
    Files,
    NewestTurns,
    WholeItems,
}

const CONTEXT: [(&str, Shorten); 8] = [
    ("instructions", Shorten::Text),
    ("resources", Shorten::WholeItems),
    ("memoryFiles", Shorten::Files),
    ("rules", Shorten::WholeItems),
    ("projectChat", Shorten::NewestTurns),
    ("askingChat", Shorten::NewestTurns),
    ("threads", Shorten::WholeItems),
    ("notes", Shorten::WholeItems),
];

pub(super) fn fitted_context(context: Value) -> Value {
    fitted(context, &CONTEXT, |context, cut| {
        let mut named: Vec<Value> = context["truncated"].as_array().cloned().unwrap_or_default();
        for part in cut {
            if !named.iter().any(|name| name == part) {
                named.push(json!(part));
            }
        }
        context["truncated"] = json!(named);
    })
}

pub(super) fn fitted_chat(chat: Value) -> Value {
    fitted(chat, &[("turns", Shorten::NewestTurns)], say_truncated)
}

pub(super) fn fitted_artifact(artifact: Value) -> Value {
    fitted(artifact, &[("content", Shorten::Text)], say_truncated)
}

fn say_truncated(answer: &mut Value, _cut: &[&str]) {
    answer["truncated"] = json!(true);
}

fn fitted(
    whole: Value,
    parts: &[(&'static str, Shorten)],
    say: impl Fn(&mut Value, &[&str]),
) -> Value {
    if fits(&whole) {
        return whole;
    }
    let most = parts
        .iter()
        .map(|(name, _)| encoded(&whole[*name]))
        .max()
        .unwrap_or_default();
    let shortened = |most: usize| {
        let mut answer = whole.clone();
        let mut cut = Vec::new();
        for (name, how) in parts {
            if encoded(&whole[*name]) > most {
                answer[*name] = within(&whole[*name], *how, most);
                cut.push(*name);
            }
        }
        say(&mut answer, &cut);
        answer
    };
    shortened(most_that_fits(0, most, |most| fits(&shortened(most))))
}

fn encoded(value: &Value) -> usize {
    serde_json::to_string(value).map_or(usize::MAX, |text| text.len())
}

fn within(value: &Value, how: Shorten, most: usize) -> Value {
    match value {
        Value::String(text) => json!(text_within(text, most)),
        Value::Array(items) => {
            let mut kept: Vec<Value> = Vec::new();
            let mut left = most.saturating_sub("[]".len());
            for item in items {
                let size = encoded(item) + ",".len();
                if size <= left {
                    left -= size;
                    kept.push(item.clone());
                    continue;
                }
                if let Some(part) = part_of(item, how, left) {
                    left = left.saturating_sub(encoded(&part) + ",".len());
                    kept.push(part);
                }
                if matches!(how, Shorten::NewestTurns) {
                    break;
                }
            }
            json!(kept)
        }
        _ => value.clone(),
    }
}

fn part_of(item: &Value, how: Shorten, most: usize) -> Option<Value> {
    match how {
        Shorten::NewestTurns => {
            let mut turn: TranscriptTurn = serde_json::from_value(item.clone()).ok()?;
            fit_within(&mut turn, most).ok()?;
            serde_json::to_value(turn).ok()
        }
        Shorten::Files => {
            let mut file = item.clone();
            let around = encoded(&json!({ "path": item["path"], "content": "" }));
            let content = text_within(item["content"].as_str()?, most.checked_sub(around)?);
            (!content.is_empty()).then(|| {
                file["content"] = json!(content);
                file
            })
        }
        Shorten::Text | Shorten::WholeItems => None,
    }
}

fn text_within(text: &str, most: usize) -> &str {
    let until = |end: usize| {
        let mut end = end;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        &text[..end]
    };
    until(most_that_fits(0, text.len(), |end| {
        encoded(&json!(until(end))) <= most
    }))
}

#[cfg(test)]
mod tests {
    use super::super::conversation_tools::answer;
    use super::*;

    fn turn(number: u64, said: &str) -> Value {
        json!({ "turn": number, "said": said, "reply": "Done.", "clipped": false })
    }

    fn context() -> Value {
        json!({
            "projectId": "payments",
            "instructions": "Freeze deploys on Fridays.",
            "resources": [],
            "memoryFiles": [],
            "rules": [{ "id": "r1", "rev": 1, "text": "Ask before a schema change." }],
            "coordinatorConversationId": "chat",
            "openAskId": "ask",
            "projectChat": [turn(3, "newest"), turn(2, "older"), turn(1, "oldest")],
            "askingChat": [turn(2, "asked last"), turn(1, "asked first")],
            "threads": [],
            "notes": [],
            "truncated": [],
            "unavailable": [],
        })
    }

    fn is_answered(value: &Value) -> bool {
        answer(value.clone())["isError"] == false
    }

    #[test]
    fn spec_dhlp_010_two_long_chats_are_shortened_to_their_newest_turns_and_named() {
        let mut whole = context();
        let long = "x".repeat(24 * 1024);
        whole["projectChat"] = json!([turn(9, &long), turn(8, "older")]);
        whole["askingChat"] = json!([turn(5, "why now"), turn(4, &long), turn(3, "older")]);
        assert!(!is_answered(&whole), "together they are over the limit");

        let read = fitted_context(whole.clone());
        assert!(is_answered(&read));
        assert_eq!(read["projectChat"][0]["turn"], 9);
        assert!(read["projectChat"][0]["said"]
            .as_str()
            .unwrap()
            .starts_with('x'));
        assert_eq!(read["askingChat"][0], whole["askingChat"][0]);
        assert_eq!(read["truncated"], json!(["projectChat", "askingChat"]));
        for whole_part in ["instructions", "rules", "openAskId", "unavailable"] {
            assert_eq!(read[whole_part], whole[whole_part], "{whole_part}");
        }
    }

    #[test]
    fn a_context_that_fits_is_answered_as_it_is() {
        assert_eq!(fitted_context(context()), context());
    }

    #[test]
    fn spec_dhlp_010_any_part_long_the_answer_fits_and_names_exactly_what_was_cut() {
        for text in ["x", "\"", "é", "\u{1}"] {
            let long = text.repeat(20 * 1024 / text.len());
            let parts = [
                ("instructions", json!(long)),
                (
                    "memoryFiles",
                    json!([{ "path": "MEMORY.md", "content": long }]),
                ),
                (
                    "rules",
                    json!([{ "id": "a", "text": "short" }, { "id": "b", "text": long }]),
                ),
                ("projectChat", json!([turn(2, &long), turn(1, &long)])),
                ("askingChat", json!([turn(2, &long)])),
                ("notes", json!([{ "id": "a", "text": long }])),
            ];
            let every = (1_usize << parts.len()) - 1;
            let chosen: Vec<usize> = match text {
                "x" => (0..=every).collect(),
                _ => (0..parts.len()).map(|at| 1 << at).chain([every]).collect(),
            };
            for chosen in chosen {
                let mut whole = context();
                for (at, (name, value)) in parts.iter().enumerate() {
                    if chosen & (1 << at) != 0 {
                        whole[*name] = value.clone();
                    }
                }
                let read = fitted_context(whole.clone());
                assert!(is_answered(&read), "{text:?} {chosen:b}");
                let changed: Vec<&str> = CONTEXT
                    .iter()
                    .map(|(name, _)| *name)
                    .filter(|name| read[*name] != whole[*name])
                    .collect();
                assert_eq!(read["truncated"], json!(changed), "{text:?} {chosen:b}");
                for chat in ["projectChat", "askingChat"] {
                    assert_eq!(read[chat][0]["turn"], whole[chat][0]["turn"]);
                }
                for rule in read["rules"].as_array().unwrap() {
                    assert!(whole["rules"].as_array().unwrap().contains(rule));
                }
            }
        }
    }

    #[test]
    fn a_part_the_gateway_already_cut_is_named_once() {
        let mut whole = context();
        whole["projectChat"] = json!([turn(1, &"x".repeat(40 * 1024))]);
        whole["truncated"] = json!(["threads", "projectChat"]);
        assert_eq!(
            fitted_context(whole)["truncated"],
            json!(["threads", "projectChat"])
        );
    }

    #[test]
    fn one_chat_and_one_artifact_fit_whatever_their_text_needs_once_encoded() {
        let quotes = "\"".repeat(16 * 1024);
        let artifact = json!({ "name": "a.json", "content": quotes, "truncated": false });
        assert!(!is_answered(&artifact));
        let read = fitted_artifact(artifact);
        assert!(is_answered(&read));
        assert_eq!(read["truncated"], true);
        assert!(read["content"].as_str().unwrap().len() > 15 * 1024);

        let chat = json!({ "turns": [turn(2, "newest"), turn(1, &quotes)], "truncated": false });
        assert!(!is_answered(&chat));
        let read = fitted_chat(chat);
        assert!(is_answered(&read));
        assert_eq!(read["truncated"], true);
        assert_eq!(read["turns"][0]["said"], "newest");
        assert_eq!(read["turns"][1]["clipped"], true);
    }
}
