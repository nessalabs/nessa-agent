//! The checked-in bundle, loaded once, and each question asked of it.

use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid,
    PolicySet, Request, RestrictedExpression, Schema, ValidationMode, Validator,
};

use crate::application::desktop_policy::{
    AppDesktopPolicyEvaluator, DesktopAction, DesktopDecision, DesktopFacts,
};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

/// The strictly validated bundle. Build it once and inject it.
pub struct CedarAppDesktopPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

impl CedarAppDesktopPolicy {
    /// Load and strictly validate the checked-in schema and policies.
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
            return Err("the app desktop policies do not validate".into());
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }

    fn ask(&self, facts: &DesktopFacts<'_>, action: DesktopAction) -> Option<DesktopDecision> {
        self.ask_of(facts, action, facts)
    }

    fn app(facts: &DesktopFacts<'_>) -> Option<(EntityUid, Entity)> {
        let app = EntityUid::from_type_name_and_id(
            EntityTypeName::from_str("NessaApp::App").ok()?,
            EntityId::new(facts.app),
        );
        let names = |set: &mut dyn Iterator<Item = &'static str>| {
            RestrictedExpression::new_set(
                set.map(|name| RestrictedExpression::new_string(name.into())),
            )
        };
        let (granted, granted_for) = match facts.grants {
            Some(grants) => (
                names(&mut grants.granted().iter().map(|request| request.as_str())),
                grants.digest().to_owned(),
            ),
            None => (names(&mut std::iter::empty()), String::new()),
        };
        let attributes = HashMap::from([
            (
                "asks".to_owned(),
                names(&mut facts.asks.iter().map(|request| request.as_str())),
            ),
            ("granted".to_owned(), granted),
            (
                "grantedFor".to_owned(),
                RestrictedExpression::new_string(granted_for),
            ),
        ]);
        let entity = Entity::new(app.clone(), attributes, HashSet::new()).ok()?;
        Some((app, entity))
    }

    fn ask_of(
        &self,
        facts: &DesktopFacts<'_>,
        action: DesktopAction,
        resource: &DesktopFacts<'_>,
    ) -> Option<DesktopDecision> {
        let (app, entity) = Self::app(facts)?;
        let (target, target_entity) = Self::app(resource)?;
        let entities = if target == app {
            Entities::from_entities([entity], Some(&self.schema)).ok()?
        } else {
            Entities::from_entities([entity, target_entity], Some(&self.schema)).ok()?
        };
        let name = action.as_str();
        let action = EntityUid::from_type_name_and_id(
            EntityTypeName::from_str("NessaApp::Action").ok()?,
            EntityId::new(name),
        );
        let context = Context::from_pairs([(
            "digest".to_owned(),
            RestrictedExpression::new_string(facts.digest.to_owned()),
        )])
        .ok()?;
        let request = Request::new(app, action, target, context, Some(&self.schema)).ok()?;
        let response = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if let Some(error) = response.diagnostics().errors().next() {
            tracing::error!(app = facts.app, asked = name, %error, "an app desktop policy could not be evaluated; refused");
            return None;
        }
        Some(match response.decision() {
            Decision::Allow => DesktopDecision::Allow,
            Decision::Deny => {
                tracing::debug!(
                    app = facts.app,
                    asked = name,
                    "no app desktop policy permits this; refused"
                );
                DesktopDecision::Deny
            }
        })
    }
}

impl AppDesktopPolicyEvaluator for CedarAppDesktopPolicy {
    fn decide(&self, facts: &DesktopFacts<'_>, action: DesktopAction) -> DesktopDecision {
        self.ask(facts, action).unwrap_or(DesktopDecision::Deny)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_policy_without_an_id_is_refused() {
        let unnamed = "permit (principal, action, resource);";
        assert!(CedarAppDesktopPolicy::from_sources(SCHEMA, unnamed).is_err());
    }
}

#[cfg(test)]
#[path = "../../../tests/cedar/app_desktop_table.rs"]
mod table;
