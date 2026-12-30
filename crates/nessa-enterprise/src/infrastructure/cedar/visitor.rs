use crate::application::{VisitorDecision, VisitorPolicyEvaluator};
use crate::domain::{
    VisitorAdmitFacts, VisitorCallFacts, VisitorShareGrantFacts, VisitorVouchFacts,
};
use cedar_policy::{Context, Entity, EntityUid, RestrictedExpression};
use nessa_cedar::{entity_uid, CedarBundle};
use std::collections::HashSet;

const VISITOR_SCHEMA: &str = include_str!("visitor_schema.json");
const VISITOR_POLICIES: &str = include_str!("visitor_policies.cedar");

pub struct CedarVisitorPolicy {
    bundle: CedarBundle,
}

impl CedarVisitorPolicy {
    pub fn new() -> Result<Self, String> {
        let bundle = CedarBundle::from_json_schema(VISITOR_SCHEMA, VISITOR_POLICIES)
            .map_err(|error| format!("visitor policy bundle failed: {error}"))?;
        Ok(Self { bundle })
    }

    pub fn evaluate_vouch(&self, facts: &VisitorVouchFacts) -> VisitorDecision {
        let context = Context::from_pairs([
            (
                "isPersonSession".to_owned(),
                RestrictedExpression::new_bool(facts.is_person_session),
            ),
            (
                "hasGrant".to_owned(),
                RestrictedExpression::new_bool(facts.has_grant),
            ),
            (
                "viewFresh".to_owned(),
                RestrictedExpression::new_bool(facts.view_fresh),
            ),
            (
                "targetJoined".to_owned(),
                RestrictedExpression::new_bool(facts.target_joined),
            ),
            (
                "activeMemberHere".to_owned(),
                RestrictedExpression::new_bool(facts.active_member_here),
            ),
            (
                "sharingInOn".to_owned(),
                RestrictedExpression::new_bool(facts.sharing_in_on),
            ),
            (
                "targetHasOrigin".to_owned(),
                RestrictedExpression::new_bool(facts.target_has_origin),
            ),
        ]);
        self.evaluate("vouch", context)
    }

    pub fn evaluate_admit(&self, facts: &VisitorAdmitFacts) -> VisitorDecision {
        self.evaluate("admit", admit_context(facts))
    }

    pub fn evaluate_refresh(&self, facts: &VisitorAdmitFacts) -> VisitorDecision {
        self.evaluate("refresh", admit_context(facts))
    }

    pub fn evaluate_call(&self, facts: &VisitorCallFacts) -> VisitorDecision {
        let context = Context::from_pairs([
            (
                "sameEnterprise".to_owned(),
                RestrictedExpression::new_bool(facts.same_enterprise),
            ),
            (
                "signerJoined".to_owned(),
                RestrictedExpression::new_bool(facts.signer_joined),
            ),
            (
                "activeMemberOfSigner".to_owned(),
                RestrictedExpression::new_bool(facts.active_member_of_signer),
            ),
            (
                "current".to_owned(),
                RestrictedExpression::new_bool(facts.current),
            ),
            (
                "viewFresh".to_owned(),
                RestrictedExpression::new_bool(facts.view_fresh),
            ),
            (
                "signerSharingIn".to_owned(),
                RestrictedExpression::new_bool(facts.signer_sharing_in),
            ),
            (
                "sharingOut".to_owned(),
                RestrictedExpression::new_bool(facts.sharing_out),
            ),
            (
                "offerLive".to_owned(),
                RestrictedExpression::new_bool(facts.offer_live),
            ),
            (
                "notWithdrawnSinceDial".to_owned(),
                RestrictedExpression::new_bool(facts.not_withdrawn_since_dial),
            ),
            (
                "subjectReaches".to_owned(),
                RestrictedExpression::new_bool(facts.subject_reaches),
            ),
        ]);
        self.evaluate("call", context)
    }

    pub fn evaluate_share_grant(&self, facts: &VisitorShareGrantFacts) -> VisitorDecision {
        let context = Context::from_pairs([
            (
                "viewFresh".to_owned(),
                RestrictedExpression::new_bool(facts.view_fresh),
            ),
            (
                "sharingOut".to_owned(),
                RestrictedExpression::new_bool(facts.sharing_out),
            ),
            (
                "siblingJoined".to_owned(),
                RestrictedExpression::new_bool(facts.sibling_joined),
            ),
            (
                "siblingSharingIn".to_owned(),
                RestrictedExpression::new_bool(facts.sibling_sharing_in),
            ),
            (
                "subjectPresent".to_owned(),
                RestrictedExpression::new_bool(facts.subject_present),
            ),
        ]);
        self.evaluate("share_grant", context)
    }

    fn evaluate(
        &self,
        action: &str,
        context: Result<Context, impl std::fmt::Display>,
    ) -> VisitorDecision {
        let Ok(context) = context else {
            return VisitorDecision::Deny("unavailable".to_owned());
        };
        let Ok(principal) = uid("NessaEnterprise::Visitor", "visitor") else {
            return VisitorDecision::Deny("unavailable".to_owned());
        };
        let Ok(action_uid) = uid("NessaEnterprise::Action", action) else {
            return VisitorDecision::Deny("unavailable".to_owned());
        };
        let Ok(resource) = uid("NessaEnterprise::Resource", "target") else {
            return VisitorDecision::Deny("unavailable".to_owned());
        };
        let Ok(entities) = self.bundle.entities([
            Entity::new_no_attrs(principal.clone(), HashSet::new()),
            Entity::new_no_attrs(resource.clone(), HashSet::new()),
        ]) else {
            return VisitorDecision::Deny("unavailable".to_owned());
        };
        let Ok(request) = self
            .bundle
            .request(principal, action_uid, resource, context)
        else {
            return VisitorDecision::Deny("unavailable".to_owned());
        };
        let Ok(outcome) = self.bundle.evaluate(&request, &entities) else {
            return VisitorDecision::Deny("unavailable".to_owned());
        };
        if outcome.allowed {
            VisitorDecision::Allow
        } else {
            VisitorDecision::Deny(rule_of(&outcome.reasons).to_owned())
        }
    }

