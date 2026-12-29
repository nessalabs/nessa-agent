//! Codex provider configuration and tool translation for the shared ACP runtime.
//!
//! ```text
//! sessions::AcpBinding<Codex> -> Codex profile -> shared ACP sessions
//!                                   |
//!                             tools wire mapping
//! ```
//! Arrows show construction and calls. Shared ACP owns execution and permission
//! transport; this provider module supplies the configuration Codex opens a
//! session from, the checks that confirm it took it, and the translation of
//! Codex's own tool frames.
//!
//! Codex differs from a harness whose tool set the host configures: it brings
//! its own shell and patch tools, runs them in a sandbox it owns, and asks only
//! when an action leaves that sandbox. This module does not pretend otherwise.
//! It pins the least permissive preset Codex offers, so that everything leaving
//! the sandbox is answered by Nessa's permission owner, and carries everything
//! Codex reports about the rest through as observations. Launch configuration
//! requests user hooks and the legacy notify command off. The pinned loader
//! still applies legacy managed configuration after that request, and ACP
//! exposes no effective setting, so the profile reports native hook suppression
//! as unsupported. The session still starts.
mod errors;
pub mod sessions;
pub(crate) mod tools;

use super::{
    discovery::{Choice, NativeList, NativeReply, Profile},
    Vendor,
};
use crate::executions::usage_limit::UsageLimitFrame;
use crate::wire::ErrorReading;
use nessa_agent_domain::common::value_objects::ImageMediaType;
use nessa_agent_domain::model_metadata::{value_objects::ImageInputLimits, MetadataError};
use nessa_agent_ports::agent_execution::agents::{AgentError, UsageLimit};
use nessa_agent_ports::model_catalog::ListCoverage;
use serde_json::Value;

/// Codex's wire: its own sign-in, usage-limit and failed-turn reports.
#[derive(Clone, Copy, Debug)]
pub struct Codex;

impl ErrorReading for Codex {
    fn sign_in_error(&self, code: i64, data: Option<&Value>) -> bool {
        errors::sign_in(code, data)
    }
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        errors::usage_limit(frame)
    }
    fn reads_usage(&self, _frame: &UsageLimitFrame<'_>) -> bool {
        false
    }
    fn rate_limit_report<'a>(&self, _update: &'a Value) -> Option<&'a Value> {
        None
    }
    fn declared_tool_name<'a>(&self, params: &'a Value) -> Option<&'a str> {
        crate::wire::StandardAcp.declared_tool_name(params)
    }
    fn failure_capability(&self) -> Option<Value> {
        Some(errors::failure_capability())
    }
    fn turn_failure(&self, result: &Value) -> Option<AgentError> {
        errors::turn_failure(result)
    }
}

/// Codex's entry in the list of agents this SDK binds.
pub(super) const VENDOR: Vendor = Vendor {
    discovery: Some(DISCOVERY),
    image_defaults: Some(image_limits),
    ..Vendor::of::<Codex>(&nessa_types::agents::vendors::codex::DESCRIPTOR, &Codex)
};

fn image_limits() -> Result<ImageInputLimits, MetadataError> {
    ImageInputLimits::new(
        vec![ImageMediaType::Png, ImageMediaType::Jpeg],
        5_000_000,
        2048,
        2048,
        2048,
    )
}

const DISCOVERY: Profile = Profile {
    validate: sessions::profile::validate_adapter,
    documentation: "https://developers.openai.com/codex/models/",
    forwarded: |_| Default::default(),
    options: |_| serde_json::json!({}),
    environment: &[
        (
            "CODEX_CONFIG",
            r#"{"features":{"hooks":false},"notify":[]}"#,
        ),
        ("NO_BROWSER", "1"),
        ("INITIAL_AGENT_MODE", sessions::profile::MODE),
    ],
    choice: |id, label, native| {
        Some(Choice {
            id: id.into(),
            label: label.into(),
            image: native.and_then(|reply| input_modalities(reply, id)),
            ..Choice::default()
        })
    },
    default_row: None,
    coverage: ListCoverage::Account,
    native: Some(NativeList {
        args: &["app-server"],
        requests: || {
            vec![
                serde_json::json!({"id":1,"method":"initialize","params":{
                    "clientInfo":{"name":"nessa","version":env!("CARGO_PKG_VERSION")}
                }}),
                serde_json::json!({"id":2,"method":"model/list","params":{}}),
            ]
        },
        reply: |request, message| {
            if message.get("id").is_none() {
                return NativeReply::Other;
            }
            match message.get("result") {
                Some(result)
                    if message["id"] == request["id"]
                        && message.get("error").is_none()
                        && message.get("method").is_none() =>
                {
                    NativeReply::Answer(result.clone())
                }
                _ => NativeReply::Refused,
            }
        },
    }),
};

fn input_modalities(reply: &Value, id: &str) -> Option<bool> {
    let mut rows = reply["data"]
        .as_array()?
        .iter()
        .filter(|row| row["model"] == id);
    let row = rows.next()?;
    if rows.next().is_some() {
        return None;
    }
    let modalities = row["inputModalities"].as_array()?;
    if !modalities.iter().all(Value::is_string) {
        return None;
    }
    Some(modalities.iter().any(|v| v == "image"))
}
