use std::collections::{HashMap, HashSet};

use cedar_policy::{Context, Entity, RestrictedExpression};
use nessa_apps_core::shipped::{is_shipped, ShippedVersion, SHIPPED};
use nessa_cedar::{entity_uid, CedarBundle};

use crate::application::version_policy::{
    AppVersionPolicyEvaluator, VersionAction, VersionDecision, VersionFacts,
};

const SCHEMA: &str = include_str!("versions.schema.json");
const POLICIES: &str = include_str!("versions.cedar");

pub struct CedarAppVersionPolicy {
    shipped: &'static [ShippedVersion<&'static str>],
    bundle: CedarBundle,
}

impl CedarAppVersionPolicy {
    pub fn new() -> Result<Self, String> {
        Self::from_sources(SCHEMA, POLICIES, SHIPPED)
    }

    fn from_sources(
        schema: &str,
        policies: &str,
        shipped: &'static [ShippedVersion<&'static str>],
    ) -> Result<Self, String> {
        let bundle =
            CedarBundle::from_json_schema(schema, policies).map_err(|error| error.to_string())?;
        Ok(Self { shipped, bundle })
    }

    fn strings<'a>(values: impl Iterator<Item = &'a str>) -> RestrictedExpression {
        RestrictedExpression::new_set(
            values.map(|value| RestrictedExpression::new_string(value.to_owned())),
        )
    }

    fn ask(&self, facts: &VersionFacts<'_>, action: VersionAction) -> Option<VersionDecision> {
        let team = entity_uid("NessaAppVersion::Team", "team").ok()?;
        let version = entity_uid("NessaAppVersion::Version", facts.digest).ok()?;
        let approved = facts
            .team
            .approved()
            .map(|(app, digest)| {
                RestrictedExpression::new_record([
                    (
                        "app".to_owned(),
                        RestrictedExpression::new_string(app.as_str().to_owned()),
                    ),
                    (
                        "digest".to_owned(),
                        RestrictedExpression::new_string(digest.to_owned()),
                    ),
                ])
                .ok()
            })
            .collect::<Option<Vec<_>>>()?;
        let team_entity = Entity::new(
            team.clone(),
            HashMap::from([
                (
                    "blockedSources".to_owned(),
                    Self::strings(facts.team.blocked().map(|source| source.as_str())),
                ),
                (
                    "approved".to_owned(),
                    RestrictedExpression::new_set(approved),
                ),
            ]),
            HashSet::new(),
        )
        .ok()?;
        let version_entity = Entity::new(
            version.clone(),
            HashMap::from([
                (
                    "app".to_owned(),
                    RestrictedExpression::new_string(facts.app.as_str().to_owned()),
                ),
                (
                    "digest".to_owned(),
                    RestrictedExpression::new_string(facts.digest.to_owned()),
                ),
                (
                    "sourceDomains".to_owned(),
                    Self::strings(facts.source.into_iter().flat_map(|source| source.domains())),
                ),
                (
                    "shipped".to_owned(),
                    RestrictedExpression::new_bool(is_shipped(
                        self.shipped,
                        &facts.app.as_str(),
                        &facts.digest,
                    )),
                ),
            ]),
            HashSet::new(),
        )
        .ok()?;
        let entities = self.bundle.entities([team_entity, version_entity]).ok()?;
        let name = action.as_str();
        let action = entity_uid("NessaAppVersion::Action", name).ok()?;
        let request = self
            .bundle
            .request(team, action, version, Context::empty())
            .ok()?;
        let outcome = match self.bundle.evaluate(&request, &entities) {
            Ok(outcome) => outcome,
            Err(error) => {
                tracing::error!(app = facts.app.as_str(), asked = name, %error, "an app version policy could not be evaluated; refused");
                return None;
            }
        };
        Some(if outcome.allowed {
            VersionDecision::Allow
        } else {
            let reasons = outcome.reasons;
            tracing::debug!(
                app = facts.app.as_str(),
                asked = name,
                ?reasons,
                "no app version policy permits this; refused"
            );
            VersionDecision::Deny
        })
    }
}

impl AppVersionPolicyEvaluator for CedarAppVersionPolicy {
    fn decide(&self, facts: &VersionFacts<'_>, action: VersionAction) -> VersionDecision {
        self.ask(facts, action).unwrap_or(VersionDecision::Deny)
    }
}

#[cfg(test)]
#[path = "../../../tests/cedar/app_version_table.rs"]
mod table;
