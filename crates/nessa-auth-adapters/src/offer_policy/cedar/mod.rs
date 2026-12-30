use cedar_policy::{Context, Entities, EntityUid};
use nessa_auth::application::{
    org_offers::{OfferAction, OfferPolicyEvaluator, OfferPolicyFacts},
    ports::{AccessError, Decision},
};
use nessa_cedar::CedarBundle;
use serde_json::json;

const SCHEMA: &str = include_str!("schema.cedarschema");
const POLICIES: &str = include_str!("policy.cedar");

pub struct CedarOfferPolicyEvaluator {
    bundle: CedarBundle,
}

impl CedarOfferPolicyEvaluator {
    pub fn new() -> Result<Self, AccessError> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, AccessError> {
        let bundle = CedarBundle::from_cedar_schema(schema, policies)
            .map_err(|_| AccessError::Unavailable)?;
        Ok(Self { bundle })
    }
}

impl OfferPolicyEvaluator for CedarOfferPolicyEvaluator {
    fn evaluate(&self, facts: &OfferPolicyFacts<'_>) -> Result<Decision, AccessError> {
        let action = match facts.action {
            OfferAction::Offer => "offer",
            OfferAction::Withdraw => "withdraw",
            OfferAction::Reach => "reach",
        };
        let context = json!({
            "person": facts.person.as_str(),
            "groups": facts.groups.iter().map(|group| group.as_str()).collect::<Vec<_>>(),
            "registration_owner": facts.registration_owner.map_or("", |owner| owner.as_str()),
            "offer_from": facts.offer_from.map_or("", |from| from.as_str()),
            "subject_kind": facts.subject.map_or("", |subject| subject.kind()),
            "subject_id": facts.subject.map_or("", |subject| subject.id()),
        });
        let entity = |text: &str| -> Result<EntityUid, AccessError> {
            text.parse().map_err(|_| AccessError::Unavailable)
        };
        let request = self
            .bundle
            .request(
                entity("OfferPerson::\"caller\"")?,
                entity(&format!("Action::\"{action}\""))?,
                entity("ShareOffer::\"asked\"")?,
                Context::from_json_value(context, None).map_err(|_| AccessError::Unavailable)?,
            )
            .map_err(|_| AccessError::Unavailable)?;
        let outcome = self
            .bundle
            .evaluate(&request, &Entities::empty())
            .map_err(|error| {
                tracing::error!(action, %error, "an offer policy could not be evaluated; refused");
                AccessError::Unavailable
            })?;
        let deciding = &outcome.reasons;
        Ok(if outcome.allowed {
            tracing::debug!(action, policies = ?deciding, "offer policy permits");
            Decision::Allow
        } else if deciding.is_empty() {
            tracing::info!(action, "no offer policy permits this; refused");
            Decision::Deny
        } else {
            tracing::info!(action, policies = ?deciding, "offer policies forbid this; refused");
            Decision::Deny
        })
    }
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