    pub fn fired_ids_for_admit(&self, facts: &VisitorAdmitFacts) -> Vec<String> {
        self.fired_ids("admit", admit_context(facts))
    }

    fn fired_ids(
        &self,
        action: &str,
        context: Result<Context, impl std::fmt::Display>,
    ) -> Vec<String> {
        let Ok(context) = context else {
            return Vec::new();
        };
        let (Ok(principal), Ok(action_uid), Ok(resource)) = (
            uid("NessaEnterprise::Visitor", "visitor"),
            uid("NessaEnterprise::Action", action),
            uid("NessaEnterprise::Resource", "target"),
        ) else {
            return Vec::new();
        };
        let Ok(entities) = self.bundle.entities([
            Entity::new_no_attrs(principal.clone(), HashSet::new()),
            Entity::new_no_attrs(resource.clone(), HashSet::new()),
        ]) else {
            return Vec::new();
        };
        let Ok(request) = self
            .bundle
            .request(principal, action_uid, resource, context)
        else {
            return Vec::new();
        };
        self.bundle
            .evaluate(&request, &entities)
            .map(|outcome| outcome.reasons)
            .unwrap_or_default()
    }
}

fn admit_context(facts: &VisitorAdmitFacts) -> Result<Context, String> {
    Context::from_pairs([
        (
            "sameEnterprise".to_owned(),
            RestrictedExpression::new_bool(facts.same_enterprise),
        ),
        (
            "signerJoined".to_owned(),
            RestrictedExpression::new_bool(facts.signer_joined),
        ),
        (
            "activeMemberOfSigner".to_owned(),
            RestrictedExpression::new_bool(facts.active_member_of_signer),
        ),
        (
            "towardHere".to_owned(),
            RestrictedExpression::new_bool(facts.toward_here),
        ),
        (
            "current".to_owned(),
            RestrictedExpression::new_bool(facts.current),
        ),
        (
            "viewFresh".to_owned(),
            RestrictedExpression::new_bool(facts.view_fresh),
        ),
        (
            "signerSharingIn".to_owned(),
            RestrictedExpression::new_bool(facts.signer_sharing_in),
        ),
        (
            "sharingOut".to_owned(),
            RestrictedExpression::new_bool(facts.sharing_out),
        ),
        (
            "offerLive".to_owned(),
            RestrictedExpression::new_bool(facts.offer_live),
        ),
        (
            "notWithdrawnSinceDial".to_owned(),
            RestrictedExpression::new_bool(facts.not_withdrawn_since_dial),
        ),
        (
            "notDialAhead".to_owned(),
            RestrictedExpression::new_bool(facts.not_dial_ahead),
        ),
        (
            "subjectReaches".to_owned(),
            RestrictedExpression::new_bool(facts.subject_reaches),
        ),
        (
            "notOlderStatement".to_owned(),
            RestrictedExpression::new_bool(facts.not_older_statement),
        ),
        (
            "rosterReady".to_owned(),
            RestrictedExpression::new_bool(facts.roster_ready),
        ),
        (
            "sameKey".to_owned(),
            RestrictedExpression::new_bool(facts.same_key),
        ),
        (
            "samePerson".to_owned(),
            RestrictedExpression::new_bool(facts.same_person),
        ),
        (
            "newerInWindow".to_owned(),
            RestrictedExpression::new_bool(facts.newer_in_window),
        ),
    ])
    .map_err(|error| error.to_string())
}

impl VisitorPolicyEvaluator for CedarVisitorPolicy {
    fn evaluate_vouch(&self, facts: &VisitorVouchFacts) -> VisitorDecision {
        CedarVisitorPolicy::evaluate_vouch(self, facts)
    }

    fn evaluate_admit(&self, facts: &VisitorAdmitFacts) -> VisitorDecision {
        CedarVisitorPolicy::evaluate_admit(self, facts)
    }

    fn evaluate_refresh(&self, facts: &VisitorAdmitFacts) -> VisitorDecision {
        CedarVisitorPolicy::evaluate_refresh(self, facts)
    }

    fn evaluate_call(&self, facts: &VisitorCallFacts) -> VisitorDecision {
        CedarVisitorPolicy::evaluate_call(self, facts)
    }

    fn evaluate_share_grant(&self, facts: &VisitorShareGrantFacts) -> VisitorDecision {
        CedarVisitorPolicy::evaluate_share_grant(self, facts)
    }
}

fn uid(entity_type: &str, id: &str) -> Result<EntityUid, String> {
    entity_uid(entity_type, id).map_err(|error| error.to_string())
}

fn rule_of(reasons: &[String]) -> &str {
    match reasons {
        [one] => one.rsplit('.').next().unwrap_or(one),
        _ => "denied",
    }
}
