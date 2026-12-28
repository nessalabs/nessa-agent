use std::str::FromStr;

use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use serde_json::json;

use crate::away_keys::application::{
    AwayKeyPolicyEvaluator, KeyDecision, KeyPolicyUnavailable as PolicyUnavailable, KeyUse,
};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");
const PERSON: &str = "NessaAwayKey::Person";
const KEY: &str = "NessaAwayKey::Key";

pub struct CedarKeyPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

fn uid(kind: &str, id: &str) -> Result<EntityUid, PolicyUnavailable> {
    let kind = EntityTypeName::from_str(kind).map_err(|_| PolicyUnavailable)?;
    Ok(EntityUid::from_type_name_and_id(kind, EntityId::new(id)))
}

impl CedarKeyPolicy {
    pub fn new() -> Result<Self, PolicyUnavailable> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, PolicyUnavailable> {
        let schema = Schema::from_json_str(schema).map_err(|_| PolicyUnavailable)?;
        let parsed = PolicySet::from_str(policies).map_err(|_| PolicyUnavailable)?;
        let mut policies = PolicySet::new();
        for policy in parsed.policies() {
            let id = policy.annotation("id").filter(|id| !id.is_empty());
            let id = PolicyId::new(id.ok_or(PolicyUnavailable)?);
            policies
                .add(policy.new_id(id))
                .map_err(|_| PolicyUnavailable)?;
        }
        let validation = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            tracing::warn!(?validation, "the policy for lent keys did not validate");
            return Err(PolicyUnavailable);
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }

    fn decide(&self, owner: &str, wanted: &KeyUse) -> Result<KeyDecision, PolicyUnavailable> {
        let entities = json!([
            { "uid": { "type": PERSON, "id": wanted.who }, "attrs": {}, "parents": [] },
            {
                "uid": { "type": KEY, "id": wanted.agent },
                "attrs": { "owner": { "__entity": { "type": PERSON, "id": owner } } },
                "parents": []
            }
        ]);
        let entities = Entities::from_json_value(entities, Some(&self.schema))
            .map_err(|_| PolicyUnavailable)?;
        let action = uid("NessaAwayKey::Action", "use")?;
        let context = json!({ "machineMadeForThread": wanted.made_for_it });
        let context = Context::from_json_value(context, Some((&self.schema, &action)))
            .map_err(|_| PolicyUnavailable)?;
        let request = Request::new(
            uid(PERSON, &wanted.who)?,
            action,
            uid(KEY, &wanted.agent)?,
            context,
            Some(&self.schema),
        )
        .map_err(|_| PolicyUnavailable)?;
        let answer = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if answer.diagnostics().errors().next().is_some() {
            return Err(PolicyUnavailable);
        }
        Ok(KeyDecision {
            allowed: answer.decision() == Decision::Allow,
            policies: answer
                .diagnostics()
                .reason()
                .map(ToString::to_string)
                .collect(),
        })
    }
}

impl AwayKeyPolicyEvaluator for CedarKeyPolicy {
    fn may_use(&self, owner: &str, wanted: &KeyUse) -> Result<KeyDecision, PolicyUnavailable> {
        let decided = self.decide(owner, wanted);
        if decided.is_err() {
            tracing::error!("the policy for lent keys gave no answer, so no key is lent");
        }
        decided
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::away_keys::application::KeyCause;
    use nessa_policy_table::{check, Decision, Row};

    #[test]
    fn spec_threadkey_003_every_policy_counts() {
        let mut rows = Vec::new();
        for made_for_it in [true, false] {
            for who in ["p1", "p2"] {
                let wanted = KeyUse {
                    cause: KeyCause::MessageStarted,
                    thread: "t1".to_owned(),
                    machine: Some("m1".to_owned()),
                    made_for_it,
                    agent: "claude".to_owned(),
                    who: who.to_owned(),
                };
                let expected = if made_for_it && who == "p1" {
                    Decision::Allow
                } else {
                    Decision::Deny
                };
                rows.push(Row::new(
                    format!("made={made_for_it} {who}"),
                    wanted,
                    expected,
                ));
            }
        }
        let report = check(
            POLICIES,
            |policies| CedarKeyPolicy::from_sources(SCHEMA, policies),
            &rows,
            |policy: &CedarKeyPolicy, row: &Row<KeyUse>| match policy
                .may_use("p1", &row.request)
                .unwrap()
                .allowed
            {
                true => Decision::Allow,
                false => Decision::Deny,
            },
        );
        report.assert_every_policy_caught(&[]);
        let policy = CedarKeyPolicy::new().unwrap();
        for row in &rows {
            let named: &[&str] = match row.expected {
                Decision::Allow => &["away-key.own-thread-on-its-own-machine"],
                Decision::Deny => &[],
            };
            let decided = policy.may_use("p1", &row.request).unwrap();
            assert_eq!(decided.policies, named);
        }
    }
}
