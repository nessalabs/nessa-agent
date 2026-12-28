use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid,
    PolicySet, Request, RestrictedExpression, Schema, ValidationMode, Validator,
};
use nessa_session_view::view::CompanionLends;

use crate::application::lending_policy::{
    LentToolDecision, LentToolFacts, LentToolPolicyEvaluator,
};

const SCHEMA: &str = include_str!("lending.schema.json");
const POLICIES: &str = include_str!("lending.cedar");

pub struct CedarLentToolPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

impl CedarLentToolPolicy {
    pub fn new() -> Result<Self, String> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, String> {
        let schema = Schema::from_json_str(schema).map_err(|error| error.to_string())?;
        let policies = PolicySet::from_str(policies).map_err(|error| error.to_string())?;
        if let Some(unnamed) = policies
            .policies()
            .find(|policy| policy.annotation("id").is_none_or(str::is_empty))
        {
            return Err(format!("policy {} has no @id", unnamed.id()));
        }
        let validation = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            return Err("the lent tool policies do not validate".into());
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }

    fn uid(kind: &str, id: &str) -> Option<EntityUid> {
        Some(EntityUid::from_type_name_and_id(
            EntityTypeName::from_str(kind).ok()?,
            EntityId::new(id),
        ))
    }

    fn ask(&self, facts: &LentToolFacts<'_>) -> Option<LentToolDecision> {
        let agent = Self::uid("NessaLentTool::ChatAgent", "agent")?;
        let action = Self::uid("NessaLentTool::Action", "use")?;
        let tool = Self::uid("NessaLentTool::Tool", facts.name)?;
        let string = |value: &str| RestrictedExpression::new_string(value.to_owned());
        let mut attributes = HashMap::from([(
            "viewLends".to_owned(),
            string(match facts.view_lends {
                CompanionLends::Everything => "everything",
                CompanionLends::Reading => "reading",
                CompanionLends::Nothing => "nothing",
            }),
        )]);
        if let Some(access) = facts.access {
            attributes.insert("access".to_owned(), string(access.as_str()));
        }
        let shown = Entity::new(tool.clone(), attributes, HashSet::new()).ok()?;
        let entities = Entities::from_entities([shown], Some(&self.schema)).ok()?;
        let request =
            Request::new(agent, action, tool, Context::empty(), Some(&self.schema)).ok()?;
        let response = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if let Some(error) = response.diagnostics().errors().next() {
            tracing::error!(tool = facts.name, %error, "a lent tool policy could not be evaluated; not lent");
            return None;
        }
        Some(match response.decision() {
            Decision::Allow => LentToolDecision::Allow,
            Decision::Deny => {
                tracing::debug!(
                    tool = facts.name,
                    "no lent tool policy permits this; not lent"
                );
                LentToolDecision::Deny
            }
        })
    }
}

impl LentToolPolicyEvaluator for CedarLentToolPolicy {
    fn decide(&self, facts: &LentToolFacts<'_>) -> LentToolDecision {
        self.ask(facts).unwrap_or(LentToolDecision::Deny)
    }
}

#[cfg(test)]
#[path = "../../../tests/cedar/lent_tool_table.rs"]
mod table;
