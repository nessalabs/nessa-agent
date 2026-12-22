use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid,
    PolicySet, Request, RestrictedExpression, Schema, ValidationMode, Validator,
};

use nessa_apps_core::shipped::{is_shipped, ShippedVersion, SHIPPED};

use crate::application::version_policy::{
    AppVersionPolicyEvaluator, VersionAction, VersionDecision, VersionFacts,
};

const SCHEMA: &str = include_str!("versions.schema.json");
const POLICIES: &str = include_str!("versions.cedar");

pub struct CedarAppVersionPolicy {
    shipped: &'static [ShippedVersion<&'static str>],
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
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
            return Err("the app version policies do not validate".into());
        }
        Ok(Self {
            shipped,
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

    fn strings<'a>(values: impl Iterator<Item = &'a str>) -> RestrictedExpression {
        RestrictedExpression::new_set(
            values.map(|value| RestrictedExpression::new_string(value.to_owned())),
        )
    }

    fn ask(&self, facts: &VersionFacts<'_>, action: VersionAction) -> Option<VersionDecision> {
        let team = Self::uid("NessaAppVersion::Team", "team")?;
        let version = Self::uid("NessaAppVersion::Version", facts.digest)?;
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
        let entities =
            Entities::from_entities([team_entity, version_entity], Some(&self.schema)).ok()?;
        let name = action.as_str();
        let action = Self::uid("NessaAppVersion::Action", name)?;
        let request =
            Request::new(team, action, version, Context::empty(), Some(&self.schema)).ok()?;
        let response = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if let Some(error) = response.diagnostics().errors().next() {
            tracing::error!(app = facts.app.as_str(), asked = name, %error, "an app version policy could not be evaluated; refused");
            return None;
        }
        Some(match response.decision() {
            Decision::Allow => VersionDecision::Allow,
            Decision::Deny => {
                let reasons: Vec<String> = response
                    .diagnostics()
                    .reason()
                    .filter_map(|id| self.policies.policy(id))
                    .filter_map(|policy| policy.annotation("id").map(str::to_owned))
                    .collect();
                tracing::debug!(
                    app = facts.app.as_str(),
                    asked = name,
                    ?reasons,
                    "no app version policy permits this; refused"
                );
                VersionDecision::Deny
            }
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
