use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use nessa_auth::application::ports::AccessError;
use nessa_auth::{application::org_link::LinkUseFacts, application::org_link::LinkUsePolicy};
use std::str::FromStr;

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

pub struct CedarLinkUsePolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

impl CedarLinkUsePolicy {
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
            tracing::warn!(?validation, "the link use policy did not validate");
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

impl LinkUsePolicy for CedarLinkUsePolicy {
    fn admits(&self, facts: &LinkUseFacts<'_>) -> Result<bool, AccessError> {
        let caller = facts.caller.as_str();
        let linked_by = facts.linked_by.as_str();
        let mut people = vec![caller];
        if linked_by != caller {
            people.push(linked_by);
        }
        let mut entities = people
            .into_iter()
            .map(|id| {
                serde_json::json!({
                    "uid": {"type": "NessaLink::Person", "id": id},
                    "attrs": {},
                    "parents": []
                })
            })
            .collect::<Vec<_>>();
        entities.push(serde_json::json!({
            "uid": {"type": "NessaLink::Link", "id": "link"},
            "attrs": {"linkedBy": {"__entity": {"type": "NessaLink::Person", "id": linked_by}}},
            "parents": []
        }));
        let entities =
            Entities::from_json_value(serde_json::Value::Array(entities), Some(&self.schema))
                .map_err(|_| AccessError::Unavailable)?;
        let action = uid("NessaLink::Action", "use")?;
        let context =
            Context::from_json_value(serde_json::json!({}), Some((&self.schema, &action)))
                .map_err(|_| AccessError::Unavailable)?;
        let request = Request::new(
            uid("NessaLink::Person", caller)?,
            action,
            uid("NessaLink::Link", "link")?,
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
            tracing::error!(?errors, "link use policy failed");
            return Err(AccessError::Unavailable);
        }
        let policies = response
            .diagnostics()
            .reason()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let admitted = response.decision() == Decision::Allow;
        if admitted {
            tracing::debug!(?policies, "link use allowed");
        } else if policies.is_empty() {
            tracing::info!(caller, "link use denied: no policy allows it");
        } else {
            tracing::info!(caller, ?policies, "link use denied");
        }
        Ok(admitted)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
