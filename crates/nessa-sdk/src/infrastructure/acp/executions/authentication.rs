//! Classify a sign-in failure from ACP fields the pinned harnesses actually send.
//!
//! ACP protocol 1 gives `-32000` to Authentication required, and every profile
//! keeps that meaning. Two pinned harnesses also report a sign-in failure as an
//! internal error with a structured field, and only those fields are read here:
//!
//! - Claude ACP 0.76.0 fails a turn whose assistant message carries Agent SDK
//!   0.3.257's `error: "authentication_failed"` (an expired or revoked OAuth
//!   login) or `"oauth_org_not_allowed"` with `-32603` and
//!   `data.errorKind` set to that value.
//! - Codex ACP 1.12.0 answers `-32603` with `data.codexErrorInfo` set to
//!   `"unauthorized"`, or to an HTTP status of 401, when Codex was given its
//!   credentials (`authConfigured`), and `-32000` otherwise.
//!
//! The provider's text is never read: a message that merely says "Failed to
//! authenticate" without the field stays a provider failure.

use crate::infrastructure::acp::profile::ErrorWire;
use serde_json::Value;

/// Agent SDK 0.3.257 `SDKAssistantMessageError` values that a new sign-in fixes.
const CLAUDE_SIGN_IN_KINDS: &[&str] = &["authentication_failed", "oauth_org_not_allowed"];

/// ACP protocol 1's Authentication required code.
pub(in crate::infrastructure::acp) const ACP_AUTH_REQUIRED: i64 = -32000;

/// Whether this prompt-error frame is the provider asking for a new sign-in.
pub(in crate::infrastructure::acp) fn requires_sign_in(
    wire: Option<ErrorWire>,
    code: i64,
    data: Option<&Value>,
) -> bool {
    if code == ACP_AUTH_REQUIRED {
        return true;
    }
    match wire {
        Some(ErrorWire::Claude) => code == -32603 && claude_sign_in(data),
        Some(ErrorWire::Codex) => code == -32603 && codex_sign_in(data),
        None => false,
    }
}

fn claude_sign_in(data: Option<&Value>) -> bool {
    data.and_then(|value| value.get("errorKind"))
        .and_then(Value::as_str)
        .is_some_and(|kind| CLAUDE_SIGN_IN_KINDS.contains(&kind))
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

#[cfg(test)]
#[path = "../../../../tests/infrastructure/acp/executions/authentication.rs"]
mod tests;
