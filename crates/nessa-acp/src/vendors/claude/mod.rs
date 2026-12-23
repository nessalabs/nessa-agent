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

use super::{discovery::Profile, Vendor};
use crate::executions::usage_limit::UsageLimitFrame;
use crate::wire::ErrorReading;
use nessa_agent_engine::agent_execution::agents::{AgentError, UsageLimit};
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
        crate::wire::StandardAcp
            .declared_tool_name(params)
            .or_else(|| {
                params
                    .pointer("/toolCall/_meta/claudeCode/toolName")
                    .and_then(Value::as_str)
            })
    }
    fn failure_capability(&self) -> Option<Value> {
        None
    }
    fn turn_failure(&self, _result: &Value) -> Option<AgentError> {
        None
    }
}

/// Claude's entry in the list of agents this SDK binds.
pub(super) const VENDOR: Vendor = Vendor {
    discovery: Some(DISCOVERY),
    ..Vendor::of::<Claude>(&nessa_types::agents::vendors::claude::DESCRIPTOR, &Claude)
};

const DISCOVERY: Profile = Profile {
    validate: sessions::profile::validate_adapter,
    documentation: "https://platform.claude.com/docs/en/about-claude/models/overview",
    forwarded: sessions::forwarded_environment,
    options: |config| {
        let mut meta = serde_json::json!({"claudeCode":{"options":{
            "settingSources":[], "tools":[], "persistSession":false,
            "settings":{"disableAllHooks":true,"allowedMcpServers":[],"disableClaudeAiConnectors":true}
        }}});
        let settings = meta["claudeCode"]["options"]["settings"]
            .as_object_mut()
            .expect("settings object");
        for (key, value) in sessions::profile::forwarded_session_settings(config) {
            settings.entry(key.clone()).or_insert_with(|| value.clone());
        }
        meta
    },
    environment: &[
        ("DISABLE_AUTOUPDATER", "1"),
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
    ],
    selectable: |value| value != "default",
    whole_list: false,
    native: None,
};
