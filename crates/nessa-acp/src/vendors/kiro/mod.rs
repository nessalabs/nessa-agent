//! Kiro provider configuration and tool translation for the shared ACP runtime.
//!
//! ```text
//! sessions::AcpBinding<Kiro> -> Kiro profile -> shared ACP sessions
//!                                   |
//!                             tools wire mapping
//! ```
//! Arrows show construction and calls. Shared ACP owns execution and permission
//! transport; this module supplies how Kiro is launched, which of Kiro's own
//! agents a session runs as, the checks that confirm Kiro took it, and the
//! translation of the tool frames Kiro reports.
//!
//! Kiro is driven on its `v2` agent engine (`kiro-cli acp --agent-engine v2`).
//! That engine names itself and its version in `initialize`, which is what the
//! version pin is checked against, and it offers Kiro's agents (`kiro_default`,
//! `kiro_planner`, `kiro_guide`, and any the workspace defines) as ACP session
//! modes. A conversation's model, for this binding, is the Kiro agent it runs
//! as: each Kiro agent decides its own model, and Kiro's service routes it.
//!
//! The wire shapes read here are the ones recorded off the `v2` engine in
//! KiroCrew's frame fixtures (`test/fixtures/acp_frames/kiro/`, kiro-cli 2.21
//! through 3.1.0). The pinned 3.8.0 was not run where this was written.
pub mod sessions;
pub(crate) mod tools;

use crate::executions::usage_limit::UsageLimitFrame;
use crate::vendors::{policy_with, OwnLogin, Vendor};
use crate::wire::{ErrorReading, StandardAcp};
use nessa_agent_engine::agent_execution::agents::{AgentError, UsageLimit};
use serde_json::Value;

/// Kiro's entry in the list of agents this SDK binds.
pub(super) const VENDOR: Vendor = Vendor {
    validate_policy: Some(policy_with::<Kiro>),
    own_login: Some(OwnLogin {
        folder: sessions::data_folder,
        environment: sessions::login_environment,
    }),
    ..Vendor::of::<Kiro>(&nessa_types::agents::vendors::kiro::DESCRIPTOR, &Kiro)
};

/// Kiro's wire: plain ACP errors, and its one fixed preset.
#[derive(Clone, Copy, Debug)]
pub struct Kiro;

impl ErrorReading for Kiro {
    fn sign_in_error(&self, code: i64, data: Option<&Value>) -> bool {
        StandardAcp.sign_in_error(code, data)
    }
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        StandardAcp.usage_limit(frame)
    }
    fn reads_usage(&self, _frame: &UsageLimitFrame<'_>) -> bool {
        false
    }
    fn rate_limit_report<'a>(&self, update: &'a Value) -> Option<&'a Value> {
        StandardAcp.rate_limit_report(update)
    }
    fn declared_tool_name<'a>(&self, params: &'a Value) -> Option<&'a str> {
        StandardAcp.declared_tool_name(params)
    }
    fn failure_capability(&self) -> Option<Value> {
        None
    }
    fn turn_failure(&self, _result: &Value) -> Option<AgentError> {
        None
    }
}
