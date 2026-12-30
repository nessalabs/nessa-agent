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

use super::{
    discovery::{Choice, NativeList, NativeReply, Profile},
    Vendor,
};
use crate::executions::usage_limit::UsageLimitFrame;
use crate::wire::ErrorReading;
use nessa_agent_domain::model_metadata::value_objects::{EffortLevel, EffortLevels};
use nessa_agent_ports::agent_execution::agents::{AgentError, UsageLimit};
use nessa_agent_ports::dto::ReasoningDto;
use nessa_agent_ports::model_catalog::ListCoverage;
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
    fn own_metadata(&self) -> Option<&'static str> {
        Some("claudeCode")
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
    choice: exact_choice,
    default_row: Some("default"),
    coverage: ListCoverage::Lineup,
    native: Some(NativeList {
        args: &[
            "--print",
            "--verbose",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--setting-sources",
            "",
            "--strict-mcp-config",
            "--tools",
            "",
            "--no-session-persistence",
            "--settings",
            r#"{"disableAllHooks":true,"disableClaudeAiConnectors":true}"#,
        ],
        requests: || {
            vec![serde_json::json!({
                "type":"control_request","request_id":"models","request":{"subtype":"initialize"}
            })]
        },
        reply: |request, message| {
            if message["type"] != "control_response" {
                return NativeReply::Other;
            }
            let response = &message["response"];
            if response["request_id"] != request["request_id"] || response["subtype"] != "success" {
                return NativeReply::Refused;
            }
            NativeReply::Answer(response["response"]["models"].clone())
        },
    }),
};

fn exact_choice(value: &str, label: &str, native: Option<&Value>) -> Option<Choice> {
    let row = native?
        .as_array()?
        .iter()
        .find(|row| row["value"] == value || row["resolvedModel"] == value)?;
    let resolved = row["resolvedModel"].as_str()?;
    let id = resolved.strip_suffix("[1m]").unwrap_or(resolved);
    if !id.starts_with("claude-") {
        return None;
    }
    let levels = row["supportedEffortLevels"].as_array().and_then(|levels| {
        let levels = levels
            .iter()
            .map(|level| EffortLevel::new(level.as_str()?.to_owned()).ok())
            .collect::<Option<Vec<_>>>()?;
        EffortLevels::new(levels).ok()
    });
    let label = label.strip_suffix(" (1M context)").unwrap_or(label);
    Some(Choice {
        id: id.into(),
        label: match label.strip_prefix("Claude ") {
            Some(_) => label.into(),
            None => format!("Claude {label}"),
        },
        image: None,
        reasoning: levels.map(|levels| ReasoningDto {
            effort_levels: levels
                .levels()
                .iter()
                .map(|level| level.as_str().to_owned())
                .collect(),
        }),
        fast_mode: row["supportsFastMode"] == true,
    })
}
