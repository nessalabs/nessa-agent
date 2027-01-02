use super::*;

const VIEW: &str = "0123456789abcdef0123456789abcdef";

fn draft() -> Value {
    json!({
        "kind": "message",
        "message": {"to": "Mia", "text": "Running late."},
        "fallback": "A message to Mia is ready.",
    })
}

fn with(fields: Value) -> Value {
    let mut arguments = draft();
    arguments
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    arguments
}

#[test]
fn a_call_shows_changes_or_ends() {
    assert!(matches!(checked(draft()), Ok(ViewWrite::Show(_))));
    assert!(matches!(
        checked(with(json!({"viewId": VIEW, "ifRevision": 2}))),
        Ok(ViewWrite::Change { if_revision: 2, view, .. }) if view.to_string() == VIEW
    ));
    assert!(matches!(
        checked(json!({"viewId": VIEW, "ifRevision": 3, "end": true})),
        Ok(ViewWrite::End { if_revision: 3, .. })
    ));
}

#[test]
fn a_call_that_mixes_them_is_refused() {
    for (arguments, code) in [
        (with(json!({"viewId": VIEW})), "invalid_request"),
        (with(json!({"ifRevision": 1})), "invalid_request"),
        (with(json!({"end": true})), "invalid_request"),
        (
            with(json!({"viewId": VIEW, "ifRevision": 1, "end": true})),
            "invalid_request",
        ),
        (
            with(json!({"viewId": "nope", "ifRevision": 1})),
            "view_not_found",
        ),
        (with(json!({"kind": "steps"})), "view_kind"),
        (json!([]), "invalid_request"),
    ] {
        assert_eq!(checked(arguments).err().as_deref(), Some(code));
    }
}

#[test]
fn spec_chatsecret_001_a_key_is_not_asked_for_here() {
    let ask = json!({
        "kind": "key",
        "key": {"name": "STRIPE_KEY", "service": "Stripe", "why": "to take payments"},
        "fallback": "Stripe's key, please.",
    });
    assert_eq!(checked(ask).err().as_deref(), Some("view_kind"));
    assert_eq!(
        definition()["inputSchema"]["properties"]["kind"]["enum"],
        json!(["message", "page", "checks", "weather", "flight"])
    );
}

#[test]
fn a_body_past_the_records_bound_is_too_long() {
    let text = "語".repeat(MAX_VIEW_TEXT_CHARS);
    let wide = with(json!({"message": {"to": "Mia", "text": text}}));
    assert_eq!(checked(wide).err().as_deref(), Some("view_too_long"));
}

#[test]
fn spec_chatview_011_each_tool_shows_only_what_its_name_says() {
    let names = definitions().map(|tool| tool["name"].clone());
    assert_eq!(names, ["show_view", "set_timer", "show_number"]);
    let timer = json!({
        "kind": "timer",
        "timer": {"label": "Tea", "seconds": 60},
        "fallback": "Set.",
    });
    assert_eq!(checked(timer).err().as_deref(), Some("view_kind"));
    assert_eq!(
        definition()["inputSchema"]["properties"]["kind"]["enum"],
        json!(["message", "page", "checks", "weather", "flight"])
    );
}

#[test]
fn spec_chatview_014_a_timer_takes_a_name_and_a_length_and_no_buttons() {
    let tea = json!({"label": "Tea", "seconds": 1200});
    assert!(matches!(timer_checked(tea), Ok(ViewWrite::Show(_))));
    for label in ["\nTea", "\tTea ", "Tea\n"] {
        let spaced = json!({"label": label, "seconds": 60});
        let Ok(ViewWrite::Show(body)) = timer_checked(spaced) else {
            panic!("{label:?}");
        };
        assert!(
            body.as_str().contains("A timer is running: Tea\""),
            "{label:?}"
        );
    }
    for facts in [
        json!({"label": "Tea", "seconds": 0}),
        json!({"label": "Tea", "seconds": 86_401}),
        json!({"label": "", "seconds": 60}),
        json!({"label": "x".repeat(61), "seconds": 60}),
        json!({"seconds": 60}),
        json!({"label": "Tea", "seconds": 60, "actions": []}),
        json!(["Tea", 60]),
    ] {
        assert!(timer_checked(facts.clone()).is_err(), "{facts}");
    }
}

