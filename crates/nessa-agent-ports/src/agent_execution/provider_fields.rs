//! Reading a provider's JSON fields, for every adapter that speaks JSON to one.
use super::agents::AgentError;
use serde_json::Value;

/// `message`, as the failure of a provider that broke its protocol.
pub fn protocol(message: &str) -> AgentError {
    AgentError::Protocol(message.into())
}

/// The longest provider identifier (a session's, a tool call's) kept.
#[doc(hidden)]
pub const MAX_IDENTIFIER_BYTES: usize = 256;

#[doc(hidden)]
pub fn string<'a>(value: &'a Value, field: &str) -> Result<&'a str, AgentError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| protocol(&format!("missing {field}")))
}
#[doc(hidden)]
pub fn identifier<'a>(value: &'a Value, field: &str) -> Result<&'a str, AgentError> {
    let value = string(value, field)?;
    if value.len() > MAX_IDENTIFIER_BYTES {
        return Err(protocol("identifier exceeds limit"));
    }
    Ok(value)
}
