use nessa_cedar::{entity_uid, CedarBundle};
use nessa_reminders::{
    Admission, Owner, PolicyUnavailable, ReminderDecision, ReminderPolicyEvaluator,
};
use serde_json::json;

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");
const PERSON: &str = "NessaReminders::Person";
const REMINDERS: &str = "NessaReminders::Reminders";

pub struct CedarReminderPolicy {
    bundle: CedarBundle,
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

impl CedarReminderPolicy {
    pub fn new() -> Result<Self, PolicyUnavailable> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, PolicyUnavailable> {
        let bundle = CedarBundle::from_json_schema(schema, policies).map_err(|error| {
            tracing::warn!(%error, "the policy for reminders did not validate");
            PolicyUnavailable
        })?;
        Ok(Self { bundle })
    }

    fn decide(
        &self,
        owner: &Owner,
        who: &str,
        admission: Admission,
    ) -> Result<ReminderDecision, PolicyUnavailable> {
        let entities = self
            .bundle
            .entities_from_json(json!([
                { "uid": { "type": PERSON, "id": who }, "attrs": {}, "parents": [] },
                {
                    "uid": { "type": REMINDERS, "id": owner.organization },
                    "attrs": { "owner": { "__entity": { "type": PERSON, "id": owner.person } } },
                    "parents": []
                }
            ]))
            .map_err(|_| PolicyUnavailable)?;
        let action = entity_uid("NessaReminders::Action", "use").map_err(|_| PolicyUnavailable)?;
        let context = self
            .bundle
            .context_from_json(json!({ "admittedAs": admitted_as(admission) }), &action)
            .map_err(|_| PolicyUnavailable)?;
        let request = self
            .bundle
            .request(
                entity_uid(PERSON, who).map_err(|_| PolicyUnavailable)?,
                action,
                entity_uid(REMINDERS, &owner.organization).map_err(|_| PolicyUnavailable)?,
                context,
            )
            .map_err(|_| PolicyUnavailable)?;
        let outcome = self
            .bundle
            .evaluate(&request, &entities)
            .map_err(|_| PolicyUnavailable)?;
        Ok(ReminderDecision {
            allowed: outcome.allowed,
            policies: outcome.reasons,
        })
    }
}

impl ReminderPolicyEvaluator for CedarReminderPolicy {
    fn may_use(
        &self,
        owner: &Owner,
        who: &str,
        admission: Admission,
    ) -> Result<ReminderDecision, PolicyUnavailable> {
        let decided = self.decide(owner, who, admission);
        if decided.is_err() {
            tracing::error!("the policy for reminders gave no answer, so nothing is shown");
        }
        decided
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_policy_table::{check, Decision, Row};

    #[test]
    fn spec_reminders_007_the_policy_admits_only_the_person_themselves() {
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
            |policies| CedarReminderPolicy::from_sources(SCHEMA, policies),
            &rows,
            |policy: &CedarReminderPolicy, row: &Row<(&str, Admission)>| {
                let (who, admission) = row.request;
                match policy.may_use(&owner, who, admission).unwrap().allowed {
                    true => Decision::Allow,
                    false => Decision::Deny,
                }
            },
        );
        report.assert_every_policy_caught(&[]);
        let policy = CedarReminderPolicy::new().unwrap();
        for row in &rows {
            let (who, admission) = row.request;
            let named: &[&str] = match row.expected {
                Decision::Allow => &["reminders.the-person-themselves"],
                Decision::Deny => &[],
            };
            let decided = policy.may_use(&owner, who, admission).unwrap();
            assert_eq!(decided.policies, named);
        }
    }

    #[test]
    fn spec_reminders_007_a_policy_without_a_name_is_refused() {
        let unnamed = POLICIES.replace("@id(\"reminders.the-person-themselves\")", "");
        assert!(CedarReminderPolicy::from_sources(SCHEMA, &unnamed).is_err());
    }
}
