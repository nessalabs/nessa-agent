use std::str::FromStr;

use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use serde_json::json;

use crate::named_secrets::application::{
    SecretPolicyUnavailable as PolicyUnavailable, SecretUsePolicyEvaluator, UseDecision, WantedUse,
};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");
const PERSON: &str = "NessaNamedSecret::Person";
const SECRET: &str = "NessaNamedSecret::Secret";

pub struct CedarSecretPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

fn uid(kind: &str, id: &str) -> Result<EntityUid, PolicyUnavailable> {
    let kind = EntityTypeName::from_str(kind).map_err(|_| PolicyUnavailable)?;
    Ok(EntityUid::from_type_name_and_id(kind, EntityId::new(id)))
}

impl CedarSecretPolicy {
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
            tracing::warn!(?validation, "the policy for named keys did not validate");
            return Err(PolicyUnavailable);
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }

    fn decide(&self, wanted: &WantedUse) -> Result<UseDecision, PolicyUnavailable> {
        let entities = json!([
            { "uid": { "type": PERSON, "id": wanted.who }, "attrs": {}, "parents": [] },
            {
                "uid": { "type": SECRET, "id": wanted.name.as_str() },
                "attrs": {
                    "owner": { "__entity": { "type": PERSON, "id": wanted.owner } },
                    "givenTo": wanted.given_to,
                },
                "parents": []
            }
        ]);
        let entities = Entities::from_json_value(entities, Some(&self.schema))
            .map_err(|_| PolicyUnavailable)?;
        let action = uid("NessaNamedSecret::Action", "use")?;
        let context = json!({ "session": wanted.chat });
        let context = Context::from_json_value(context, Some((&self.schema, &action)))
            .map_err(|_| PolicyUnavailable)?;
        let request = Request::new(
            uid(PERSON, &wanted.who)?,
            action,
            uid(SECRET, wanted.name.as_str())?,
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
        Ok(UseDecision {
            allowed: answer.decision() == Decision::Allow,
            policies: answer
                .diagnostics()
                .reason()
                .map(ToString::to_string)
                .collect(),
        })
    }
}

impl SecretUsePolicyEvaluator for CedarSecretPolicy {
    fn may_use(&self, wanted: &WantedUse) -> Result<UseDecision, PolicyUnavailable> {
        let decided = self.decide(wanted);
        if decided.is_err() {
            tracing::error!("the policy for named keys gave no answer, so no key is used");
        }
        decided
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::named_secrets::domain::SecretName;
    use nessa_policy_table::{check, Decision, Row};

    #[test]
    fn spec_namedsecret_008_every_policy_counts() {
        let mut rows = Vec::new();
        for who in ["ada", "bob"] {
            for given_to in [vec![], vec!["c2"], vec!["c1"], vec!["c2", "c1"]] {
                let wanted = WantedUse {
                    owner: "ada".to_owned(),
                    given_to: given_to.iter().map(ToString::to_string).collect(),
                    name: SecretName::new("OPENAI_API_KEY").unwrap(),
                    who: who.to_owned(),
                    chat: "c1".to_owned(),
                };
                let expected = if who == "ada" && given_to.contains(&"c1") {
                    Decision::Allow
                } else {
                    Decision::Deny
                };
                rows.push(Row::new(format!("{who} {given_to:?}"), wanted, expected));
            }
        }
        let report = check(
            POLICIES,
            |policies| CedarSecretPolicy::from_sources(SCHEMA, policies),
            &rows,
            |policy: &CedarSecretPolicy, row: &Row<WantedUse>| match policy
                .may_use(&row.request)
                .unwrap()
                .allowed
            {
                true => Decision::Allow,
                false => Decision::Deny,
            },
        );
        report.assert_every_policy_caught(&[]);
        let policy = CedarSecretPolicy::new().unwrap();
        for row in &rows {
            let named: &[&str] = match row.expected {
                Decision::Allow => &["named-secret.own-chat-it-was-given-to"],
                Decision::Deny => &[],
            };
            assert_eq!(policy.may_use(&row.request).unwrap().policies, named);
        }
    }
}
