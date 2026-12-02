//! The Cedar adapter behind [`TransferPolicyEvaluator`]: its schema and
//! policies are checked in beside it and validated strictly when it is built.
use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityUid, PolicySet, Request, Schema, ValidationMode,
    Validator,
};
use serde_json::json;

use crate::installed_apps::transfer::{
    TransferAnswer, TransferOwner, TransferPolicyEvaluator, TransferPolicyUnavailable,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTransferPolicies;

pub struct CedarTransferPolicyEvaluator {
    schema: Schema,
    policies: PolicySet,
}

impl CedarTransferPolicyEvaluator {
    pub fn new() -> Result<Self, InvalidTransferPolicies> {
        let (schema, _) = Schema::from_cedarschema_str(include_str!("schema.cedarschema"))
            .map_err(|_| InvalidTransferPolicies)?;
        let policies: PolicySet = include_str!("policies.cedar")
            .parse()
            .map_err(|_| InvalidTransferPolicies)?;
        if policies
            .policies()
            .any(|policy| policy.annotation("id").is_none_or(str::is_empty))
        {
            return Err(InvalidTransferPolicies);
        }
        if !Validator::new(schema.clone())
            .validate(&policies, ValidationMode::Strict)
            .validation_passed()
        {
            return Err(InvalidTransferPolicies);
        }
        Ok(Self { schema, policies })
    }
}

fn uid(value: &str) -> Result<EntityUid, TransferPolicyUnavailable> {
    value.parse().map_err(|_| TransferPolicyUnavailable)
}

impl TransferPolicyEvaluator for CedarTransferPolicyEvaluator {
    fn may_use(
        &self,
        caller: &TransferOwner,
        owner: &TransferOwner,
    ) -> Result<TransferAnswer, TransferPolicyUnavailable> {
        let context = json!({
            "callerOrganization": caller.organization_id,
            "callerPrincipal": caller.principal_id,
            "ownerOrganization": owner.organization_id,
            "ownerPrincipal": owner.principal_id,
        });
        let request = Request::new(
            uid("Principal::\"caller\"")?,
            uid("Action::\"use\"")?,
            uid("Transfer::\"held\"")?,
            Context::from_json_value(context, None).map_err(|_| TransferPolicyUnavailable)?,
            Some(&self.schema),
        )
        .map_err(|_| TransferPolicyUnavailable)?;
        let answer = Authorizer::new().is_authorized(&request, &self.policies, &Entities::empty());
        if answer.diagnostics().errors().next().is_some() {
            return Err(TransferPolicyUnavailable);
        }
        let mut policy_ids: Vec<Box<str>> = answer
            .diagnostics()
            .reason()
            .map(|id| {
                self.policies
                    .annotation(id, "id")
                    .map_or_else(|| id.to_string(), str::to_owned)
                    .into_boxed_str()
            })
            .collect();
        policy_ids.sort_unstable();
        let policy_ids = policy_ids.into_boxed_slice();
        Ok(match answer.decision() {
            Decision::Allow => TransferAnswer::Permit { policy_ids },
            Decision::Deny => TransferAnswer::Deny { policy_ids },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn party(organization: &str, principal: &str) -> TransferOwner {
        TransferOwner {
            organization_id: organization.into(),
            principal_id: principal.into(),
        }
    }

    fn decide(caller: &TransferOwner, owner: &TransferOwner) -> TransferAnswer {
        CedarTransferPolicyEvaluator::new()
            .unwrap()
            .may_use(caller, owner)
            .unwrap()
    }

    #[test]
    fn the_owner_uses_a_transfer_and_the_permit_names_its_rule() {
        assert_eq!(
            decide(&party("org", "a"), &party("org", "a")),
            TransferAnswer::Permit {
                policy_ids: Box::new(["apps.transfer.owner".into()])
            }
        );
    }

    #[test]
    fn another_principal_or_the_same_principal_in_another_organization_is_refused() {
        for caller in [party("org", "b"), party("other", "a"), party("other", "b")] {
            assert_eq!(
                decide(&caller, &party("org", "a")),
                TransferAnswer::Deny {
                    policy_ids: Box::new([])
                },
                "{caller:?} falls to default deny",
            );
        }
    }
}
