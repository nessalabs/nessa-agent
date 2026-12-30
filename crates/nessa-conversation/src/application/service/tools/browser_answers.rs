use nessa_browser_contracts::bridge::{EffectOutcome, Navigated};
use serde_json::{json, Value};

pub(super) fn unrecorded(mut value: Value) -> Value {
    value["auditRecorded"] = json!(false);
    value
}

pub(super) fn reason_code(reason: nessa_browser_contracts::bridge::Refusal) -> &'static str {
    use nessa_browser_contracts::bridge::Refusal;
    match reason {
        Refusal::DocumentMismatch => "document_mismatch",
        Refusal::TabNotLive => "tab_not_live",
        Refusal::RevisionNotApplied => "stale_revision",
        Refusal::UnknownTab => "unknown_tab",
        Refusal::RequestConflict => "request_conflict",
        Refusal::EmptyAct => "empty_act",
    }
}

pub(super) fn navigate_json(outcome: &EffectOutcome<Navigated>) -> Value {
    match outcome {
        EffectOutcome::Ok { request, body } => json!({
            "outcome": "ok",
            "requestId": request.as_str(),
            "tab": body.tab().to_string(),
            "document": body.document().to_string(),
            "site": body.site().as_str(),
        }),
        EffectOutcome::Refused { request, reason } => json!({
            "outcome": "refused",
            "requestId": request.as_str(),
            "reason": reason_code(*reason),
        }),
        EffectOutcome::Unconfirmed { request } => json!({
            "outcome": "unconfirmed",
            "requestId": request.as_str(),
        }),
    }
}

pub(super) fn act_json(outcome: &EffectOutcome<nessa_browser_contracts::bridge::Acted>) -> Value {
    match outcome {
        EffectOutcome::Ok { request, body } => json!({
            "outcome": "ok",
            "requestId": request.as_str(),
            "steps": body.steps(),
        }),
        EffectOutcome::Refused { request, reason } => json!({
            "outcome": "refused",
            "requestId": request.as_str(),
            "reason": reason_code(*reason),
        }),
        EffectOutcome::Unconfirmed { request } => json!({
            "outcome": "unconfirmed",
            "requestId": request.as_str(),
        }),
    }
}

pub(super) fn with_site(mut value: Value, site: Option<String>) -> Value {
    if let (Some(site), Some(object)) = (site, value.as_object_mut()) {
        object
            .entry("site".to_owned())
            .or_insert_with(|| Value::from(site));
    }
    value
}
