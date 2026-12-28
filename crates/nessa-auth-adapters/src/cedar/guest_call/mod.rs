use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use nessa_auth::application::ports::AccessError;
use nessa_auth::{application::session::GuestCallFacts, application::session::GuestCallPolicy};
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
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, AccessError> {
        let schema = Schema::from_json_str(schema).map_err(|_| AccessError::Unavailable)?;
        let parsed = PolicySet::from_str(policies).map_err(|_| AccessError::Unavailable)?;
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
                    "attrs": {"name": facts.method, "guest": facts.guest_method},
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
        let errors = response
            .diagnostics()
            .errors()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        if !errors.is_empty() {
            tracing::error!(method = facts.method, ?errors, "guest call policy failed");
            return Err(AccessError::Unavailable);
        }
        let policies = response
            .diagnostics()
            .reason()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let admitted = response.decision() == Decision::Allow;
        if admitted {
            tracing::debug!(method = facts.method, ?policies, "guest call allowed");
        } else if policies.is_empty() {
            tracing::info!(
                method = facts.method,
                "guest call denied: no policy allows it"
            );
        } else {
            tracing::info!(method = facts.method, ?policies, "guest call denied");
        }
        Ok(admitted)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
