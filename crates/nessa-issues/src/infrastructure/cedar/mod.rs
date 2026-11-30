use crate::application::{
    GithubReadFacts, GithubReader, IssuePolicyEvaluator, PolicyAnswer, PolicyUnavailable,
    ThreadAction, ThreadFacts,
};
use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityUid, PolicySet, Request, Schema, ValidationMode,
    Validator,
};
use serde_json::json;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidPolicies;

pub struct CedarIssuePolicyEvaluator {
    schema: Schema,
    policies: PolicySet,
}

impl CedarIssuePolicyEvaluator {
    pub fn new() -> Result<Self, InvalidPolicies> {
        let (schema, _) = Schema::from_cedarschema_str(include_str!("schema.cedarschema"))
            .map_err(|_| InvalidPolicies)?;
        let policies: PolicySet = include_str!("policies.cedar")
            .parse()
            .map_err(|_| InvalidPolicies)?;
        if policies
            .policies()
            .any(|policy| policy.annotation("id").is_none_or(str::is_empty))
        {
            return Err(InvalidPolicies);
        }
        if !Validator::new(schema.clone())
            .validate(&policies, ValidationMode::Strict)
            .validation_passed()
        {
            return Err(InvalidPolicies);
        }
        Ok(Self { schema, policies })
    }
}

fn uid(value: &str) -> Result<EntityUid, PolicyUnavailable> {
    value.parse().map_err(|_| PolicyUnavailable)
}

impl CedarIssuePolicyEvaluator {
    fn decide(
        &self,
        principal: &str,
        action: &str,
        context: serde_json::Value,
    ) -> Result<PolicyAnswer, PolicyUnavailable> {
        let request = Request::new(
            uid(principal)?,
            uid(action)?,
            uid("Issue::\"target\"")?,
            Context::from_json_value(context, None).map_err(|_| PolicyUnavailable)?,
            Some(&self.schema),
        )
        .map_err(|_| PolicyUnavailable)?;
        let answer = Authorizer::new().is_authorized(&request, &self.policies, &Entities::empty());
        if answer.diagnostics().errors().next().is_some() {
            return Err(PolicyUnavailable);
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
            Decision::Allow => PolicyAnswer::Permit { policy_ids },
            Decision::Deny => PolicyAnswer::Deny { policy_ids },
        })
    }
}

impl IssuePolicyEvaluator for CedarIssuePolicyEvaluator {
    fn evaluate(&self, facts: ThreadFacts) -> Result<PolicyAnswer, PolicyUnavailable> {
        let action = match facts.action {
            ThreadAction::Read => "Action::\"read\"",
            ThreadAction::Post => "Action::\"post\"",
            ThreadAction::Move => "Action::\"move\"",
            ThreadAction::Split => "Action::\"split\"",
        };
        let context = json!({
            "onIssue": facts.role.is_some(),
            "role": facts.role.map_or("none", |role| role.as_str()),
            "closed": facts.closed,
        });
        self.decide("Thread::\"caller\"", action, context)
    }

    fn read_github(&self, facts: GithubReadFacts) -> Result<PolicyAnswer, PolicyUnavailable> {
        let principal = match facts.reader {
            GithubReader::Person => "Person::\"caller\"",
            GithubReader::Thread => "Thread::\"caller\"",
        };
        self.decide(
            principal,
            "Action::\"readGithub\"",
            json!({ "holdsSignIn": facts.holds_sign_in }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Role;

    fn decide(action: ThreadAction, role: Option<Role>, closed: bool) -> PolicyAnswer {
        CedarIssuePolicyEvaluator::new()
            .unwrap()
            .evaluate(ThreadFacts {
                action,
                role,
                closed,
            })
            .unwrap()
    }

    fn permitted(answer: &PolicyAnswer) -> bool {
        matches!(answer, PolicyAnswer::Permit { .. })
    }

    #[test]
    fn the_lead_and_helpers_post_and_only_the_lead_moves_status() {
        assert!(permitted(&decide(
            ThreadAction::Post,
            Some(Role::Lead),
            false
        )));
        assert!(permitted(&decide(
            ThreadAction::Post,
            Some(Role::Helper),
            false
        )));
        assert!(permitted(&decide(
            ThreadAction::Move,
            Some(Role::Lead),
            false
        )));
        assert!(!permitted(&decide(
            ThreadAction::Move,
            Some(Role::Helper),
            false
        )));
        assert!(permitted(&decide(
            ThreadAction::Split,
            Some(Role::Lead),
            false
        )));
        assert!(!permitted(&decide(
            ThreadAction::Split,
            Some(Role::Helper),
            false
        )));
        assert!(!permitted(&decide(
            ThreadAction::Split,
            Some(Role::Lead),
            true
        )));
    }

    #[test]
    fn a_thread_not_on_the_issue_or_a_closed_issue_is_refused_by_default_deny() {
        for answer in [
            decide(ThreadAction::Post, None, false),
            decide(ThreadAction::Move, None, false),
            decide(ThreadAction::Post, Some(Role::Lead), true),
            decide(ThreadAction::Move, Some(Role::Lead), true),
        ] {
            assert_eq!(
                answer,
                PolicyAnswer::Deny {
                    policy_ids: Box::new([])
                }
            );
        }
    }

    #[test]
    fn a_thread_on_the_issue_reads_it_open_or_closed_and_no_other_thread_does() {
        for role in [Role::Lead, Role::Helper] {
            for closed in [false, true] {
                assert_eq!(
                    decide(ThreadAction::Read, Some(role), closed),
                    PolicyAnswer::Permit {
                        policy_ids: vec!["issue.thread.read".into()].into_boxed_slice()
                    }
                );
            }
        }
        assert!(!permitted(&decide(ThreadAction::Read, None, false)));
    }

    #[test]
    fn a_permit_names_the_policy_that_decided() {
        assert_eq!(
            decide(ThreadAction::Move, Some(Role::Lead), false),
            PolicyAnswer::Permit {
                policy_ids: vec!["issue.thread.move".into()].into_boxed_slice()
            }
        );
    }

    #[test]
    fn only_a_person_who_holds_the_sign_in_reads_github() {
        let cedar = CedarIssuePolicyEvaluator::new().unwrap();
        let read = |reader, holds_sign_in| {
            cedar
                .read_github(GithubReadFacts {
                    reader,
                    holds_sign_in,
                })
                .unwrap()
        };
        assert_eq!(
            read(GithubReader::Person, true),
            PolicyAnswer::Permit {
                policy_ids: Box::new(["issue.person.readGithub".into()])
            }
        );
        assert!(!permitted(&read(GithubReader::Person, false)));
        assert_eq!(
            read(GithubReader::Thread, true),
            PolicyAnswer::Deny {
                policy_ids: Box::new(["issue.thread.readGithub".into()])
            }
        );
        assert!(!permitted(&read(GithubReader::Thread, false)));
    }
}
