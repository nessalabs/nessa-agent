use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use nessa_auth_ports::application::ports::AccessError;
use nessa_conversation_core::scorecard::{
    ScorecardAccessFacts, ScorecardAction, ScorecardPolicyDecision, ScorecardPolicyEvaluator,
};
use std::str::FromStr;

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

pub struct CedarScorecardPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

impl CedarScorecardPolicy {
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
            tracing::warn!(?validation, "the scorecard policy did not validate");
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

impl CedarScorecardPolicy {
    fn evaluate_inner(
        &self,
        action: ScorecardAction,
        facts: &ScorecardAccessFacts,
    ) -> Result<ScorecardPolicyDecision, AccessError> {
        let mut caller_attrs = serde_json::Map::new();
        caller_attrs.insert("id".into(), serde_json::json!(facts.caller_id));
        caller_attrs.insert(
            "organization".into(),
            serde_json::json!(facts.caller_organization),
        );
        caller_attrs.insert(
            "appNamespace".into(),
            serde_json::json!(facts.caller_app_namespace),
        );
        caller_attrs.insert("kind".into(), serde_json::json!(facts.caller_kind.as_str()));
        caller_attrs.insert(
            "memberGroups".into(),
            serde_json::json!(facts.member_groups),
        );
        caller_attrs.insert(
            "grantCapabilities".into(),
            serde_json::json!(facts.grant_capabilities),
        );
        caller_attrs.insert("appRights".into(), serde_json::json!(facts.app_rights));
        if let Some(binding_owner) = &facts.grant_binding_owner {
            caller_attrs.insert("grantBindingOwner".into(), serde_json::json!(binding_owner));
        }
        if let Some(acts_for) = &facts.app_acts_for {
            caller_attrs.insert("appActsFor".into(), serde_json::json!(acts_for));
        }

        let mut target_attrs = serde_json::Map::new();
        target_attrs.insert("id".into(), serde_json::json!(facts.target_id));
        target_attrs.insert(
            "organization".into(),
            serde_json::json!(facts.target_organization),
        );
        target_attrs.insert(
            "appNamespace".into(),
            serde_json::json!(facts.target_app_namespace),
        );
        target_attrs.insert(
            "ownerKind".into(),
            serde_json::json!(facts.target_owner_kind.as_str()),
        );
        target_attrs.insert("ownerId".into(), serde_json::json!(facts.target_owner_id));
        target_attrs.insert("deleted".into(), serde_json::json!(facts.target_deleted));
        target_attrs.insert(
            "decisionHelper".into(),
            serde_json::json!(facts.target_decision_helper),
        );
        if let Some(made_for) = &facts.target_made_for {
            target_attrs.insert("madeFor".into(), serde_json::json!(made_for));
        }
        if let Some(proj_kind) = facts.project_owner_kind {
            target_attrs.insert(
                "projectOwnerKind".into(),
                serde_json::json!(proj_kind.as_str()),
            );
        }
        if let Some(proj_owner) = &facts.project_owner_id {
            target_attrs.insert("projectOwnerId".into(), serde_json::json!(proj_owner));
        }

        let entities = Entities::from_json_value(
            serde_json::json!([
                {
                    "uid": {"type": "NessaScorecard::Caller", "id": facts.caller_id},
                    "attrs": caller_attrs,
                    "parents": []
                },
                {
                    "uid": {"type": "NessaScorecard::Target", "id": facts.target_id},
                    "attrs": target_attrs,
                    "parents": []
                }
            ]),
            Some(&self.schema),
        )
        .map_err(|_| AccessError::Unavailable)?;

        let action_uid = uid("NessaScorecard::Action", action.as_str())?;
        let context_json = if action == ScorecardAction::SendSteers {
            let place = facts.send_place.ok_or(AccessError::Unavailable)?.as_str();
            let mut ctx = serde_json::Map::new();
            ctx.insert("place".into(), serde_json::json!(place));
            if let Some(cat_owner) = &facts.catalogue_owner_id {
                ctx.insert("catalogueOwnerId".into(), serde_json::json!(cat_owner));
            }
            serde_json::Value::Object(ctx)
        } else {
            serde_json::json!({})
        };
        let context = Context::from_json_value(context_json, Some((&self.schema, &action_uid)))
            .map_err(|_| AccessError::Unavailable)?;
        let principal = uid("NessaScorecard::Caller", &facts.caller_id)?;
        let resource = uid("NessaScorecard::Target", &facts.target_id)?;
        let request = Request::new(principal, action_uid, resource, context, Some(&self.schema))
            .map_err(|_| AccessError::Unavailable)?;
        let response = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if response.diagnostics().errors().next().is_some() {
            return Err(AccessError::Unavailable);
        }
        let mut policies: Vec<String> = response
            .diagnostics()
            .reason()
            .map(ToString::to_string)
            .collect();
        policies.sort();
        Ok(match response.decision() {
            Decision::Allow => ScorecardPolicyDecision::Allow { policies },
            Decision::Deny => ScorecardPolicyDecision::Deny { policies },
        })
    }
}

impl ScorecardPolicyEvaluator for CedarScorecardPolicy {
    fn evaluate(
        &self,
        action: ScorecardAction,
        facts: &ScorecardAccessFacts,
    ) -> ScorecardPolicyDecision {
        self.evaluate_inner(action, facts)
            .unwrap_or(ScorecardPolicyDecision::Unavailable)
    }
}
