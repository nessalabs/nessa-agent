use std::str::FromStr;

use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use nessa_auth::domain::MembershipRole;
use serde_json::json;

use crate::enterprise::{
    InviteListDecision, InviteListFacts, InviteListPolicyEvaluator, InviteListPolicyUnavailable,
};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");
const PERSON: &str = "NessaEnterpriseLocal::Person";
const ENTERPRISE: &str = "NessaEnterpriseLocal::Enterprise";
const ACTION: &str = "NessaEnterpriseLocal::Action";

pub(crate) struct CedarInviteListPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

fn uid(kind: &str, id: &str) -> Result<EntityUid, InviteListPolicyUnavailable> {
    let kind = EntityTypeName::from_str(kind).map_err(|_| InviteListPolicyUnavailable)?;
    Ok(EntityUid::from_type_name_and_id(kind, EntityId::new(id)))
}

fn role_name(role: MembershipRole) -> &'static str {
    match role {
        MembershipRole::Admin => "admin",
        MembershipRole::Member => "member",
    }
}

impl CedarInviteListPolicy {
    pub(crate) fn new() -> Result<Self, InviteListPolicyUnavailable> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, InviteListPolicyUnavailable> {
        let schema = Schema::from_json_str(schema).map_err(|_| InviteListPolicyUnavailable)?;
        let parsed = PolicySet::from_str(policies).map_err(|_| InviteListPolicyUnavailable)?;
        let mut policies = PolicySet::new();
        for policy in parsed.policies() {
            let id = policy.annotation("id").filter(|id| !id.is_empty());
            let id = PolicyId::new(id.ok_or(InviteListPolicyUnavailable)?);
            policies
                .add(policy.new_id(id))
                .map_err(|_| InviteListPolicyUnavailable)?;
        }
        let validation = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            tracing::warn!(
                ?validation,
                "the local enterprise invite-list policy did not validate"
            );
            return Err(InviteListPolicyUnavailable);
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }

    fn decide(
        &self,
        facts: &InviteListFacts<'_>,
    ) -> Result<InviteListDecision, InviteListPolicyUnavailable> {
        let entities = json!([
            {
                "uid": { "type": PERSON, "id": facts.principal },
                "attrs": {
                    "role": role_name(facts.role),
                    "organization": facts.organization
                },
                "parents": []
            },
            {
                "uid": { "type": ENTERPRISE, "id": "local" },
                "attrs": { "ofOne": facts.of_one },
                "parents": []
            }
        ]);
        let entities = Entities::from_json_value(entities, Some(&self.schema))
            .map_err(|_| InviteListPolicyUnavailable)?;
        let action = uid(ACTION, "listInvites")?;
        let request = Request::new(
            uid(PERSON, facts.principal)?,
            action,
            uid(ENTERPRISE, "local")?,
            Context::empty(),
            Some(&self.schema),
        )
        .map_err(|_| InviteListPolicyUnavailable)?;
        let answer = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if answer.diagnostics().errors().next().is_some() {
            return Err(InviteListPolicyUnavailable);
        }
        Ok(InviteListDecision {
            allowed: answer.decision() == Decision::Allow,
            policies: answer
                .diagnostics()
                .reason()
                .map(ToString::to_string)
                .collect(),
        })
    }
}

impl InviteListPolicyEvaluator for CedarInviteListPolicy {
    fn may_list_invites(
        &self,
        facts: &InviteListFacts<'_>,
    ) -> Result<InviteListDecision, InviteListPolicyUnavailable> {
        let decided = self.decide(facts);
        if decided.is_err() {
            tracing::error!(
                "the local enterprise invite-list policy could not decide; the call is refused"
            );
        }
        decided
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_in_bundle_validates_strictly() {
        assert!(CedarInviteListPolicy::new().is_ok());
    }

    #[test]
    fn rejects_policy_without_id_annotation() {
        let without_id = r#"
            permit (
                principal is NessaEnterpriseLocal::Person,
                action == NessaEnterpriseLocal::Action::"listInvites",
                resource is NessaEnterpriseLocal::Enterprise
            )
            when { resource.ofOne && principal.role == "admin" };
        "#;
        assert!(CedarInviteListPolicy::from_sources(SCHEMA, without_id).is_err());
    }

    #[test]
    fn permits_local_admin_in_enterprise_of_one_and_denies_member_or_multi_org() {
        let policy = CedarInviteListPolicy::new().unwrap();

        let admin_of_one = policy
            .may_list_invites(&InviteListFacts {
                principal: "p1",
                organization: "o1",
                role: MembershipRole::Admin,
                of_one: true,
            })
            .unwrap();
        assert!(admin_of_one.allowed);
        assert_eq!(
            admin_of_one.policies,
            vec!["enterprise.local_admin_list_invites".to_owned()]
        );

        let member_of_one = policy
            .may_list_invites(&InviteListFacts {
                principal: "p2",
                organization: "o1",
                role: MembershipRole::Member,
                of_one: true,
            })
            .unwrap();
        assert!(!member_of_one.allowed);
        assert!(member_of_one.policies.is_empty());

        let admin_multi_org = policy
            .may_list_invites(&InviteListFacts {
                principal: "p1",
                organization: "o1",
                role: MembershipRole::Admin,
                of_one: false,
            })
            .unwrap();
        assert!(!admin_multi_org.allowed);
        assert!(admin_multi_org.policies.is_empty());
    }
}
