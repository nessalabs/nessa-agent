use std::collections::BTreeSet;

use crate::domain::desktop::{DesktopGrants, DesktopRequest};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopAction {
    Notify,
    ShowTray,
    RunLocalCode,
}

impl DesktopAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notify => "notify",
            Self::ShowTray => "showTray",
            Self::RunLocalCode => "runLocalCode",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DesktopFacts<'a> {
    pub app: &'a str,
    pub digest: &'a str,
    pub asks: &'a BTreeSet<DesktopRequest>,
    pub grants: Option<&'a DesktopGrants>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopDecision {
    Allow,
    Deny,
}

pub trait AppDesktopPolicyEvaluator: Send + Sync {
    fn decide(&self, facts: &DesktopFacts<'_>, action: DesktopAction) -> DesktopDecision;
}
