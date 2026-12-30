use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{GuestCallFacts, GuestCallPolicy};
use nessa_cedar::{entity_uid, CedarBundle};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

pub struct CedarGuestCallPolicy {
    bundle: CedarBundle,
}

impl CedarGuestCallPolicy {
    pub fn new() -> Result<Self, AccessError> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, AccessError> {
        let bundle = CedarBundle::from_json_schema(schema, policies).map_err(|error| {
            tracing::warn!(%error, "the guest call policy did not validate");
            AccessError::Unavailable
        })?;
        Ok(Self { bundle })
    }
}

impl GuestCallPolicy for CedarGuestCallPolicy {
    fn admits(&self, facts: &GuestCallFacts<'_>) -> Result<bool, AccessError> {
        let entities = self
            .bundle
            .entities_from_json(serde_json::json!([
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
            ]))
            .map_err(|_| AccessError::Unavailable)?;
        let action =
            entity_uid("NessaGuest::Action", "call").map_err(|_| AccessError::Unavailable)?;
        let context = self
            .bundle
            .context_from_json(serde_json::json!({}), &action)
            .map_err(|_| AccessError::Unavailable)?;
        let request = self
            .bundle
            .request(
                entity_uid("NessaGuest::Guest", facts.guest)
                    .map_err(|_| AccessError::Unavailable)?,
                action,
                entity_uid("NessaGuest::Method", facts.method)
                    .map_err(|_| AccessError::Unavailable)?,
                context,
            )
            .map_err(|_| AccessError::Unavailable)?;
        let outcome = self.bundle.evaluate(&request, &entities).map_err(|error| {
            tracing::error!(method = facts.method, %error, "guest call policy failed");
            AccessError::Unavailable
        })?;
        let policies = &outcome.reasons;
        if outcome.allowed {
            tracing::debug!(method = facts.method, ?policies, "guest call allowed");
        } else if policies.is_empty() {
            tracing::info!(
                method = facts.method,
                "guest call denied: no policy allows it"
            );
        } else {
            tracing::info!(method = facts.method, ?policies, "guest call denied");
        }
        Ok(outcome.allowed)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