#[test]
fn no_published_field_may_be_null_or_unknown() {
    let change = with(json!({"viewId": VIEW, "ifRevision": 2}));
    let end = json!({"viewId": VIEW, "ifRevision": 3, "end": true});
    let published = definition()["inputSchema"]["properties"].clone();
    for field in published.as_object().unwrap().keys() {
        for base in [&change, &end] {
            let mut arguments = base.clone();
            arguments[field] = Value::Null;
            assert!(checked(arguments).is_err(), "null {field}");
        }
    }
    let mut unnamed = draft();
    unnamed["message"]["subject"] = Value::Null;
    assert!(checked(unnamed).is_err());
    assert!(checked(with(json!({"title": "Hello"}))).is_err());
    for shape in [Value::Null, json!("arguments"), json!([draft()])] {
        assert!(checked(shape).is_err());
    }
}

#[test]
fn spec_chatview_042_a_message_keeps_the_address_it_goes_to() {
    let mut addressed = draft();
    addressed["message"]["address"] = json!("+16045550142");
    let Ok(ViewWrite::Show(shown)) = checked(addressed.clone()) else {
        panic!("the message is shown");
    };
    assert!(shown.as_str().contains("+16045550142"));
    for wrong in [Value::Null, json!(""), json!("1".repeat(121))] {
        addressed["message"]["address"] = wrong;
        assert!(checked(addressed.clone()).is_err());
    }
}

#[test]
fn spec_chatview_024_a_message_has_nessas_two_buttons_and_no_others() {
    let actions = |arguments: Value| match checked(arguments) {
        Ok(ViewWrite::Show(body)) => {
            serde_json::from_str::<Value>(body.as_str()).unwrap()["actions"].clone()
        }
        other => panic!("the message is shown: {:?}", other.err()),
    };
    let cancel = json!({"id": "cancel", "label": "Cancel", "answer": "Don't send it."});
    let told = json!({"id": "send", "label": "Send", "answer": "Send it."});
    assert_eq!(actions(draft()), json!([told, cancel]));

    let mut texted = draft();
    texted["message"]["address"] = json!("+16045550142");
    texted["message"]["sends"] = json!(false);
    assert_eq!(actions(texted.clone()), json!([told, cancel]));
    texted["message"]["sends"] = json!(true);
    let sent = json!({"id": "send", "label": "Send", "answer": "Sent.", "sends": true});
    assert_eq!(actions(texted.clone()), json!([sent, cancel]));

    texted["message"]["sends"] = Value::Null;
    assert_eq!(checked(texted).err().as_deref(), Some("invalid_request"));
    let mut nowhere = draft();
    nowhere["message"]["sends"] = json!(true);
    assert_eq!(checked(nowhere).err().as_deref(), Some("view_action"));
    let shorter = json!([{"id": "shorter", "label": "Shorter", "answer": "Make it shorter."}]);
    for more in [shorter, json!([]), Value::Null] {
        let arguments = with(json!({"actions": more}));
        assert_eq!(checked(arguments).err().as_deref(), Some(OWN_BUTTONS));
    }
}

#[test]
fn spec_chatview_020_an_agent_names_a_page_but_not_its_file() {
    let page = json!({"artifactId": "a1", "title": "Tapper", "height": "tall"});
    let ask = |page: &Value| json!({"kind": "page", "page": page, "fallback": "A tapper."});
    assert!(matches!(checked(ask(&page)), Ok(ViewWrite::Show(_))));
    let mut with_file = page.clone();
    with_file["file"] = json!({"name": "t.html", "version": 1, "digest": "sha256:0", "size": 1});
    assert_eq!(
        checked(ask(&with_file)).err().as_deref(),
        Some("invalid_request")
    );
}

