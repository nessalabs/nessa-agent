use super::*;
use serde_json::{json, Value};

fn message(parts: Value, starts_at: Value) -> Message {
    serde_json::from_value(json!({
        "executionId": "turn",
        "status": "running",
        "startsAt": starts_at,
        "parts": parts,
    }))
    .unwrap()
}

fn text(updates: &[ExecutionUpdate]) -> String {
    updates
        .iter()
        .filter_map(|update| match update {
            ExecutionUpdate::Message(chunk) => Some(chunk.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn spec_away_008_each_word_is_heard_once_however_often_the_far_session_is_read() {
    let whole = "Grüße, one two three four five";
    let mut heard = Heard::default();
    let mut said = String::new();
    for end in (0..=whole.len()).filter(|end| whole.is_char_boundary(*end)) {
        let now = message(
            json!([{"kind": "text", "text": &whole[..end]}]),
            Value::Null,
        );
        said.push_str(&text(&heard.fresh(Vec::new(), &now, &[])));
        assert!(heard.fresh(Vec::new(), &now, &[]).is_empty());
    }
    assert_eq!(said, whole);
}

#[test]
fn spec_away_008_what_a_cut_view_leaves_out_is_read_from_the_earlier_pages() {
    let mut heard = Heard::default();
    let first = message(json!([{"kind": "text", "text": "abc"}]), Value::Null);
    assert_eq!(text(&heard.fresh(Vec::new(), &first, &[])), "abc");
    let cut = message(
        json!([{"kind": "text", "text": "ghi"}, {"kind": "text", "text": "jkl"}]),
        json!({"part": 0, "byte": 6}),
    );
    assert!(heard.missed(cut.start()));
    let earlier = message(
        json!([{"kind": "text", "text": "bcdef"}]),
        json!({"part": 0, "byte": 1}),
    );
    assert!(!heard.missed(earlier.start()));
    assert_eq!(text(&heard.fresh(vec![earlier], &cut, &[])), "defghijkl");
}

#[test]
fn spec_away_008_a_tool_is_told_again_only_when_it_changed() {
    let mut heard = Heard::default();
    let now = message(json!([{"kind": "tool", "toolId": "t"}]), Value::Null);
    let tool = |status: &str| -> Vec<Tool> {
        serde_json::from_value(json!([{
            "executionId": "turn", "toolId": "t", "title": "Run it",
            "kind": "execute", "status": status, "input": "ls", "details": "",
            "changes": [{"path": "/a", "after": "x"}],
        }]))
        .unwrap()
    };
    assert_eq!(heard.fresh(Vec::new(), &now, &tool("running")).len(), 1);
    assert_eq!(heard.fresh(Vec::new(), &now, &tool("running")).len(), 0);
    assert_eq!(heard.fresh(Vec::new(), &now, &tool("completed")).len(), 1);
}
