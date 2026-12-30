use std::str::FromStr;

use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use serde_json::json;

use crate::issues::trackers::{
    TrackerAction, TrackerCallerFacts, TrackerCallerKind, TrackerDecision, TrackerPolicyEvaluator,
    TrackerPolicyUnavailable,
};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");
const CALLER: &str = "NessaIssueTrackers::Caller";
const TRACKER: &str = "NessaIssueTrackers::Tracker";
const ACTION: &str = "NessaIssueTrackers::Action";

pub(crate) struct CedarTrackerPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

fn uid(kind: &str, id: &str) -> Result<EntityUid, TrackerPolicyUnavailable> {
    let kind = EntityTypeName::from_str(kind).map_err(|_| TrackerPolicyUnavailable)?;
    Ok(EntityUid::from_type_name_and_id(kind, EntityId::new(id)))
}

fn admitted_name(kind: TrackerCallerKind) -> &'static str {
    match kind {
        TrackerCallerKind::Owner => "owner",
        TrackerCallerKind::Grant => "grant",
        TrackerCallerKind::Share => "share",
        TrackerCallerKind::Visitor => "visitor",
        TrackerCallerKind::App => "app",
    }
}

fn action_name(action: TrackerAction) -> &'static str {
    match action {
        TrackerAction::CloseSlot => "closeSlot",
        TrackerAction::CheckProvider => "checkProvider",
        TrackerAction::CloseProviderIssue => "closeProviderIssue",
    }
}

impl CedarTrackerPolicy {
    pub(crate) fn new() -> Result<Self, TrackerPolicyUnavailable> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, TrackerPolicyUnavailable> {
        let schema = Schema::from_json_str(schema).map_err(|_| TrackerPolicyUnavailable)?;
        let parsed = PolicySet::from_str(policies).map_err(|_| TrackerPolicyUnavailable)?;
        let mut policies = PolicySet::new();
        for policy in parsed.policies() {
            let id = policy.annotation("id").filter(|id| !id.is_empty());
            let id = PolicyId::new(id.ok_or(TrackerPolicyUnavailable)?);
            policies
                .add(policy.new_id(id))
                .map_err(|_| TrackerPolicyUnavailable)?;
        }
        let validation = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            tracing::warn!(?validation, "the issue tracker policy did not validate");
            return Err(TrackerPolicyUnavailable);
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }

    fn decide(
        &self,
        facts: &TrackerCallerFacts<'_>,
        action: TrackerAction,
    ) -> Result<TrackerDecision, TrackerPolicyUnavailable> {
        let entities = json!([
            {
                "uid": { "type": CALLER, "id": facts.principal },
                "attrs": { "admittedAs": admitted_name(facts.admitted_as) },
                "parents": []
            },
            {
                "uid": { "type": TRACKER, "id": "provider" },
                "attrs": {},
                "parents": []
            }
        ]);
        let entities = Entities::from_json_value(entities, Some(&self.schema))
            .map_err(|_| TrackerPolicyUnavailable)?;
        let action_uid = uid(ACTION, action_name(action))?;
        let request = Request::new(
            uid(CALLER, facts.principal)?,
            action_uid,
            uid(TRACKER, "provider")?,
            Context::empty(),
            Some(&self.schema),
        )
        .map_err(|_| TrackerPolicyUnavailable)?;
        let answer = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if answer.diagnostics().errors().next().is_some() {
            return Err(TrackerPolicyUnavailable);
        }
        Ok(TrackerDecision {
            allowed: answer.decision() == Decision::Allow,
            policies: answer
                .diagnostics()
                .reason()
                .map(ToString::to_string)
                .collect(),
        })
    }
}

impl TrackerPolicyEvaluator for CedarTrackerPolicy {
    fn may_act(
        &self,
        facts: &TrackerCallerFacts<'_>,
        action: TrackerAction,
    ) -> Result<TrackerDecision, TrackerPolicyUnavailable> {
        let decided = self.decide(facts, action);
        if decided.is_err() {
            tracing::error!("the issue tracker policy could not decide; the call is refused");
        }
        decided
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_in_bundle_validates_strictly() {
        assert!(CedarTrackerPolicy::new().is_ok());
    }

    #[test]
    fn rejects_policy_without_id_annotation() {
        let without_id = r#"
            permit (
                principal is NessaIssueTrackers::Caller,
                action == NessaIssueTrackers::Action::"closeSlot",
                resource is NessaIssueTrackers::Tracker
            )
            when { principal.admittedAs == "owner" };
        "#;
        assert!(CedarTrackerPolicy::from_sources(SCHEMA, without_id).is_err());
    }

    #[test]
    fn permits_owner_and_grant_and_denies_share_visitor_and_app_for_all_tracker_actions() {
        let policy = CedarTrackerPolicy::new().unwrap();
        let actions = [
            TrackerAction::CloseSlot,
            TrackerAction::CheckProvider,
            TrackerAction::CloseProviderIssue,
        ];
        for action in actions {
            for kind in [TrackerCallerKind::Owner, TrackerCallerKind::Grant] {
                let decision = policy
                    .may_act(
                        &TrackerCallerFacts {
                            principal: "ann",
                            admitted_as: kind,
                        },
                        action,
                    )
                    .unwrap();
                assert!(
                    decision.allowed,
                    "{kind:?} should be allowed for {action:?}"
                );
                assert_eq!(
                    decision.policies,
                    vec!["issue-trackers.person-actions".to_owned()]
                );
            }
            for kind in [
                TrackerCallerKind::Share,
                TrackerCallerKind::Visitor,
                TrackerCallerKind::App,
            ] {
                let decision = policy
                    .may_act(
                        &TrackerCallerFacts {
                            principal: "ann",
                            admitted_as: kind,
                        },
                        action,
                    )
                    .unwrap();
                assert!(
                    !decision.allowed,
                    "{kind:?} should be denied for {action:?}"
                );
                assert!(decision.policies.is_empty());
            }
        }
    }
}
