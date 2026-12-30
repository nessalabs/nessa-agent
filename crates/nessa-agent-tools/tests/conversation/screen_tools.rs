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
            Err("invalid_request".into())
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
    for part in ["text", "replace"] {
        assert_eq!(typed[part]["maxLength"], MAX_TYPED_CHARS);
    }
    for code in codes {
        let code = code.as_str().unwrap();
        assert_ne!(meaning(code), last, "{code}");
    }
}
