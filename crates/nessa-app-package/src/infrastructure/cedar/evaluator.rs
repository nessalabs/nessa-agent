use std::collections::{HashMap, HashSet};

use cedar_policy::{Context, Entity, EntityUid, RestrictedExpression};
use nessa_cedar::{entity_uid, CedarBundle};

use crate::application::desktop_policy::{
    AppDesktopPolicyEvaluator, DesktopAction, DesktopDecision, DesktopFacts,
};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

pub struct CedarAppDesktopPolicy {
    bundle: CedarBundle,
}

impl CedarAppDesktopPolicy {
    pub fn new() -> Result<Self, String> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, String> {
        let bundle =
            CedarBundle::from_json_schema(schema, policies).map_err(|error| error.to_string())?;
        Ok(Self { bundle })
    }

    fn ask(&self, facts: &DesktopFacts<'_>, action: DesktopAction) -> Option<DesktopDecision> {
        let (app, entity) = Self::app(facts)?;
        self.authorize(facts, action, app.clone(), app, [entity])
    }

    fn app(facts: &DesktopFacts<'_>) -> Option<(EntityUid, Entity)> {
        let app = entity_uid("NessaApp::App", facts.app).ok()?;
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

    fn authorize<const N: usize>(
        &self,
        facts: &DesktopFacts<'_>,
        action: DesktopAction,
        app: EntityUid,
        target: EntityUid,
        entities: [Entity; N],
    ) -> Option<DesktopDecision> {
        let entities = self.bundle.entities(entities).ok()?;
        let name = action.as_str();
        let action = entity_uid("NessaApp::Action", name).ok()?;
        let context = Context::from_pairs([(
            "digest".to_owned(),
            RestrictedExpression::new_string(facts.digest.to_owned()),
        )])
        .ok()?;
        let request = self.bundle.request(app, action, target, context).ok()?;
        let outcome = match self.bundle.evaluate(&request, &entities) {
            Ok(outcome) => outcome,
            Err(error) => {
                tracing::error!(app = facts.app, asked = name, %error, "an app desktop policy could not be evaluated; refused");
                return None;
            }
        };
        Some(if outcome.allowed {
            DesktopDecision::Allow
        } else {
            tracing::debug!(
                app = facts.app,
                asked = name,
                "no app desktop policy permits this; refused"
            );
            DesktopDecision::Deny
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
