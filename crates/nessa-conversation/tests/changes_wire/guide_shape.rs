use super::*;
use nessa_changes::domain::{MAX_GUIDE_PARTS, MAX_TEXT_BYTES};

fn schema() -> Value {
    serde_json::from_str(SCHEMA_JSON).unwrap()
}

#[test]
fn the_domain_bounds_agree_with_the_published_schema() {
    let defs = &schema()["$defs"];
    assert_eq!(
        defs["ChangesListResult"]["properties"]["items"]["maxItems"],
        json!(crate::changes_wire::MAX_PAGE_ROWS)
    );
    assert_eq!(
        defs["ChangesPath"]["x-utf8MaxBytes"],
        json!(nessa_changes::domain::MAX_PATH_BYTES)
    );
    assert_eq!(
        defs["ChangesReadFileParams"]["properties"]["maxBytes"]["maximum"],
        json!(nessa_changes::application::MAX_FILE_RANGE_BYTES)
    );
    assert_eq!(
        defs["ChangesReadFileResult"]["properties"]["limit"]["const"],
        json!(MAX_TEXT_BYTES)
    );
    assert_eq!(
        defs["SessionPush"]["properties"]["commits"]["maxItems"],
        json!(nessa_changes::domain::MAX_PUSHED_COMMITS)
    );
    assert_eq!(
        defs["SessionPushedCommit"]["properties"]["title"]["maxLength"],
        json!(nessa_changes::domain::MAX_COMMIT_TITLE_CHARS)
    );
    let parts_cap = defs["ChangeGuide"]["properties"]["parts"]["maxItems"]
        .as_u64()
        .unwrap();
    assert!(
        parts_cap as usize >= MAX_GUIDE_PARTS,
        "the schema must not refuse a guide the check owns"
    );
}

#[test]
fn the_shape_refuses_a_field_past_its_bound_and_accepts_one_inside() {
    let shape = SchemaGuideShape::new();
    let mut guide = json!({
        "overview": {"title": "t", "summary": "s", "points": ["a", "b", "c"], "flow": {"unchanged": "no flow"}},
        "parts": [{"title": "p", "body": "b", "files": [{"path": "a.txt"}]}],
    });
    assert!(shape.accepts(&guide));
    guide["overview"]["points"][0] = json!("é".repeat(201));
    assert!(!shape.accepts(&guide));
    guide["overview"]["points"][0] = json!("a");
    guide["overview"]["flow"] = json!({"unchanged": "x", "before": {"actors": [], "steps": []}});
    assert!(!shape.accepts(&guide));
}

#[test]
fn the_tool_schema_is_change_guide_with_no_references_left() {
    let inlined = guide_input_schema();
    let rendered = inlined.to_string();
    assert!(!rendered.contains("$ref"));
    assert!(!rendered.contains("(?!"));
    assert!(!rendered.contains("(?="));
    assert!(!rendered.contains("(?<"));
    assert!(!rendered.contains("x-utf8MaxBytes"));
    assert_eq!(inlined["required"], json!(["overview", "parts"]));
    assert_eq!(
        inlined["properties"]["overview"]["properties"]["title"]["maxLength"],
        schema()["$defs"]["ChangeOverview"]["properties"]["title"]["maxLength"]
    );
}

#[test]
fn the_outline_names_every_file_line_range_and_sequence_of_a_guide() {
    let sequence = |id: &str| {
        json!({
            "actors": [{"id": id, "label": id}, {"id": "B", "label": "B"}],
            "steps": [{"from": id, "to": "B", "label": "calls"}],
        })
    };
    let guide = json!({
        "overview": {
            "title": "t",
            "summary": "s",
            "points": ["a", "b", "c"],
            "flow": {"before": sequence("A"), "after": sequence("C")},
        },
        "parts": [
            {"title": "p", "body": "b", "files": [{"path": "a.txt", "lines": {"start": 2, "end": 3}}]},
            {"title": "q", "body": "b", "files": [{"path": "b.txt"}]},
        ],
        "smaller": {
            "summary": "s",
            "groups": [{"label": "l", "files": [{"path": "c.txt"}]}],
            "rest": {"label": "r"},
        },
    });
    let shape = SchemaGuideShape::new();
    assert!(shape.accepts(&guide));
    let outline = shape.outline(&guide).unwrap();
    assert_eq!(outline.parts, 2);
    assert!(outline.rest);
    assert_eq!(
        outline
            .refs
            .iter()
            .map(|file| (file.path.as_str(), file.lines))
            .collect::<Vec<_>>(),
        [("a.txt", Some((2, 3))), ("b.txt", None), ("c.txt", None)]
    );
    assert_eq!(
        outline
            .sequences
            .iter()
            .map(|sequence| (sequence.actors.join(" "), sequence.steps.clone()))
            .collect::<Vec<_>>(),
        [
            ("A B".to_owned(), vec![("A".to_owned(), "B".to_owned())]),
            ("C B".to_owned(), vec![("C".to_owned(), "B".to_owned())]),
        ]
    );
    let mut without = guide;
    without["smaller"].as_object_mut().unwrap().remove("rest");
    assert!(!shape.outline(&without).unwrap().rest);
    assert!(shape.outline(&json!({"overview": 1})).is_none());
}

#[test]
fn a_guide_only_the_domain_refuses_passes_the_published_shape() {
    let file = |lines: Value| match lines {
        Value::Null => json!({"path": "a.txt"}),
        lines => json!({"path": "a.txt", "lines": lines}),
    };
    let guide = |parts: usize, lines: Value| {
        json!({
            "overview": {"title": "t", "summary": "s", "points": ["a", "b", "c"], "flow": {"unchanged": "no flow"}},
            "parts": vec![json!({"title": "p", "body": "b", "files": [file(lines)]}); parts],
            "smaller": {"summary": "s", "groups": [{"label": "l", "files": [{"path": "a.txt"}]}]},
        })
    };
    let shape = SchemaGuideShape::new();
    for parts in [0, MAX_GUIDE_PARTS + 1] {
        let guide = guide(parts, Value::Null);
        assert!(shape.accepts(&guide), "{parts} parts");
        assert_eq!(shape.outline(&guide).unwrap().parts, parts);
    }
    let backwards = guide(1, json!({"start": 3, "end": 2}));
    assert!(shape.accepts(&backwards));
    assert_eq!(
        shape.outline(&backwards).unwrap().refs[0].lines,
        Some((3, 2))
    );
    let mut stranger = guide(1, Value::Null);
    stranger["overview"]["flow"] = json!({
        "before": {"actors": [{"id": "A", "label": "A"}, {"id": "B", "label": "B"}], "steps": [{"from": "A", "to": "C", "label": "calls"}]},
        "after": {"actors": [{"id": "A", "label": "A"}, {"id": "B", "label": "B"}], "steps": [{"from": "A", "to": "B", "label": "calls"}]},
    });
    assert!(shape.accepts(&stranger));
    assert_eq!(
        shape.outline(&stranger).unwrap().sequences[0].steps[0].1,
        "C"
    );
    let mut long_title = guide(1, Value::Null);
    long_title["overview"]["title"] = json!("t".repeat(80));
    assert!(shape.accepts(&long_title));
    long_title["overview"]["title"] = json!("t".repeat(81));
    assert!(!shape.accepts(&long_title));
}
