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
fn spec_chatsecret_001_an_ask_for_a_key_has_our_buttons_and_reads_back_as_itself() {
    let ask = KeyAsk {
        name: "STRIPE_KEY".into(),
        service: " Stripe ".into(),
        why: "to take test payments".into(),
    };
    let content = asking_for_key(ask.clone()).unwrap();
    let ids: Vec<_> = content.actions.iter().map(|it| it.id.as_str()).collect();
    assert_eq!(ids, [KEY_READY, KEY_NOT_NOW]);
    assert!(content
        .action(KEY_READY)
        .unwrap()
        .answer
        .contains("$STRIPE_KEY"));
    assert_eq!(
        content.fallback,
        "This chat needs STRIPE_KEY, a key from Stripe: to take test payments"
    );
    let saved = serde_json::to_value(&content).unwrap();
    assert_eq!(checked(saved.clone()).unwrap(), content);
    let mut mixed = saved;
    mixed["message"] = json!({"to": "Mia", "text": "Hi"});
    assert_eq!(checked(mixed), Err(ViewRefusal::InvalidRequest));
    let longest = "a".repeat(MAX_VIEW_LINE_CHARS);
    let wide = KeyAsk {
        name: "K".repeat(64),
        service: longest.clone(),
        why: longest.clone(),
    };
    let content = asking_for_key(wide).unwrap();
    assert_eq!(
        checked(serde_json::to_value(&content).unwrap()).unwrap(),
        content
    );
    let long = KeyAsk {
        why: longest + "a",
        ..ask
    };
    assert_eq!(asking_for_key(long), Err(ViewRefusal::Text));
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

#[test]
fn spec_chatsecret_001_the_ask_every_window_reads() {
    let ask = KeyAsk {
        name: "STRIPE_SECRET_KEY".into(),
        service: "Stripe".into(),
        why: "to take test payments".into(),
    };
    let view = ConversationAgentView {
        view_id: "0123456789abcdef0123456789abcdef".into(),
        version: "1.0".into(),
        state: ViewState::Open,
        pressed: None,
        words: None,
        clock: None,
        content: asking_for_key(ask).unwrap(),
    };
    let read: serde_json::Value = serde_json::from_str(include_str!("key-ask.json")).unwrap();
    assert_eq!(serde_json::to_value(view).unwrap(), read);
}

fn page_with(fields: Value) -> Value {
    let mut page = json!({"artifactId": "a1", "title": "Tempo tapper", "height": "short"});
    page.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    json!({"kind": "page", "page": page, "fallback": "A tempo tapper."})
}

#[test]
fn spec_chatview_020_a_page_is_named_and_reads_back_as_itself() {
    let file = json!({"file": {"name": "tap.html", "version": 2, "digest": "sha256:0", "size": 9}});
    for asked in [page_with(json!({})), page_with(file)] {
        let read = checked(asked).unwrap();
        let again = checked(serde_json::to_value(&read).unwrap()).unwrap();
        assert_eq!(read, again);
    }
    assert_eq!(
        checked(page_with(json!({"title": " "}))),
        Err(ViewRefusal::Text)
    );
    assert_eq!(
        checked(page_with(json!({"height": "huge"}))),
        Err(ViewRefusal::InvalidRequest)
    );
}

#[test]
fn spec_chatview_035_a_pull_request_is_a_repository_and_a_number() {
    let asked = |repository: &str, number: u64| {
        json!({
            "kind": "checks",
            "checks": {"repository": repository, "number": number},
            "fallback": "The checks of a pull request.",
        })
    };
    let read = checked(asked("nessalabs/nessa-agent", MAX_PULL_NUMBER)).unwrap();
    let again = checked(serde_json::to_value(&read).unwrap()).unwrap();
    assert_eq!(read, again);
    for (repository, number) in [
        (" ", 1),
        (&"a".repeat(MAX_REPOSITORY_CHARS + 1), 1),
        ("a/b", 0),
        ("a/b", MAX_PULL_NUMBER + 1),
    ] {
        assert_eq!(
            checked(asked(repository, number)),
            Err(ViewRefusal::Text),
            "{repository} #{number}"
        );
    }
}

#[test]
fn spec_chatview_031_a_number_reads_back_as_itself_and_takes_no_button() {
    let mut asked = json!({
        "kind": "figure",
        "figure": {"value": " 3.7% ", "label": "US annual inflation", "period": "November 2026"},
        "fallback": "US annual inflation: 3.7%",
    });
    let read = checked(asked.clone()).unwrap();
    assert_eq!(read.figure.as_ref().unwrap().value, "3.7%");
    assert_eq!(checked(serde_json::to_value(&read).unwrap()), Ok(read));
    asked["actions"] = json!([action("send")]);
    assert_eq!(checked(asked), Err(ViewRefusal::Action));
}
