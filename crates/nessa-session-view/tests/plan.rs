use super::*;
use serde_json::json;

fn step(text: &str, status: &str) -> Value {
    json!({"text": text, "status": status})
}

#[test]
fn every_status_is_accepted_and_text_is_trimmed() {
    let steps = checked(json!({"steps": [
        step(" a ", "pending"), step("b", "in_progress"), step("c", "done"),
        {"text": "d", "status": "failed", "note": " 403 "},
        {"text": "e", "status": "skipped", "note": "not needed"},
    ]}))
    .unwrap();
    assert_eq!(steps.len(), 5);
    assert_eq!(steps[0].text, "a");
    assert_eq!(steps[3].note.as_deref(), Some("403"));
    assert_eq!(
        serde_json::to_value(&steps[1]).unwrap(),
        json!({"text": "b", "status": "in_progress"})
    );
}

#[test]
fn an_empty_plan_is_valid_and_not_finished() {
    let steps = checked(json!({"steps": []})).unwrap();
    assert!(steps.is_empty());
    assert!(!finished(&steps));
}

#[test]
fn finished_means_every_step_done_or_skipped() {
    let done = checked(json!({"steps": [step("a", "done"), step("b", "skipped")]})).unwrap();
    assert!(finished(&done));
    for open in ["pending", "in_progress", "failed"] {
        let steps = checked(json!({"steps": [step("a", "done"), step("b", open)]})).unwrap();
        assert!(!finished(&steps), "{open}");
    }
}

#[test]
fn refusals_name_what_to_fix() {
    let refused = |arguments: Value| checked(arguments).unwrap_err().code();
    let too_many: Vec<Value> = (0..=MAX_PLAN_STEPS).map(|_| step("x", "pending")).collect();
    assert_eq!(refused(json!({"steps": too_many})), "plan_too_long");
    let long = "x".repeat(MAX_PLAN_TEXT_CHARS + 1);
    assert_eq!(
        refused(json!({"steps": [step(&long, "done")]})),
        "plan_step_text"
    );
    assert_eq!(
        refused(json!({"steps": [step("two\nlines", "done")]})),
        "plan_step_text"
    );
    assert_eq!(
        refused(json!({"steps": [step("  ", "done")]})),
        "plan_step_text"
    );
    assert_eq!(
        refused(json!({"steps": [{"text": "a", "status": "failed", "note": "a\nb"}]})),
        "plan_step_note"
    );
    let edge = "é".repeat(MAX_PLAN_TEXT_CHARS);
    assert!(checked(json!({"steps": [step(&edge, "done")]})).is_ok());
    for bad in [
        json!({"steps": [step("a", "completed")]}),
        json!({"steps": [{"text": "a"}]}),
        json!({"steps": [{"text": "a", "status": "done", "extra": 1}]}),
        json!({"steps": [{"text": "a", "status": "done", "note": null}]}),
        json!({}),
        json!([]),
    ] {
        assert_eq!(refused(bad), "invalid_request");
    }
}
