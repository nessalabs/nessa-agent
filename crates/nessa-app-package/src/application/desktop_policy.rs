//! May this app, running these bytes, do this on this computer now?
//!
//! ```text
//! app host / Nessa ── DesktopFacts + DesktopAction ──▶ AppDesktopPolicyEvaluator
//!                                                        (infrastructure/cedar)
//!                                                  ◀── Allow | Deny
//! ```
//!
//! The answer is Cedar's. The callers hand over what is true (the bytes'
//! digest, what the manifest asks for, what the grants file holds) and keep
//! none of the conclusion.

use std::collections::BTreeSet;

use crate::domain::desktop::{DesktopGrants, DesktopRequest};

/// What an app may do on this computer beyond its own window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopAction {
    /// Post a notice, or hear a click on one.
    Notify,
    /// Show its tray item, or hear a pick from its menu.
    ShowTray,
    /// Run its own program.
    RunLocalCode,
}

impl DesktopAction {
    /// The action as Cedar and the decision record name it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notify => "notify",
            Self::ShowTray => "showTray",
            Self::RunLocalCode => "runLocalCode",
        }
    }
}

/// What is true when the question is asked.
#[derive(Clone, Copy, Debug)]
pub struct DesktopFacts<'a> {
    /// The app's id.
    pub app: &'a str,
    /// The digest of the bytes that run.
    pub digest: &'a str,
    /// What those bytes' manifest asks for.
    pub asks: &'a BTreeSet<DesktopRequest>,
    /// This computer's grants file, when one reads.
    pub grants: Option<&'a DesktopGrants>,
}

/// Cedar's answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopDecision {
    Allow,
    Deny,
}

/// The one authority for what an installed app may do on this computer.
pub trait AppDesktopPolicyEvaluator: Send + Sync {
    /// Whether `facts` let the app take `action`. Any error denies.
    fn decide(&self, facts: &DesktopFacts<'_>, action: DesktopAction) -> DesktopDecision;
}
