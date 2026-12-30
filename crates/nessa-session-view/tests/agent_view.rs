use super::*;
use serde_json::json;

fn action(id: &str) -> Value {
    json!({"id": id, "label": "Send", "answer": "Send it."})
}

fn draft_with(actions: Value) -> Value {
    json!({
        "kind": "message",
        "message": {"to": " Mia ", "text": "Running late.\nStart without me."},
        "actions": actions,
        "fallback": "A message to Mia is ready to send.",
    })
}

#[test]
fn a_draft_is_trimmed_and_keeps_its_line_breaks() {
    let content = checked(draft_with(json!([action("send")]))).unwrap();
    let message = content.message.as_ref().unwrap();
    assert_eq!(message.to, "Mia");
    assert_eq!(message.text, "Running late.\nStart without me.");
    assert_eq!(content.action("send").unwrap().answer, "Send it.");
    assert!(content.action("other").is_none());
}

#[test]
fn a_checked_view_reads_back_as_itself() {
    let content = checked(draft_with(json!([action("send")]))).unwrap();
    let saved = serde_json::to_value(&content).unwrap();
    assert_eq!(checked(saved).unwrap(), content);
}

#[test]
fn each_refusal_names_what_is_wrong() {
    let refused = |change: fn(&mut Value)| {
        let mut content = draft_with(json!([action("send")]));
        change(&mut content);
        checked(content).unwrap_err()
    };
    assert_eq!(checked(json!([])).unwrap_err(), ViewRefusal::InvalidRequest);
    assert_eq!(refused(|it| it["kind"] = json!("steps")), ViewRefusal::Kind);
    assert_eq!(
        refused(|it| {
            it.as_object_mut().unwrap().remove("message");
        }),
        ViewRefusal::InvalidRequest
    );
    assert_eq!(
        refused(|it| it["message"]["to"] = json!("two\nlines")),
        ViewRefusal::Text
    );
    assert_eq!(
        refused(|it| it["message"]["text"] = json!("a".repeat(MAX_VIEW_TEXT_CHARS + 1))),
        ViewRefusal::Text
    );
    assert_eq!(
        refused(|it| it["fallback"] = json!(" ")),
        ViewRefusal::Fallback
    );
    assert_eq!(
        refused(|it| it["html"] = json!("<b>")),
        ViewRefusal::InvalidRequest
    );
}

#[test]
fn actions_are_few_and_told_apart() {
    for actions in [
        json!([action("send"), action("send")]),
        json!([action("Send it")]),
        json!([action("")]),
        json!([action("a"), action("b"), action("c"), action("d")]),
        json!([{"id": "a", "label": "x".repeat(MAX_VIEW_LABEL_CHARS + 1), "answer": "ok"}]),
        json!([{"id": "a", "label": "ok", "answer": ""}]),
    ] {
        assert_eq!(
            checked(draft_with(actions.clone())).unwrap_err(),
            ViewRefusal::Action,
            "{actions}"
        );
    }
    assert!(checked(draft_with(json!([]))).unwrap().actions.is_empty());
}
