//! Cedar answers for share offers.
use cedar_policy::{
    Authorizer, Context, Decision as CedarDecision, Entities, EntityUid, PolicySet, Request,
    Schema, ValidationMode, Validator,
};
use nessa_auth::application::{
    org_offers::{OfferAction, OfferPolicyEvaluator, OfferPolicyFacts},
    ports::{AccessError, Decision},
};
use serde_json::json;

const SCHEMA: &str = include_str!("schema.cedarschema");
const POLICIES: &str = include_str!("policy.cedar");

/// Cedar adapter for the share offer policy port.
pub struct CedarOfferPolicyEvaluator {
    schema: Schema,
    policies: PolicySet,
}

impl CedarOfferPolicyEvaluator {
    /// The adapter, when its schema and policies are valid.
    pub fn new() -> Result<Self, AccessError> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, AccessError> {
        let schema = Schema::from_cedarschema_str(schema)
            .map_err(|_| AccessError::Unavailable)?
            .0;
        let policies: PolicySet = policies.parse().map_err(|_| AccessError::Unavailable)?;
        if policies
            .policies()
            .any(|policy| policy.annotation("id").is_none())
        {
            return Err(AccessError::Unavailable);
        }
        if !Validator::new(schema.clone())
            .validate(&policies, ValidationMode::Strict)
            .validation_passed()
        {
            return Err(AccessError::Unavailable);
        }
        Ok(Self { schema, policies })
    }
}

impl OfferPolicyEvaluator for CedarOfferPolicyEvaluator {
    fn evaluate(&self, facts: &OfferPolicyFacts<'_>) -> Result<Decision, AccessError> {
        let (schema, policies) = (&self.schema, &self.policies);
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
        let request = Request::new(
            entity("OfferPerson::\"caller\"")?,
            entity(&format!("Action::\"{action}\""))?,
            entity("ShareOffer::\"asked\"")?,
            Context::from_json_value(context, None).map_err(|_| AccessError::Unavailable)?,
            Some(schema),
        )
        .map_err(|_| AccessError::Unavailable)?;
        let answer = Authorizer::new().is_authorized(&request, policies, &Entities::empty());
        if let Some(error) = answer.diagnostics().errors().next() {
            tracing::error!(action, %error, "an offer policy could not be evaluated; refused");
            return Err(AccessError::Unavailable);
        }
        let deciding: Vec<&str> = answer
            .diagnostics()
            .reason()
            .filter_map(|id| policies.annotation(id, "id"))
            .collect();
        Ok(match answer.decision() {
            CedarDecision::Allow => {
                tracing::debug!(action, policies = ?deciding, "offer policy permits");
                Decision::Allow
            }
            CedarDecision::Deny if deciding.is_empty() => {
                tracing::info!(action, "no offer policy permits this; refused");
                Decision::Deny
            }
            CedarDecision::Deny => {
                tracing::info!(action, policies = ?deciding, "offer policies forbid this; refused");
                Decision::Deny
            }
        })
    }
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
