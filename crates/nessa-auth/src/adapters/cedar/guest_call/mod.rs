use crate::application::ports::AccessError;
use crate::application::session::{GuestCallFacts, GuestCallPolicy};
use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use std::str::FromStr;

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

pub struct CedarGuestCallPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

impl CedarGuestCallPolicy {
    pub fn new() -> Result<Self, AccessError> {
        let schema = Schema::from_json_str(SCHEMA).map_err(|_| AccessError::Unavailable)?;
        let parsed = PolicySet::from_str(POLICIES).map_err(|_| AccessError::Unavailable)?;
        let mut policies = PolicySet::new();
        for policy in parsed.policies() {
            let id = policy
                .annotation("id")
                .filter(|id| !id.is_empty())
                .ok_or(AccessError::Unavailable)?;
            policies
                .add(policy.new_id(PolicyId::new(id)))
                .map_err(|_| AccessError::Unavailable)?;
        }
        let validation = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            tracing::warn!(?validation, "the guest call policy did not validate");
            return Err(AccessError::Unavailable);
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }
}

fn uid(kind: &str, id: &str) -> Result<EntityUid, AccessError> {
    let kind = EntityTypeName::from_str(kind).map_err(|_| AccessError::Unavailable)?;
    Ok(EntityUid::from_type_name_and_id(kind, EntityId::new(id)))
}

impl GuestCallPolicy for CedarGuestCallPolicy {
    fn admits(&self, facts: &GuestCallFacts<'_>) -> Result<bool, AccessError> {
        let entities = Entities::from_json_value(
            serde_json::json!([
                {
                    "uid": {"type": "NessaGuest::Guest", "id": facts.guest},
                    "attrs": {"active": facts.active},
                    "parents": []
                },
                {
                    "uid": {"type": "NessaGuest::Method", "id": facts.method},
                    "attrs": {"name": facts.method},
                    "parents": []
                }
            ]),
            Some(&self.schema),
        )
        .map_err(|_| AccessError::Unavailable)?;
        let action = uid("NessaGuest::Action", "call")?;
        let context =
            Context::from_json_value(serde_json::json!({}), Some((&self.schema, &action)))
                .map_err(|_| AccessError::Unavailable)?;
        let request = Request::new(
            uid("NessaGuest::Guest", facts.guest)?,
            action,
            uid("NessaGuest::Method", facts.method)?,
            context,
            Some(&self.schema),
        )
        .map_err(|_| AccessError::Unavailable)?;
        let response = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if response.diagnostics().errors().next().is_some() {
            return Err(AccessError::Unavailable);
        }
        Ok(response.decision() == Decision::Allow)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
