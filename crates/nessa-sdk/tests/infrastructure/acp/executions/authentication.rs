//! Sign-in failures are read from each pinned harness's structured field,
//! never from its text, and only for the harness that sends that field.
use super::*;
use crate::application::agent_execution::agents::AgentError;
use crate::infrastructure::acp::executions::worker::provider_failure_with;
use crate::infrastructure::json_rpc::RpcError;
use serde_json::json;

const EXPIRED: &str = "Failed to authenticate: OAuth session expired and could not be refreshed";

fn failure(wire: Option<ErrorWire>, code: i64, data: Option<Value>) -> AgentError {
    provider_failure_with(
        "prompt",
        RpcError {
            code,
            message: Some(EXPIRED.into()),
            data,
        },
        None,
        wire,
    )
}

#[test]
fn acp_auth_required_is_sign_in_on_every_wire() {
    for wire in [None, Some(ErrorWire::Claude), Some(ErrorWire::Codex)] {
        assert!(requires_sign_in(wire, ACP_AUTH_REQUIRED, None));
        assert!(failure(wire, ACP_AUTH_REQUIRED, None).authentication_required());
    }
}

#[test]
fn claude_expired_oauth_is_sign_in_and_not_owed() {
    let error = failure(
        Some(ErrorWire::Claude),
        -32603,
        Some(json!({"errorKind": "authentication_failed"})),
    );
    assert!(error.authentication_required());
    assert!(
        !error.leaves_work_owed(),
        "a sign-in failure is never resumed"
    );
    match error {
        AgentError::AuthenticationRequired { diagnostic } => {
            assert_eq!(diagnostic.unwrap().as_str(), EXPIRED)
        }
        other => panic!("expected a sign-in failure, got {other:?}"),
    }
    assert!(requires_sign_in(
        Some(ErrorWire::Claude),
        -32603,
        Some(&json!({"errorKind": "oauth_org_not_allowed"}))
    ));
}

#[test]
fn claude_other_kinds_and_bare_text_stay_provider_failures() {
    for data in [
        None,
        Some(json!({})),
        Some(json!({"errorKind": "server_error"})),
        Some(json!({"errorKind": "overloaded"})),
        Some(json!({"errorKind": 7})),
    ] {
        let error = failure(Some(ErrorWire::Claude), -32603, data.clone());
        assert!(!error.authentication_required(), "{data:?}");
    }
    assert!(!requires_sign_in(
        Some(ErrorWire::Claude),
        -32602,
        Some(&json!({"errorKind": "authentication_failed"}))
    ));
}

#[test]
fn codex_unauthorized_is_sign_in() {
    assert!(failure(
        Some(ErrorWire::Codex),
        -32603,
        Some(json!({"message": "unauthorized", "codexErrorInfo": "unauthorized"})),
    )
    .authentication_required());
    assert!(requires_sign_in(
        Some(ErrorWire::Codex),
        -32603,
        Some(
            &json!({"codexErrorInfo": {"responseStreamConnectionFailed": {"httpStatusCode": 401}}})
        )
    ));
}

#[test]
fn codex_retrying_or_other_statuses_stay_provider_failures() {
    for data in [
        json!({"codexErrorInfo": "unauthorized", "willRetry": true}),
        json!({"codexErrorInfo": "usageLimitExceeded"}),
        json!({"codexErrorInfo": {"httpConnectionFailed": {"httpStatusCode": 503}}}),
        json!({"codexErrorInfo": {"httpConnectionFailed": {"httpStatusCode": null}}}),
    ] {
        assert!(
            !requires_sign_in(Some(ErrorWire::Codex), -32603, Some(&data)),
            "{data}"
        );
    }
}

#[test]
fn a_profile_without_a_wire_reads_only_acp_auth_required() {
    assert!(!failure(
        None,
        -32603,
        Some(json!({"errorKind": "authentication_failed"})),
    )
    .authentication_required());
    assert!(!requires_sign_in(
        None,
        -32603,
        Some(&json!({"codexErrorInfo": "unauthorized"}))
    ));
}

#[test]
fn one_wire_does_not_read_the_other_harness_field() {
    assert!(!requires_sign_in(
        Some(ErrorWire::Claude),
        -32603,
        Some(&json!({"codexErrorInfo": "unauthorized"}))
    ));
    assert!(!requires_sign_in(
        Some(ErrorWire::Codex),
        -32603,
        Some(&json!({"errorKind": "authentication_failed"}))
    ));
}
