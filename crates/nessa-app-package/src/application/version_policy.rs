use std::collections::BTreeSet;

use nessa_apps_core::source::AppSource;
use nessa_types::app_identity::ExtensionAppId;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TeamRules {
    approved: BTreeSet<(ExtensionAppId, String)>,
    blocked: BTreeSet<AppSource>,
}

impl TeamRules {
    pub fn new(
        approved: impl IntoIterator<Item = (ExtensionAppId, String)>,
        blocked: impl IntoIterator<Item = AppSource>,
    ) -> Self {
        Self {
            approved: approved.into_iter().collect(),
            blocked: blocked.into_iter().collect(),
        }
    }

    pub fn approved(&self) -> impl Iterator<Item = (&ExtensionAppId, &str)> {
        self.approved
            .iter()
            .map(|(app, digest)| (app, digest.as_str()))
    }

    pub fn blocked(&self) -> impl Iterator<Item = &AppSource> {
        self.blocked.iter()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VersionAction {
    Install,
    InstallOnCheck,
    MadeByNessa,
}

impl VersionAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::InstallOnCheck => "installOnCheck",
            Self::MadeByNessa => "madeByNessa",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VersionFacts<'a> {
    pub app: &'a ExtensionAppId,
    pub digest: &'a str,
    pub source: Option<&'a AppSource>,
    pub team: &'a TeamRules,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VersionDecision {
    Allow,
    Deny,
}

pub trait AppVersionPolicyEvaluator: Send + Sync {
    fn decide(&self, facts: &VersionFacts<'_>, action: VersionAction) -> VersionDecision;
}
