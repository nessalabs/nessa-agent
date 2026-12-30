use super::*;

#[test]
fn spec_onscreen_009_a_call_reads_or_types_at_a_reading() {
    assert_eq!(checked(READ_FIELD_TOOL, json!({})), Ok(ScreenAction::Read));
    let typed = json!({"text": "at six", "reading": 3, "replace": "at five"});
    let action = ScreenAction::Type {
        text: "at six".into(),
        reading: 3,
        replace: Some("at five".into()),
    };
    assert_eq!(checked(TYPE_TEXT_TOOL, typed), Ok(action));
    for wrong in [
        json!({"text": "at six"}),
        json!({"text": "", "reading": 3}),
        json!({"text": "at six", "reading": 0}),
        json!({"text": "at six", "reading": 3, "replace": ""}),
        json!({"text": "a".repeat(MAX_TYPED_CHARS + 1), "reading": 3}),
        json!({"text": "at six", "reading": 3, "send": true}),
    ] {
        assert_eq!(
            checked(TYPE_TEXT_TOOL, wrong),
            Err("invalid_request".to_owned().into())
        );
    }
    assert!(checked(READ_FIELD_TOOL, json!({"app": "Mail"})).is_err());
}

#[test]
fn spec_onscreen_009_every_refusal_says_what_to_do_next() {
    let shapes = include_str!("../../../../protocol/product/areas/desk/schema.json");
    let shapes: Value = serde_json::from_str(shapes).unwrap();
    let codes = shapes["$defs"]["ScreenRefusal"]["enum"].as_array().unwrap();
    assert!(codes.len() > 15);
    let last = meaning("anything else");
    let typed = &shapes["$defs"]["ScreenAction"]["properties"];
    for part in ["text", "replace", "copy"] {
        assert_eq!(typed[part]["maxLength"], MAX_TYPED_CHARS);
    }
    for part in ["x", "y"] {
        let spot = &shapes["$defs"]["ScreenSpot"]["properties"][part];
        assert_eq!(spot["maximum"], limits::SPOTS);
    }
    for code in codes {
        let code = code.as_str().unwrap();
        assert_ne!(meaning(code), last, "{code}");
    }
}

#[test]
fn spec_onscreen_010_a_card_is_a_line_with_a_spot_and_words_to_copy() {
    let shown = json!({"text": " Click\n here ", "at": {"x": 0, "y": 1000}, "copy": "Hi"});
    let action = ScreenAction::Show {
        text: "Click here".into(),
        at: Some(nessa_workspace_windows::ScreenSpot { x: 0, y: 1_000 }),
        copy: Some("Hi".into()),
        marks: Vec::new(),
        drawing: None,
    };
    assert_eq!(checked(SHOW_CARD_TOOL, shown), Ok(action));
    let most = "é".repeat(MAX_LINE_CHARS);
    assert!(checked(SHOW_CARD_TOOL, json!({"text": most})).is_ok());
    for wrong in [
        json!({}),
        json!({"text": " "}),
        json!({"text": "a".repeat(MAX_LINE_CHARS + 1)}),
        json!({"text": "a", "at": {"x": 1001, "y": 0}}),
        json!({"text": "a", "at": {"x": 1}}),
        json!({"text": "a", "at": null}),
        json!({"text": "a", "copy": ""}),
        json!({"text": "a", "buttons": ["OK"]}),
    ] {
        let said = checked(SHOW_CARD_TOOL, wrong.clone());
        assert_eq!(said, Err("invalid_request".to_owned().into()), "{wrong}");
    }
}
