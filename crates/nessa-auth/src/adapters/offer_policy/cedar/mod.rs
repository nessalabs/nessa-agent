//! Cedar answers for share offers.
use crate::application::{
    org_offers::{OfferAction, OfferPolicyEvaluator, OfferPolicyFacts},
    ports::{AccessError, Decision},
};
use cedar_policy::{
    Authorizer, Context, Decision as CedarDecision, Entities, EntityUid, PolicySet, Request,
    Schema, ValidationMode, Validator,
};
use serde_json::json;
use std::sync::LazyLock;

static POLICY: LazyLock<Option<(Schema, PolicySet)>> = LazyLock::new(|| {
    let schema = Schema::from_cedarschema_str(include_str!("schema.cedarschema"))
        .ok()?
        .0;
    let policies: PolicySet = include_str!("policy.cedar").parse().ok()?;
    if policies
        .policies()
        .any(|policy| policy.annotation("id").is_none())
    {
        return None;
    }
    Validator::new(schema.clone())
        .validate(&policies, ValidationMode::Strict)
        .validation_passed()
        .then_some((schema, policies))
});

/// Cedar adapter for the share offer policy port.
pub struct CedarOfferPolicyEvaluator;

impl CedarOfferPolicyEvaluator {
    /// The adapter, when its schema and policies are valid.
    pub fn new() -> Result<Self, AccessError> {
        POLICY
            .as_ref()
            .map(|_| Self)
            .ok_or(AccessError::Unavailable)
    }
}

impl OfferPolicyEvaluator for CedarOfferPolicyEvaluator {
    fn evaluate(&self, facts: &OfferPolicyFacts<'_>) -> Result<Decision, AccessError> {
        let (schema, policies) = POLICY.as_ref().ok_or(AccessError::Unavailable)?;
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
        if answer.diagnostics().errors().next().is_some() {
            return Err(AccessError::Unavailable);
        }
        Ok(match answer.decision() {
            CedarDecision::Allow => Decision::Allow,
            CedarDecision::Deny => Decision::Deny,
        })
    }
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
