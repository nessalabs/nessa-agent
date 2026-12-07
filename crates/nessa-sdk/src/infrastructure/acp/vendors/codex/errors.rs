//! How Codex's harness reports a sign-in failure and a usage limit.
//!
//! Codex ACP 1.12.0 answers `-32603` with `data.codexErrorInfo` set to
//! `"unauthorized"`, or to an HTTP status of 401, when Codex was given its
//! credentials (`authConfigured`), and `-32000` otherwise. It puts
//! `codexErrorInfo` on the prompt error for `usageLimitExceeded` and does not
//! forward `resetsAt`.

use crate::application::agent_execution::agents::{
    ProviderDiagnostic, UsageLimit, UsageLimitKind, UsageLimitProvider,
};
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
use serde_json::Value;

pub(super) fn sign_in(code: i64, data: Option<&Value>) -> bool {
    code == -32603 && codex_sign_in(data)
}

pub(super) fn usage_limit(frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
    codex_limit(frame.data, frame.message.map(ProviderDiagnostic::new))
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
