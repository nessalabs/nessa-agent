use crate::application::{
    GithubReadFacts, GithubReader, IssuePolicyEvaluator, PolicyAnswer, PolicyUnavailable,
    ThreadAction, ThreadFacts,
};
use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityUid, PolicySet, Request,
    RestrictedExpression, Schema, ValidationMode, Validator,
};
use nessa_auth::domain::{Owner, OwnerRef};
use serde_json::json;
use std::collections::{HashMap, HashSet};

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

fn named(kind: &str, id: &str) -> Result<EntityUid, PolicyUnavailable> {
    uid(&format!("NessaIssues::{kind}::{}", json!(id)))
}

fn owner_uid(owner: &OwnerRef) -> Result<EntityUid, PolicyUnavailable> {
    named("Owner", &owner.cedar_id())
}

fn organization(value: &str) -> HashMap<String, RestrictedExpression> {
    HashMap::from([(
        "organization".to_owned(),
        RestrictedExpression::new_string(value.to_owned()),
    )])
}

fn issue(owner: &Owner) -> Result<Entity, PolicyUnavailable> {
    let mut attributes = organization(owner.organization().as_str());
    attributes.insert(
        "owner".to_owned(),
        RestrictedExpression::new_entity_uid(owner_uid(owner.subject())?),
    );
    Entity::new(named("Issue", "target")?, attributes, HashSet::new())
        .map_err(|_| PolicyUnavailable)
}

impl CedarIssuePolicyEvaluator {
    fn decide(
        &self,
        principal: EntityUid,
        action: &str,
        context: serde_json::Value,
        entities: Vec<Entity>,
    ) -> Result<PolicyAnswer, PolicyUnavailable> {
        let request = Request::new(
            principal,
            uid(&format!("NessaIssues::Action::{}", json!(action)))?,
            named("Issue", "target")?,
            Context::from_json_value(context, None).map_err(|_| PolicyUnavailable)?,
            Some(&self.schema),
        )
        .map_err(|_| PolicyUnavailable)?;
        let entities =
            Entities::from_entities(entities, Some(&self.schema)).map_err(|_| PolicyUnavailable)?;
        let answer = Authorizer::new().is_authorized(&request, &self.policies, &entities);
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
            ThreadAction::Read => "read",
            ThreadAction::Post => "post",
            ThreadAction::Move => "move",
            ThreadAction::Split => "split",
        };
        let context = json!({
            "onIssue": facts.role.is_some(),
            "role": facts.role.map_or("none", |role| role.as_str()),
            "closed": facts.closed,
        });
        self.decide(named("Thread", "caller")?, action, context, Vec::new())
    }

    fn read_github(&self, facts: GithubReadFacts) -> Result<PolicyAnswer, PolicyUnavailable> {
        let mut entities = vec![issue(&facts.owner)?];
        let mut owners = HashSet::from([owner_uid(facts.owner.subject())?]);
        let principal = match &facts.reader {
            GithubReader::Person {
                organization: reader_organization,
                principal,
            } => {
                let own = owner_uid(&OwnerRef::Person(principal.clone()))?;
                let person = named("Person", principal.as_str())?;
                entities.push(
                    Entity::new(
                        person.clone(),
                        organization(reader_organization.as_str()),
                        HashSet::from([own.clone()]),
                    )
                    .map_err(|_| PolicyUnavailable)?,
                );
                owners.insert(own);
                person
            }
            GithubReader::Thread => named("Thread", "caller")?,
        };
        entities.extend(owners.into_iter().map(Entity::with_uid));
        self.decide(
            principal,
            "readGithub",
            json!({ "holdsSignIn": facts.holds_sign_in }),
            entities,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Role;
    use nessa_auth::domain::{GroupId, OrganizationId, PrincipalId};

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

    fn person(organization: &str, principal: &str) -> GithubReader {
        GithubReader::Person {
            organization: OrganizationId::new(organization).unwrap(),
            principal: PrincipalId::new(principal).unwrap(),
        }
    }

    fn owned_by(organization: &str, subject: OwnerRef) -> Owner {
        Owner::new(OrganizationId::new(organization).unwrap(), subject)
    }

    fn read(reader: GithubReader, owner: Owner, holds_sign_in: bool) -> PolicyAnswer {
        CedarIssuePolicyEvaluator::new()
            .unwrap()
            .read_github(GithubReadFacts {
                reader,
                owner,
                holds_sign_in,
            })
            .unwrap()
    }

    #[test]
    fn only_a_person_in_the_owner_who_holds_the_sign_in_reads_github() {
        let own = || owned_by("org", OwnerRef::Person(PrincipalId::new("p").unwrap()));
        assert_eq!(
            read(person("org", "p"), own(), true),
            PolicyAnswer::Permit {
                policy_ids: Box::new(["issue.person.readGithub".into()])
            }
        );
        assert!(!permitted(&read(person("org", "p"), own(), false)));
        assert_eq!(
            read(GithubReader::Thread, own(), true),
            PolicyAnswer::Deny {
                policy_ids: Box::new(["issue.thread.readGithub".into()])
            }
        );
        assert!(!permitted(&read(GithubReader::Thread, own(), false)));
    }

    #[test]
    fn a_person_outside_the_owner_or_its_organization_never_reads_github() {
        let p = || OwnerRef::Person(PrincipalId::new("p").unwrap());
        let group = || OwnerRef::Group(GroupId::new("g").unwrap());
        for (reader, owner) in [
            (person("org", "q"), owned_by("org", p())),
            (person("other", "p"), owned_by("org", p())),
            (person("org", "p"), owned_by("other", p())),
            (person("org", "p"), owned_by("org", group())),
        ] {
            assert_eq!(
                read(reader, owner, true),
                PolicyAnswer::Deny {
                    policy_ids: Box::new([])
                }
            );
        }
    }

    #[test]
    fn an_owner_id_that_needs_quoting_stays_one_entity() {
        let odd = OwnerRef::Person(PrincipalId::new("p\"::x").unwrap());
        let PolicyAnswer::Permit { .. } = read(person("org", "p\"::x"), owned_by("org", odd), true)
        else {
            panic!("the owner's own person was refused");
        };
    }
}
