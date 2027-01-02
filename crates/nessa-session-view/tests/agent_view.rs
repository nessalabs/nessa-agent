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

fn weather_with(hours: &[(&str, i64, &str)]) -> Value {
    let hours: Vec<_> = hours
        .iter()
        .map(|(at, temperature, sky)| json!({"at": at, "temperature": temperature, "sky": sky}))
        .collect();
    json!({
        "kind": "weather",
        "weather": {"place": " Vancouver ", "unit": "C", "hours": hours},
        "fallback": "Rain from 6 PM in Vancouver.",
    })
}

#[test]
fn spec_chatview_037_weather_is_two_to_eight_hours_in_order() {
    let five = ("2026-12-30T17:00:00-08:00", 8, "cloudy");
    let six = ("2026-12-30T18:00:00-08:00", -3, "heavy_rain");
    let read = checked(weather_with(&[five, six])).unwrap();
    assert_eq!(read.weather.as_ref().unwrap().place, "Vancouver");
    assert_eq!(checked(serde_json::to_value(&read).unwrap()).unwrap(), read);
    let same_moment = ("2026-12-31T01:00:00+00:00", 8, "rain");
    for hours in [
        vec![five],
        vec![five; 9],
        vec![six, five],
        vec![five, same_moment],
        vec![five, ("2026-12-30T18:00:00Z", 8, "rain")],
        vec![five, ("2026-12-31T04:00:00.0000Z", 8, "rain")],
        vec![five, ("2026-12-30T18:30:00-08:00", 8, "rain")],
        vec![five, ("2026-12-30T18:00:01-08:00", 8, "rain")],
        vec![five, ("2026-12-30T25:00:00-08:00", 8, "rain")],
        vec![five, ("2026-12-30T18:00:00-08:00", 151, "rain")],
    ] {
        assert_eq!(
            checked(weather_with(&hours)),
            Err(ViewRefusal::Text),
            "{hours:?}"
        );
    }
    assert_eq!(
        checked(weather_with(&[
            five,
            ("2026-12-30T18:00:00-08:00", 8, "fog")
        ])),
        Err(ViewRefusal::InvalidRequest)
    );
    let mut pressed = weather_with(&[five, six]);
    pressed["actions"] = json!([action("ok")]);
    assert_eq!(checked(pressed), Err(ViewRefusal::Action));
}

fn flight_with(changed: Value) -> Value {
    let mut flight = json!({
        "who": "Maya",
        "number": "AC 121",
        "from": {"code": "YVR", "city": "Vancouver"},
        "to": {"code": "YYZ", "city": "Toronto"},
        "departs": "2026-12-30T11:05:00-08:00",
        "lands": "2026-12-30T18:32:00-05:00",
        "gate": "B22",
        "status": "on_time",
    });
    for (name, value) in changed.as_object().unwrap() {
        flight[name] = value.clone();
    }
    json!({"kind": "flight", "flight": flight, "fallback": "Maya lands at 6:32 PM."})
}

#[test]
fn spec_chatview_037_a_flight_lands_after_it_leaves() {
    let read = checked(flight_with(json!({}))).unwrap();
    assert_eq!(checked(serde_json::to_value(&read).unwrap()).unwrap(), read);
    for changed in [
        json!({"lands": "2026-12-30T14:05:00-05:00"}),
        json!({"lands": "2026-12-31T14:06:00-05:00"}),
        json!({"departs": "11:05"}),
        json!({"departs": "2026-12-30T11:05:60-08:00"}),
        json!({"from": {"code": "yvr", "city": "Vancouver"}}),
        json!({"to": {"code": "YYZ", "city": " "}}),
        json!({"number": "a number too long"}),
        json!({"gate": ""}),
        json!({"who": "x".repeat(MAX_VIEW_PLACE_CHARS + 1)}),
    ] {
        assert_eq!(
            checked(flight_with(changed.clone())),
            Err(ViewRefusal::Text),
            "{changed}"
        );
    }
    assert_eq!(
        checked(flight_with(json!({"status": "lost"}))),
        Err(ViewRefusal::InvalidRequest)
    );
}

#[test]
fn spec_chatview_044_one_button_of_a_message_with_an_address_can_send_it() {
    let content = |message: Value, sends: [bool; 2]| {
        let button = |id: &str, sends| json!({"id": id, "label": id, "answer": id, "sends": sends});
        checked(json!({
            "kind": "message",
            "message": message,
            "actions": [button("send", sends[0]), button("shorter", sends[1])],
            "fallback": "A message is ready.",
        }))
    };
    let known = json!({"to": "Mia", "text": "Hi", "address": "+16045550142"});
    let shown = content(known.clone(), [true, false]).unwrap();
    let kept = serde_json::to_value(&shown.actions).unwrap();
    assert_eq!(kept[0]["sends"], true);
    assert_eq!(kept[1].get("sends"), None);
    assert!(content(known, [true, true]).is_err());
    assert!(content(json!({"to": "Mia", "text": "Hi"}), [true, false]).is_err());
    let to = |address: &str| {
        content(
            json!({"to": "Mia", "text": "Hi", "address": address}),
            [true, false],
        )
    };
    for whole in [
        "+1 (604) 555-0142",
        "+91 98200 55501",
        "mia.chen@example.com",
    ] {
        assert!(to(whole).is_ok(), "{whole}");
    }
    for odd in [
        "555-0142",
        "-e",
        "-e@example.com",
        "+16045550142 -e",
        "+1604",
        "Mia",
        "mia@home",
    ] {
        assert!(to(odd).is_err(), "{odd}");
    }
    let subject = json!({"to": "Mia", "text": "Hi", "subject": "Lunch", "address": "+16045550142"});
    assert!(content(subject, [true, false]).is_err());
}
