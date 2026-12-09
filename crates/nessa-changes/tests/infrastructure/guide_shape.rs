use super::*;
use crate::domain::{MAX_GUIDE_PARTS, MAX_TEXT_BYTES};

fn schema() -> Value {
    serde_json::from_str(SCHEMA_JSON).unwrap()
}

#[test]
fn the_domain_bounds_agree_with_the_published_schema() {
    let defs = &schema()["$defs"];
    assert_eq!(
        defs["ChangesReadResult"]["properties"]["files"]["maxItems"],
        json!(crate::infrastructure::wire::MAX_PAGE_ROWS)
    );
    assert_eq!(
        defs["ChangesPath"]["x-utf8MaxBytes"],
        json!(crate::domain::MAX_PATH_BYTES)
    );
    assert_eq!(
        defs["ChangesFileParams"]["properties"]["maxBytes"]["maximum"],
        json!(crate::application::MAX_FILE_RANGE_BYTES)
    );
    assert_eq!(
        defs["ChangesFileResult"]["properties"]["limit"]["const"],
        json!(MAX_TEXT_BYTES)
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
