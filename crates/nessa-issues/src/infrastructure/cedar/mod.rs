use crate::application::{
    BoardFacts, GithubReadFacts, GithubReader, IssuePolicyEvaluator, PolicyAnswer,
    PolicyUnavailable, ThreadAction, ThreadFacts,
};
use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityUid, PolicySet, Request,
    RestrictedExpression, Schema, ValidationMode, Validator,
};
use nessa_auth::application::{group_admin::GroupClosureReader, ports::AccessError};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_auth::domain::{Owner, OwnerRef};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidPolicies;

pub struct CedarIssuePolicyEvaluator {
    schema: Schema,
    policies: PolicySet,
    groups: Option<Arc<dyn GroupClosureReader>>,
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
        Ok(Self {
            schema,
            policies,
            groups: None,
        })
    }

    /// Read each person's group closure from `groups` for every question
    /// about a group's issues. Without it a person is in no group.
    #[must_use]
    pub fn with_groups(mut self, groups: Arc<dyn GroupClosureReader>) -> Self {
        self.groups = Some(groups);
        self
    }

    /// The person entity, a member of their own owner and, when `owner` is a
    /// group in their organization, of every group in their closure now.
    fn person(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        owner: &Owner,
    ) -> Result<Vec<Entity>, PolicyUnavailable> {
        let own = owner_uid(&OwnerRef::Person(principal.clone()))?;
        let mut parents = HashSet::from([own]);
        if matches!(owner.subject(), OwnerRef::Group(_)) && owner.organization() == organization {
            if let Some(groups) = &self.groups {
                match groups.closure(organization, principal) {
                    Ok(closure) => {
                        for group in closure.groups {
                            parents.insert(owner_uid(&OwnerRef::Group(group))?);
                        }
                    }
                    Err(AccessError::Denied | AccessError::InactiveMembership) => {}
                    Err(_) => return Err(PolicyUnavailable),
                }
            }
        }
        let mut entities: Vec<Entity> = parents.iter().cloned().map(Entity::with_uid).collect();
        entities.push(
            Entity::new(
                named("Person", principal.as_str())?,
                self::organization(organization.as_str()),
                parents,
            )
            .map_err(|_| PolicyUnavailable)?,
        );
        Ok(entities)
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
        let principal = match &facts.reader {
            GithubReader::Person {
                organization: reader_organization,
                principal,
            } => {
                entities.extend(self.person(reader_organization, principal, &facts.owner)?);
                named("Person", principal.as_str())?
            }
            GithubReader::Thread => named("Thread", "caller")?,
        };
        with_owner(&mut entities, &facts.owner)?;
        self.decide(
            principal,
            "readGithub",
            json!({ "holdsSignIn": facts.holds_sign_in }),
            entities,
        )
    }

    fn use_board(&self, facts: BoardFacts) -> Result<PolicyAnswer, PolicyUnavailable> {
        let mut entities = vec![issue(&facts.owner)?];
        entities.extend(self.person(&facts.organization, &facts.principal, &facts.owner)?);
        with_owner(&mut entities, &facts.owner)?;
        self.decide(
            named("Person", facts.principal.as_str())?,
            "use",
            json!({}),
            entities,
        )
    }
}

/// The issue's owner as an entity, once.
fn with_owner(entities: &mut Vec<Entity>, owner: &Owner) -> Result<(), PolicyUnavailable> {
    let uid = owner_uid(owner.subject())?;
    if !entities.iter().any(|entity| entity.uid() == uid) {
        entities.push(Entity::with_uid(uid));
    }
    Ok(())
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

    struct InTeam;

    impl GroupClosureReader for InTeam {
        fn closure(
            &self,
            _: &OrganizationId,
            principal: &PrincipalId,
        ) -> Result<nessa_auth::application::group_admin::GroupClosure, AccessError> {
            match principal.as_str() {
                "p" => Ok(nessa_auth::application::group_admin::GroupClosure {
                    revision: 1,
                    groups: vec![GroupId::new("g").unwrap()],
                }),
                "broken" => Err(AccessError::Unavailable),
                _ => Err(AccessError::Denied),
            }
        }
    }

    #[test]
    fn a_person_uses_a_groups_issues_only_while_the_group_is_in_their_closure() {
        let policy = CedarIssuePolicyEvaluator::new()
            .unwrap()
            .with_groups(Arc::new(InTeam));
        let board = |who: &str, owner: Owner| {
            policy.use_board(BoardFacts {
                organization: OrganizationId::new("org").unwrap(),
                principal: PrincipalId::new(who).unwrap(),
                owner,
            })
        };
        let group = |id: &str| OwnerRef::Group(GroupId::new(id).unwrap());
        let permitted = |answer: Result<PolicyAnswer, PolicyUnavailable>| {
            matches!(answer, Ok(PolicyAnswer::Permit { .. }))
        };
        assert!(permitted(board("p", owned_by("org", group("g")))));
        assert!(!permitted(board("p", owned_by("org", group("h")))));
        assert!(!permitted(board("p", owned_by("other", group("g")))));
        assert!(!permitted(board("q", owned_by("org", group("g")))));
        assert_eq!(
            board("broken", owned_by("org", group("g"))),
            Err(PolicyUnavailable)
        );
        assert!(permitted(board(
            "broken",
            owned_by("org", OwnerRef::Person(PrincipalId::new("broken").unwrap()))
        )));
        let read = policy.read_github(GithubReadFacts {
            reader: GithubReader::Person {
                organization: OrganizationId::new("org").unwrap(),
                principal: PrincipalId::new("p").unwrap(),
            },
            owner: owned_by("org", group("g")),
            holds_sign_in: true,
        });
        assert!(permitted(read));
    }
}
