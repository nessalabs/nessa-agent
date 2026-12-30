use crate::application::{OwnerPhoneDecision, OwnerPhonePolicyEvaluator, OwnerPhonePolicyFacts};
use cedar_policy::Context;
use nessa_auth_ports::application::ports::AccessError;
use nessa_cedar::{entity_uid, CedarBundle};
use sha2::{Digest, Sha256};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

pub struct CedarOwnerPhonePolicyEvaluator {
    bundle: CedarBundle,
}
impl CedarOwnerPhonePolicyEvaluator {
    pub fn receiver_profile_digest(auth_profile: &str, conversation_sources: &[&str]) -> String {
        let mut digest = Sha256::new();
        digest.update(b"nessa.receiver-policy.owner-phone.v1\0");
        for source in [auth_profile, SCHEMA, POLICIES]
            .into_iter()
            .chain(conversation_sources.iter().copied())
        {
            digest.update((source.len() as u64).to_be_bytes());
            digest.update(source.as_bytes());
        }
        format!("{:x}", digest.finalize())
    }
    pub fn new() -> Result<Self, AccessError> {
        Self::from_sources(SCHEMA, POLICIES)
    }
    fn from_sources(schema: &str, policies: &str) -> Result<Self, AccessError> {
        let bundle = CedarBundle::from_json_schema(schema, policies)
            .map_err(|_| AccessError::Unavailable)?;
        Ok(Self { bundle })
    }
}
impl OwnerPhonePolicyEvaluator for CedarOwnerPhonePolicyEvaluator {
    fn evaluate(
        &self,
        facts: OwnerPhonePolicyFacts<'_>,
    ) -> Result<OwnerPhoneDecision, AccessError> {
        self.decide(
            phone(&facts),
            facts.gateway.id().as_str(),
            facts.gateway.organization_id().as_str(),
        )
    }
}

fn phone(facts: &OwnerPhonePolicyFacts<'_>) -> serde_json::Value {
    let context = facts.context;
    let purpose = facts.purpose;
    let receiver = facts.receiver;
    serde_json::json!({
        "owner":context.principal_id().as_str(), "organization":context.organization_id().as_str(),
        "membership":context.membership_id().as_str(), "audience":context.audience_id().as_str(),
        "credential":context.credential_id().as_str(),
        "purposeOwner":purpose.owner().as_str(), "purposeOrganization":purpose.organization().as_str(),
        "purposeMembership":purpose.membership().as_str(), "purposeAudience":purpose.audience().as_str(),
        "purposeCredential":purpose.credential().as_str(), "purposeReceiver":purpose.receiver().as_str(),
        "pairedEpoch":purpose.paired_epoch().to_string(),
        "receiverId":receiver.receiver_id, "receiverOwner":receiver.owner_id.as_str(),
        "receiverOrganization":receiver.organization_id.as_str(), "receiverCredential":receiver.credential_id.as_str(),
        "receiverActive":receiver.active, "receiverEpoch":receiver.access_epoch.to_string()
    })
}

impl CedarOwnerPhonePolicyEvaluator {
    fn decide(
        &self,
        phone: serde_json::Value,
        gateway: &str,
        organization: &str,
    ) -> Result<OwnerPhoneDecision, AccessError> {
        let credential = phone["credential"]
            .as_str()
            .ok_or(AccessError::Unavailable)?
            .to_owned();
        let principal =
            entity_uid("NessaPhone::Phone", &credential).map_err(|_| AccessError::Unavailable)?;
        let scope =
            entity_uid("NessaPhone::Scope", gateway).map_err(|_| AccessError::Unavailable)?;
        let entities = self
            .bundle
            .entities_from_json(serde_json::json!([
                {"uid": {"type": "NessaPhone::Phone", "id": credential}, "attrs": phone, "parents": []},
                {"uid": {"type": "NessaPhone::Scope", "id": gateway},
                 "attrs": {"gatewayId": gateway, "organization": organization}, "parents": []}
            ]))
            .map_err(|_| AccessError::Unavailable)?;
        let action =
            entity_uid("NessaPhone::Action", "phone.act").map_err(|_| AccessError::Unavailable)?;
        let request = self
            .bundle
            .request(principal, action, scope, Context::empty())
            .map_err(|_| AccessError::Unavailable)?;
        let outcome = self
            .bundle
            .evaluate(&request, &entities)
            .map_err(|_| AccessError::Unavailable)?;
        Ok(if outcome.allowed {
            OwnerPhoneDecision::Allow {
                rules: outcome.reasons,
            }
        } else {
            OwnerPhoneDecision::Deny {
                rules: outcome.reasons,
            }
        })
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../../tests/conversation/owner_phone_policy.rs"]
mod tests;

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../../tests/conversation/published_methods.rs"]
mod published_methods;

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../../tests/conversation/owner_phone_table.rs"]
mod table;
