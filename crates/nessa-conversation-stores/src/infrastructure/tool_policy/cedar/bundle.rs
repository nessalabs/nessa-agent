use cedar_policy::{Policy, PolicySet};
use nessa_cedar::CedarBundle;

use crate::application::ToolPolicyUnavailable;

use super::grant_rules::GRANT_RULES;

pub(super) const SCHEMA: &str = include_str!("schema.json");

pub(super) const POLICY_FILES: &[&str] = &[include_str!("tools.cedar"), include_str!("apps.cedar")];

const BUILT: &[&str] = &[GRANT_RULES];

pub(super) struct Bundle {
    inner: CedarBundle,
}

impl Bundle {
    pub(super) fn load() -> Result<Self, ToolPolicyUnavailable> {
        Self::from_sources(SCHEMA, POLICY_FILES)
    }

    pub(super) fn from_sources(
        schema: &str,
        files: &[&str],
    ) -> Result<Self, ToolPolicyUnavailable> {
        let inner = CedarBundle::from_json_schema_files(schema, files, BUILT)
            .map_err(|_| ToolPolicyUnavailable)?;
        Ok(Self { inner })
    }

    pub(super) fn inner(&self) -> &CedarBundle {
        &self.inner
    }

    pub(super) fn with(&self, extra: Vec<Policy>) -> Result<PolicySet, ToolPolicyUnavailable> {
        self.inner
            .with_extra_policies(extra)
            .map_err(|_| ToolPolicyUnavailable)
    }

    pub(super) fn policies(&self) -> &PolicySet {
        self.inner.policies()
    }
}
