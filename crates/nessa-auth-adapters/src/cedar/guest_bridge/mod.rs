use nessa_auth::application::org_link::{LinkUseFacts, LinkUsePolicy};
use nessa_auth::application::ports::AccessError;
use nessa_cedar::{entity_uid, CedarBundle};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

pub struct CedarLinkUsePolicy {
    bundle: CedarBundle,
}

impl CedarLinkUsePolicy {
    pub fn new() -> Result<Self, AccessError> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, AccessError> {
        let bundle = CedarBundle::from_json_schema(schema, policies).map_err(|error| {
            tracing::warn!(%error, "the link use policy did not validate");
            AccessError::Unavailable
        })?;
        Ok(Self { bundle })
    }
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
        let entities = self
            .bundle
            .entities_from_json(serde_json::Value::Array(entities))
            .map_err(|_| AccessError::Unavailable)?;
        let action =
            entity_uid("NessaLink::Action", "use").map_err(|_| AccessError::Unavailable)?;
        let context = self
            .bundle
            .context_from_json(serde_json::json!({}), &action)
            .map_err(|_| AccessError::Unavailable)?;
        let request = self
            .bundle
            .request(
                entity_uid("NessaLink::Person", caller).map_err(|_| AccessError::Unavailable)?,
                action,
                entity_uid("NessaLink::Link", "link").map_err(|_| AccessError::Unavailable)?,
                context,
            )
            .map_err(|_| AccessError::Unavailable)?;
        let outcome = self.bundle.evaluate(&request, &entities).map_err(|error| {
            tracing::error!(%error, "link use policy failed");
            AccessError::Unavailable
        })?;
        let policies = &outcome.reasons;
        if outcome.allowed {
            tracing::debug!(?policies, "link use allowed");
        } else if policies.is_empty() {
            tracing::info!(caller, "link use denied: no policy allows it");
        } else {
            tracing::info!(caller, ?policies, "link use denied");
        }
        Ok(outcome.allowed)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
