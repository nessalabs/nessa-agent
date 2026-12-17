//! How Codex's harness reports a sign-in failure and a usage limit.
//!
//! Codex ACP 1.12.0 answers `-32603` with `data.codexErrorInfo` set to
//! `"unauthorized"`, or to an HTTP status of 401, when Codex was given its
//! credentials (`authConfigured`), and `-32000` otherwise. It puts
//! `codexErrorInfo` on the prompt error for `usageLimitExceeded` and does not
//! forward `resetsAt`.
//!
//! Without more, a turn that fails for any other reason ends as `end_turn`
//! with the provider's error written into the transcript as the agent's own
//! answer, so a person reads raw provider JSON as a reply. This client
//! therefore asks for the harness's typed session failures in `initialize`
//! (`_meta.jetbrains.air`, capability `sessionFailure`). With them, every
//! failed turn, sign-in and usage limit included, ends as `end_turn` with
//! `_meta.jetbrains.air.sessionFailure` on the prompt result and no text, and
//! warnings and retries arrive as `session_info_update`, which this client
//! does not show. The failure's `category` and `actions` decide which error
//! it is; its `title` is kept only as the diagnostic.

use crate::application::agent_execution::agents::{
    AgentError, ProviderDiagnostic, UsageLimit, UsageLimitKind, UsageLimitProvider,
};
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
use serde_json::{json, Value};

pub(super) fn sign_in(code: i64, data: Option<&Value>) -> bool {
    code == -32603 && codex_sign_in(data)
}

pub(super) fn usage_limit(frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
    codex_limit(frame.data, frame.message.map(ProviderDiagnostic::new))
}

/// The JSON-RPC code a typed failure is recorded under: the one the harness
/// gives the failures it raises as errors.
const TURN_FAILURE_CODE: i64 = -32603;

pub(super) fn failure_capability() -> Value {
    json!({"jetbrains":{"air":{"version":1,"capabilities":["sessionFailure"]}}})
}

/// The error a prompt result's typed session failure reports.
///
/// Only a failure of severity `error` ends the turn as failed; a warning is
/// advisory. `access` is a sign-in, and `limit` with no action the person can
/// take here is the account's usage limit (`usageLimitExceeded`): a rate
/// limit offers a retry, and an exhausted context or session budget a new
/// session. Everything else is the provider's error.
pub(super) fn turn_failure(result: &Value) -> Option<AgentError> {
    let failure = result.pointer("/_meta/jetbrains/air/sessionFailure")?;
    if failure.get("severity").and_then(Value::as_str) != Some("error") {
        return None;
    }
    let diagnostic = failure
        .get("title")
        .and_then(Value::as_str)
        .map(ProviderDiagnostic::new);
    let no_action = failure
        .get("actions")
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty);
    Some(match failure.get("category").and_then(Value::as_str) {
        Some("access") => AgentError::AuthenticationRequired { diagnostic },
        Some("limit") if no_action => AgentError::UsageLimitReached(UsageLimit::unknown(
            UsageLimitProvider::of(nessa_types::agents::AgentId::CODEX),
            UsageLimitKind::Unspecified,
            diagnostic,
        )),
        _ => AgentError::Provider {
            code: TURN_FAILURE_CODE,
            diagnostic,
        },
    })
}

fn codex_sign_in(data: Option<&Value>) -> bool {
    let Some(data) = data else {
        return false;
    };
    if data.get("willRetry").and_then(Value::as_bool) == Some(true) {
        return false;
    }
    match data.get("codexErrorInfo") {
        Some(Value::String(kind)) => kind == "unauthorized",
        Some(Value::Object(info)) => info.values().next().is_some_and(|details| {
            details.get("httpStatusCode").and_then(Value::as_i64) == Some(401)
        }),
        _ => false,
    }
}
fn codex_limit(data: Option<&Value>, diagnostic: Option<ProviderDiagnostic>) -> Option<UsageLimit> {
    let data = data?;
    if truth(data.get("willRetry")) {
        return None;
    }
    let info = data.get("codexErrorInfo")?;
    let Value::String(kind) = info else {
        return None;
    };
    if kind != "usageLimitExceeded" {
        return None;
    }
    Some(UsageLimit::unknown(
        UsageLimitProvider::of(nessa_types::agents::AgentId::CODEX),
        UsageLimitKind::Unspecified,
        diagnostic,
    ))
}

fn truth(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(value)) => *value,
        _ => false,
    }
}
