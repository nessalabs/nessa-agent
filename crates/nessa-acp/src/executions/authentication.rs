//! Classify a sign-in failure from ACP fields.
//!
//! ACP protocol 1 gives `-32000` to Authentication required, and every agent
//! keeps that meaning. An agent that also reports a sign-in failure another way
//! says so through its
//! [`ErrorReading::sign_in_error`](crate::wire::ErrorReading::sign_in_error),
//! which reads only structured fields: a message that merely says "Failed to
//! authenticate" without them stays a provider failure.

use crate::wire::ErrorReading;
use serde_json::Value;

/// ACP protocol 1's Authentication required code.
pub(crate) const ACP_AUTH_REQUIRED: i64 = -32000;

/// Whether this prompt-error frame is the provider asking for a new sign-in.
pub(crate) fn requires_sign_in(wire: &dyn ErrorReading, code: i64, data: Option<&Value>) -> bool {
    code == ACP_AUTH_REQUIRED || wire.sign_in_error(code, data)
}

#[cfg(test)]
#[path = "../../tests/acp/executions/authentication.rs"]
mod tests;
