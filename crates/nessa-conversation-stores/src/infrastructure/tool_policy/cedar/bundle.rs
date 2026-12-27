use cedar_policy::{Policy, PolicyId, PolicySet, Schema, ValidationMode, Validator};
use std::str::FromStr;

use crate::application::ToolPolicyUnavailable;

use super::grant_rules::GRANT_RULES;

pub(super) const SCHEMA: &str = include_str!("schema.json");

pub(super) const POLICY_FILES: &[&str] = &[include_str!("tools.cedar"), include_str!("apps.cedar")];

const BUILT: &[&str] = &[GRANT_RULES];

pub(super) struct Bundle {
    schema: Schema,
    policies: PolicySet,
}

impl Bundle {
    pub(super) fn load() -> Result<Self, ToolPolicyUnavailable> {
        Self::from_sources(SCHEMA, POLICY_FILES)
    }

    pub(super) fn from_sources(
        schema: &str,
        files: &[&str],
    ) -> Result<Self, ToolPolicyUnavailable> {
        let schema = Schema::from_json_str(schema).map_err(|_| ToolPolicyUnavailable)?;
        let mut named = Vec::new();
        for file in files {
            let parsed = PolicySet::from_str(file).map_err(|_| ToolPolicyUnavailable)?;
            for policy in parsed.policies() {
                let id = policy.annotation("id").ok_or(ToolPolicyUnavailable)?;
                if BUILT.iter().any(|prefix| id.starts_with(prefix)) {
                    return Err(ToolPolicyUnavailable);
                }
                named.push(policy.new_id(PolicyId::new(id)));
            }
        }
        let bundle = Self {
            schema,
            policies: PolicySet::new(),
        };
        let policies = bundle.with(named)?;
        Ok(Self { policies, ..bundle })
    }

    pub(super) fn schema(&self) -> &Schema {
        &self.schema
    }

    pub(super) fn with(&self, extra: Vec<Policy>) -> Result<PolicySet, ToolPolicyUnavailable> {
        let mut policies = self.policies.clone();
        for policy in extra {
            policies.add(policy).map_err(|_| ToolPolicyUnavailable)?;
        }
        let validation =
            Validator::new(self.schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            return Err(ToolPolicyUnavailable);
        }
        Ok(policies)
    }

    pub(super) fn policies(&self) -> &PolicySet {
        &self.policies
    }
}
