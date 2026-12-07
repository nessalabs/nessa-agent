//! Claude provider configuration and tool schemas for the shared ACP runtime.
//!
//! ```text
//! sessions::AcpBinding<Claude> -> Claude profile -> shared ACP sessions
//!                                    |
//!                                    v
//!                              tools wire mapping
//! ```
//! Arrows show construction and calls. Shared ACP owns execution and permission
//! transport; this provider module supplies configuration and tool input schemas.
mod errors;
pub mod sessions;
pub(crate) mod tools;

use crate::application::agent_execution::agents::UsageLimit;
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
use crate::infrastructure::acp::wire::ErrorReading;
use serde_json::Value;

/// Claude's wire: its own sign-in and usage-limit reports.
#[derive(Clone, Copy, Debug)]
pub struct Claude;

impl ErrorReading for Claude {
    fn sign_in_error(&self, code: i64, data: Option<&Value>) -> bool {
        errors::sign_in(code, data)
    }
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        errors::usage_limit(frame)
    }
    fn reads_usage(&self, _frame: &UsageLimitFrame<'_>) -> bool {
        false
    }
    fn rate_limit_report<'a>(&self, update: &'a Value) -> Option<&'a Value> {
        update
            .get("_meta")
            .and_then(|meta| meta.get(errors::RATE_LIMIT_META))
            .filter(|value| value.is_object())
    }
    fn declared_tool_name<'a>(&self, params: &'a Value) -> Option<&'a str> {
        crate::infrastructure::acp::wire::StandardAcp
            .declared_tool_name(params)
            .or_else(|| {
                params
                    .pointer("/toolCall/_meta/claudeCode/toolName")
                    .and_then(Value::as_str)
            })
    }
}
