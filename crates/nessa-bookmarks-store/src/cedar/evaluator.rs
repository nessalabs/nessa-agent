use std::str::FromStr;

use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use nessa_bookmarks::application::{
    Admission, BookmarkDecision, BookmarkPolicyEvaluator, PolicyUnavailable,
};
use nessa_bookmarks::domain::Owner;
use serde_json::json;

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");
const PERSON: &str = "NessaBookmarks::Person";
const BOOKMARKS: &str = "NessaBookmarks::Bookmarks";

pub struct CedarBookmarkPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

fn uid(kind: &str, id: &str) -> Result<EntityUid, PolicyUnavailable> {
    let kind = EntityTypeName::from_str(kind).map_err(|_| PolicyUnavailable)?;
    Ok(EntityUid::from_type_name_and_id(kind, EntityId::new(id)))
}

fn admitted_as(admission: Admission) -> &'static str {
    match admission {
        Admission::Owner => "owner",
        Admission::Grant => "grant",
        Admission::Share => "share",
        Admission::Visitor => "visitor",
        Admission::App => "app",
    }
}

impl CedarBookmarkPolicy {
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
            tracing::warn!(?validation, "the policy for bookmarks did not validate");
            return Err(PolicyUnavailable);
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }

    fn decide(
        &self,
        owner: &Owner,
        who: &str,
        admission: Admission,
    ) -> Result<BookmarkDecision, PolicyUnavailable> {
        let entities = json!([
            { "uid": { "type": PERSON, "id": who }, "attrs": {}, "parents": [] },
            {
                "uid": { "type": BOOKMARKS, "id": owner.organization },
                "attrs": { "owner": { "__entity": { "type": PERSON, "id": owner.person } } },
                "parents": []
            }
        ]);
        let entities = Entities::from_json_value(entities, Some(&self.schema))
            .map_err(|_| PolicyUnavailable)?;
        let action = uid("NessaBookmarks::Action", "use")?;
        let context = json!({ "admittedAs": admitted_as(admission) });
        let context = Context::from_json_value(context, Some((&self.schema, &action)))
            .map_err(|_| PolicyUnavailable)?;
        let request = Request::new(
            uid(PERSON, who)?,
            action,
            uid(BOOKMARKS, &owner.organization)?,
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
        Ok(BookmarkDecision {
            allowed: answer.decision() == Decision::Allow,
            policies: answer
                .diagnostics()
                .reason()
                .map(ToString::to_string)
                .collect(),
        })
    }
}

impl BookmarkPolicyEvaluator for CedarBookmarkPolicy {
    fn may_use(
        &self,
        owner: &Owner,
        who: &str,
        admission: Admission,
    ) -> Result<BookmarkDecision, PolicyUnavailable> {
        let decided = self.decide(owner, who, admission);
        if decided.is_err() {
            tracing::error!("the policy for bookmarks gave no answer, so nothing is shown");
        }
        decided
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_policy_table::{check, Decision, Row};

    #[test]
    fn spec_bookmarks_015_the_policy_admits_only_the_person_themselves() {
        let owner = Owner {
            organization: "acme".into(),
            person: "dana".into(),
        };
        let mut rows = Vec::new();
        for admission in [
            Admission::Owner,
            Admission::Grant,
            Admission::Share,
            Admission::Visitor,
            Admission::App,
        ] {
            for who in ["dana", "alex"] {
                let themselves = admission == Admission::Owner && who == "dana";
                let expected = if themselves {
                    Decision::Allow
                } else {
                    Decision::Deny
                };
                let name = format!("{who} {admission:?}");
                rows.push(Row::new(name, (who, admission), expected));
            }
        }
        let report = check(
            POLICIES,
            |policies| CedarBookmarkPolicy::from_sources(SCHEMA, policies),
            &rows,
            |policy: &CedarBookmarkPolicy, row: &Row<(&str, Admission)>| {
                let (who, admission) = row.request;
                match policy.may_use(&owner, who, admission).unwrap().allowed {
                    true => Decision::Allow,
                    false => Decision::Deny,
                }
            },
        );
        report.assert_every_policy_caught(&[]);
        let policy = CedarBookmarkPolicy::new().unwrap();
        for row in &rows {
            let (who, admission) = row.request;
            let named: &[&str] = match row.expected {
                Decision::Allow => &["bookmarks.the-person-themselves"],
                Decision::Deny => &[],
            };
            let decided = policy.may_use(&owner, who, admission).unwrap();
            assert_eq!(decided.policies, named);
        }
    }

    #[test]
    fn spec_bookmarks_015_a_policy_without_a_name_is_refused() {
        let unnamed = POLICIES.replace("@id(\"bookmarks.the-person-themselves\")", "");
        assert!(CedarBookmarkPolicy::from_sources(SCHEMA, &unnamed).is_err());
    }
}