#[test]
fn spec_chatview_035_an_agent_only_names_the_pull_request() {
    let pull = json!({"repository": "nessalabs/nessa-agent", "number": 12});
    let ask = |pull: &Value| json!({"kind": "checks", "checks": pull, "fallback": "Checks."});
    assert!(matches!(checked(ask(&pull)), Ok(ViewWrite::Show(_))));
    for (field, value) in [("title", json!("Fix")), ("passed", json!(14))] {
        let mut told = pull.clone();
        told[field] = value;
        assert_eq!(
            checked(ask(&told)).err().as_deref(),
            Some("invalid_request")
        );
    }
    for repository in [
        "nessalabs",
        "nessalabs/..",
        "nessalabs/a/b",
        "-a/b",
        "a/b?c",
    ] {
        let unknown = json!({"repository": repository, "number": 12});
        assert_eq!(
            checked(ask(&unknown)).err().as_deref(),
            Some("view_text"),
            "{repository}"
        );
    }
    let mut with_button = ask(&pull);
    with_button["actions"] = json!([{"id": "merge", "label": "Merge", "answer": "Merge it."}]);
    assert_eq!(checked(with_button).err().as_deref(), Some("view_action"));
}

#[test]
fn spec_chatview_031_a_number_says_what_it_is_and_has_no_buttons() {
    let rate = |more: Value| {
        let mut facts = json!({"value": "3.7%", "label": "US annual inflation"});
        let facts_of = facts.as_object_mut().unwrap();
        facts_of.extend(more.as_object().unwrap().clone());
        facts
    };
    let shown = |facts| match figure_checked(facts) {
        Ok(ViewWrite::Show(body)) => body.as_str().to_owned(),
        _ => panic!("a number is shown"),
    };
    let sourced = json!({"period": "November 2026", "source": "Bureau of Labor Statistics"});
    assert!(shown(rate(json!({}))).contains("\"US annual inflation: 3.7%\""));
    assert!(shown(rate(json!({"label": " US annual inflation\n"})))
        .contains("\"US annual inflation: 3.7%\""));
    assert!(shown(rate(sourced))
        .contains("US annual inflation: 3.7%, November 2026, Bureau of Labor Statistics"));
    assert!(matches!(
        figure_checked(rate(json!({"viewId": VIEW, "ifRevision": 1}))),
        Ok(ViewWrite::Change { if_revision: 1, .. })
    ));
    for (more, code) in [
        (json!({"actions": []}), "invalid_request"),
        (json!({"end": true}), "invalid_request"),
        (json!({"viewId": VIEW}), "invalid_request"),
        (json!({"period": null}), "invalid_request"),
        (json!({"value": "9".repeat(25)}), "view_text"),
        (json!({"label": "x".repeat(61)}), "view_text"),
        (json!({"source": " "}), "view_text"),
    ] {
        assert_eq!(
            figure_checked(rate(more.clone())).err().as_deref(),
            Some(code),
            "{more}"
        );
    }
    let elsewhere = json!({"kind": "figure", "figure": rate(json!({})), "fallback": "3.7%"});
    assert_eq!(checked(elsewhere).err().as_deref(), Some("view_kind"));
}

#[test]
fn spec_chatview_037_the_tool_and_the_wire_take_the_same_weather_and_flight() {
    let wire: Value = serde_json::from_str(include_str!(
        "../../../../protocol/product/areas/sessions/schema.json"
    ))
    .unwrap();
    fn limits(at: &Value) -> Value {
        match at {
            Value::Object(fields) => fields
                .iter()
                .filter(|(name, _)| match name.as_str() {
                    "description" | "x-utf8MaxBytes" => false,
                    "minLength" | "maxLength" => !fields.contains_key("pattern"),
                    _ => true,
                })
                .map(|(name, value)| (name.clone(), limits(value)))
                .collect(),
            other => other.clone(),
        }
    }
    fn whole(wire: &Value, at: &Value) -> Value {
        if let Some(name) = at.get("$ref").and_then(Value::as_str) {
            let name = name.trim_start_matches("#/$defs/");
            return whole(wire, &wire["$defs"][name]);
        }
        match at {
            Value::Object(fields) => fields
                .iter()
                .map(|(name, value)| (name.clone(), whole(wire, value)))
                .collect(),
            other => other.clone(),
        }
    }
    let tool = definition();
    for (name, shape) in [("weather", "SessionWeather"), ("flight", "SessionFlight")] {
        assert_eq!(
            limits(&whole(&wire, &wire["$defs"][shape])),
            limits(&tool["inputSchema"]["properties"][name]),
            "{name}"
        );
    }
}
