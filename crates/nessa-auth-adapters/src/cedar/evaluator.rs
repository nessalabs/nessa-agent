use cedar_policy::{
    Authorizer, Context, Decision as CedarDecision, Entities, EntityTypeName, PolicySet, Request,
    Response, Schema, ValidationMode, Validator,
};
use nessa_auth::{
    application::ports::AccessError, application::ports::AccessSnapshot,
    application::ports::Decision, application::ports::GrantPolicyEvaluator,
    application::ports::IssuePath, application::ports::PolicyEvaluator, domain::Action,
    domain::AuthContext, domain::Grant, domain::MembershipRole, domain::PrincipalKind,
    domain::Resource,
};
use sha2::{Digest, Sha256};
use std::str::FromStr;

use super::attributes;
use super::entities::{cedar_uid, entities, holding, recipient};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

pub struct CedarPolicyEvaluator {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
    unavailable_probe: Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
}

impl CedarPolicyEvaluator {
    pub fn profile_digest() -> String {
        let mut digest = Sha256::new();
        digest.update(SCHEMA.as_bytes());
        digest.update(POLICIES.as_bytes());
        format!("{:x}", digest.finalize())
    }
    pub fn new() -> Result<Self, AccessError> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    pub fn with_unavailable_probe(
        mut self,
        probe: std::sync::Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Self {
        self.unavailable_probe = Some(probe);
        self
    }

    fn from_sources(schema_source: &str, policy_source: &str) -> Result<Self, AccessError> {
        let schema = Schema::from_json_str(schema_source).map_err(|_| AccessError::Unavailable)?;
        let policies = PolicySet::from_str(policy_source).map_err(|_| AccessError::Unavailable)?;
        if let Some(unnamed) = policies
            .policies()
            .find(|policy| policy.annotation("id").is_none_or(str::is_empty))
        {
            tracing::error!(policy = %unnamed.id(), "an access policy has no @id; the bundle is refused");
            return Err(AccessError::Unavailable);
        }
        let validation = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            return Err(AccessError::Unavailable);
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
            unavailable_probe: None,
        })
    }

    fn applies(
        &self,
        principal: &str,
        action: &cedar_policy::EntityUid,
    ) -> Result<bool, AccessError> {
        let principal =
            EntityTypeName::from_str(principal).map_err(|_| AccessError::Unavailable)?;
        let resource =
            EntityTypeName::from_str("Nessa::Resource").map_err(|_| AccessError::Unavailable)?;
        let applies = self
            .schema
            .actions_for_principal_and_resource(&principal, &resource)
            .any(|known| known == action);
        Ok(applies)
    }

    fn decide(&self, request: &Request, entities: &Entities, asked: &str) -> Decision {
        let response: Response = self
            .authorizer
            .is_authorized(request, &self.policies, entities);
        if let Some(error) = response.diagnostics().errors().next() {
            tracing::error!(asked, %error, "an access policy could not be evaluated; refused");
            return Decision::Deny;
        }
        match response.decision() {
            CedarDecision::Allow => Decision::Allow,
            CedarDecision::Deny => {
                let policies: Vec<&str> = response
                    .diagnostics()
                    .reason()
                    .filter_map(|id| self.policies.annotation(id, "id"))
                    .collect();
                if policies.is_empty() {
                    tracing::debug!(asked, "no access policy permits this; refused");
                } else {
                    tracing::debug!(asked, ?policies, "access policies forbid this; refused");
                }
                Decision::Deny
            }
        }
    }

    fn identity_matches(context: &AuthContext, snapshot: &AccessSnapshot) -> bool {
        snapshot
            .origin
            .matches(&snapshot.credential, snapshot.revision)
            && snapshot.credential.id() == context.credential_id()
            && snapshot.credential.principal_id() == context.principal_id()
            && snapshot.credential.organization_id() == context.organization_id()
            && snapshot.credential.audience_id() == context.audience_id()
            && snapshot.membership.id() == context.membership_id()
            && snapshot.membership.principal_id() == context.principal_id()
            && snapshot.membership.organization_id() == context.organization_id()
    }
}

impl PolicyEvaluator for CedarPolicyEvaluator {
    fn evaluate(
        &self,
        context: &AuthContext,
        action: &Action,
        resource: &Resource,
        snapshot: &AccessSnapshot,
    ) -> Result<Decision, AccessError> {
        if self.unavailable_probe.as_ref().is_some_and(|probe| probe()) {
            return Err(AccessError::Unavailable);
        }
        if !Self::identity_matches(context, snapshot) {
            tracing::debug!(
                asked = action.as_str(),
                "the session and its snapshot name different identities; refused"
            );
            return Ok(Decision::Deny);
        }
        let principal = cedar_uid("Nessa::Actor", context.principal_id().as_str())?;
        let action_uid = cedar_uid("Nessa::Action", action.as_str())?;
        if !self.applies("Nessa::Actor", &action_uid)? {
            tracing::debug!(
                asked = action.as_str(),
                "the policy schema has no such action for an actor; refused"
            );
            return Ok(Decision::Deny);
        }
        let resource_uid = cedar_uid("Nessa::Resource", resource.id().as_str())?;
        let cedar_context = Context::from_json_value(
            serde_json::json!({
                "permission": action.as_str(),
                "standing": snapshot.standing.as_str(),
            }),
            Some((&self.schema, &action_uid)),
        )
        .map_err(|_| AccessError::Unavailable)?;
        let request = Request::new(
            principal,
            action_uid,
            resource_uid,
            cedar_context,
            Some(&self.schema),
        )
        .map_err(|_| AccessError::Unavailable)?;
        let entities = entities(&self.schema, context, resource, snapshot)?;
        Ok(self.decide(&request, &entities, action.as_str()))
    }
}

impl GrantPolicyEvaluator for CedarPolicyEvaluator {
    fn may_hold(
        &self,
        kind: PrincipalKind,
        grant: &Grant,
        path: IssuePath,
    ) -> Result<Decision, AccessError> {
        let hold = cedar_uid("Nessa::Action", "credential.hold")?;
        let (principal, resource, entities) = holding(&self.schema, kind, grant.resource())?;
        let context = Context::from_json_value(
            serde_json::json!({ "action": grant.action().as_str(), "path": attributes::path(path) }),
            Some((&self.schema, &hold)),
        )
        .map_err(|_| AccessError::Unavailable)?;
        let request = Request::new(principal, hold, resource, context, Some(&self.schema))
            .map_err(|_| AccessError::Unavailable)?;
        Ok(self.decide(&request, &entities, "credential.hold"))
    }

    fn may_issue(
        &self,
        kind: PrincipalKind,
        role: MembershipRole,
        gateway: &Resource,
        path: IssuePath,
    ) -> Result<Decision, AccessError> {
        let issue = cedar_uid("Nessa::Action", "credential.issue")?;
        let (principal, resource, entities) = recipient(&self.schema, kind, role, gateway)?;
        let context = Context::from_json_value(
            serde_json::json!({ "path": attributes::path(path) }),
            Some((&self.schema, &issue)),
        )
        .map_err(|_| AccessError::Unavailable)?;
        let request = Request::new(principal, issue, resource, context, Some(&self.schema))
            .map_err(|_| AccessError::Unavailable)?;
        Ok(self.decide(&request, &entities, "credential.issue"))
    }
}

#[cfg(test)]
#[path = "evaluator_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/policy_table_tests.rs"]
mod policy_table;
