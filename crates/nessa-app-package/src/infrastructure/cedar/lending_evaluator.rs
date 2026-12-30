use std::collections::{HashMap, HashSet};

use cedar_policy::{Context, Entity, RestrictedExpression};
use nessa_cedar::{entity_uid, CedarBundle};
use nessa_session_view::view::CompanionLends;

use crate::application::lending_policy::{
    LentToolDecision, LentToolFacts, LentToolPolicyEvaluator,
};

const SCHEMA: &str = include_str!("lending.schema.json");
const POLICIES: &str = include_str!("lending.cedar");

pub struct CedarLentToolPolicy {
    bundle: CedarBundle,
}

impl CedarLentToolPolicy {
    pub fn new() -> Result<Self, String> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, String> {
        let bundle =
            CedarBundle::from_json_schema(schema, policies).map_err(|error| error.to_string())?;
        Ok(Self { bundle })
    }

    fn ask(&self, facts: &LentToolFacts<'_>) -> Option<LentToolDecision> {
        let agent = entity_uid("NessaLentTool::ChatAgent", "agent").ok()?;
        let action = entity_uid("NessaLentTool::Action", "use").ok()?;
        let tool = entity_uid("NessaLentTool::Tool", facts.name).ok()?;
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
        let entities = self.bundle.entities([shown]).ok()?;
        let request = self
            .bundle
            .request(agent, action, tool, Context::empty())
            .ok()?;
        let outcome = match self.bundle.evaluate(&request, &entities) {
            Ok(outcome) => outcome,
            Err(error) => {
                tracing::error!(tool = facts.name, %error, "a lent tool policy could not be evaluated; not lent");
                return None;
            }
        };
        Some(if outcome.allowed {
            LentToolDecision::Allow
        } else {
            tracing::debug!(
                tool = facts.name,
                "no lent tool policy permits this; not lent"
            );
            LentToolDecision::Deny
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
