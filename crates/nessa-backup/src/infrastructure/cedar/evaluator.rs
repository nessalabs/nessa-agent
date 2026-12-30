use crate::application::{
    InventoryCapturePolicyEvaluator, InventoryDecision, InventoryDenial, InventoryFacts,
    RestoreFacts, RestorePolicyEvaluator,
};
use cedar_policy::{Context, Entity, RestrictedExpression};
use nessa_cedar::{entity_uid, CedarBundle};
use std::collections::{HashMap, HashSet};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

pub struct CedarInventoryPolicy {
    bundle: CedarBundle,
}

struct Unavailable(String);

impl Unavailable {
    fn at(step: &str, error: impl std::fmt::Display) -> Self {
        Self(format!("{step}: {error}"))
    }
}

impl CedarInventoryPolicy {
    pub fn new() -> Result<Self, String> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    pub fn from_sources(schema: &str, policies: &str) -> Result<Self, String> {
        let bundle = CedarBundle::from_json_schema(schema, policies)
            .map_err(|error| format!("the inventory policy bundle failed: {error}"))?;
        Ok(Self { bundle })
    }

    fn decide(
        &self,
        kind: &str,
        cause: &str,
        action: &str,
        resource_type: &str,
        resource_id: &str,
    ) -> Result<InventoryDecision, Unavailable> {
        let principal = Entity::new(
            entity_uid("NessaBackup::Principal", kind)
                .map_err(|error| Unavailable::at("an entity type", error))?,
            HashMap::from([(
                "kind".to_owned(),
                RestrictedExpression::new_string(kind.to_owned()),
            )]),
            HashSet::new(),
        )
        .map_err(|error| Unavailable::at("the principal", error))?;
        let resource = Entity::new_no_attrs(
            entity_uid(resource_type, resource_id)
                .map_err(|error| Unavailable::at("an entity type", error))?,
            HashSet::new(),
        );
        let context = Context::from_pairs([(
            "cause".to_owned(),
            RestrictedExpression::new_string(cause.to_owned()),
        )])
        .map_err(|error| Unavailable::at("the context", error))?;
        let action_uid = entity_uid("NessaBackup::Action", action)
            .map_err(|error| Unavailable::at("an entity type", error))?;
        let request = self
            .bundle
            .request(principal.uid(), action_uid, resource.uid(), context)
            .map_err(|error| Unavailable::at("the request", error))?;
        let entities = self
            .bundle
            .entities([principal, resource])
            .map_err(|error| Unavailable::at("the entities", error))?;
        let outcome = self
            .bundle
            .evaluate(&request, &entities)
            .map_err(|error| Unavailable::at("evaluation", error))?;
        Ok(if outcome.allowed {
            InventoryDecision::Allow {
                policies: outcome.reasons,
            }
        } else if outcome.reasons.is_empty() {
            InventoryDecision::Deny(InventoryDenial::NotPermitted)
        } else {
            InventoryDecision::Deny(InventoryDenial::Forbidden {
                policies: outcome.reasons,
            })
        })
    }
}

impl InventoryCapturePolicyEvaluator for CedarInventoryPolicy {
    fn evaluate(&self, facts: &InventoryFacts<'_>) -> InventoryDecision {
        self.decide(
            facts.kind,
            facts.cause.as_str(),
            facts.action.as_str(),
            "NessaBackup::Inventory",
            "inventory",
        )
        .unwrap_or_else(|Unavailable(error)| {
            tracing::error!(
                %error,
                kind = facts.kind,
                cause = facts.cause.as_str(),
                action = facts.action.as_str(),
                "the inventory policy could not decide; the write is refused"
            );
            InventoryDecision::Deny(InventoryDenial::Unavailable)
        })
    }
}

impl RestorePolicyEvaluator for CedarInventoryPolicy {
    fn evaluate(&self, facts: &RestoreFacts<'_>) -> InventoryDecision {
        self.decide(
            facts.kind,
            facts.cause.as_str(),
            facts.action.as_str(),
            "NessaBackup::Restore",
            "restore",
        )
        .unwrap_or_else(|Unavailable(error)| {
            tracing::error!(
                %error,
                kind = facts.kind,
                cause = facts.cause.as_str(),
                action = facts.action.as_str(),
                "the restore policy could not decide; the restore is refused"
            );
            InventoryDecision::Deny(InventoryDenial::Unavailable)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unnamed_policy_is_refused() {
        let policies = r#"
            permit (
                principal is NessaBackup::Principal,
                action == NessaBackup::Action::"deletion.inventory.capture",
                resource is NessaBackup::Inventory
            );
        "#;
        match CedarInventoryPolicy::from_sources(SCHEMA, policies) {
            Err(error) => assert!(error.contains("@id"), "{error}"),
            Ok(_) => panic!("an unnamed policy was accepted"),
        }
    }
}
