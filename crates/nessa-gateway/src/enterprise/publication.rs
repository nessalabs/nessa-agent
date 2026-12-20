use nessa_auth::application::org_publication::{OrganizationSnapshot, RegistryPerson};
use nessa_auth::domain::{
    DirectoryListing, DomainError, GroupId, OrganizationId, OrganizationRule, PersonName,
    PrincipalId, MAX_PERSON_NAME_CHARS,
};
use nessa_enterprise::domain::{
    Binding, Directory, EnterpriseView, IdentitySource, Issuer, OrgKeys, OrgPolicy, OrgPublication,
    PersonId, PublicationParts, ShareSubject, Sharing, Subject,
};
use nessa_types::http_origin::HttpOrigin;
use std::collections::{BTreeMap, BTreeSet};

pub const UNNAMED_MEMBER: &str = "Member";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberBinding {
    pub principal: PrincipalId,
    pub binding: Binding,
    pub name: PersonName,
}

pub fn policy_of(rule: OrganizationRule) -> OrgPolicy {
    let sharing = |on| if on { Sharing::On } else { Sharing::Off };
    OrgPolicy {
        directory: match rule.directory {
            DirectoryListing::Listed => Directory::Listed,
            DirectoryListing::Hidden => Directory::Hidden,
        },
        sharing_out: sharing(rule.sharing_out),
        sharing_in: sharing(rule.sharing_in),
    }
}

pub fn rule_of(policy: OrgPolicy) -> OrganizationRule {
    OrganizationRule {
        directory: match policy.directory {
            Directory::Listed => DirectoryListing::Listed,
            Directory::Hidden => DirectoryListing::Hidden,
        },
        sharing_out: policy.sharing_out == Sharing::On,
        sharing_in: policy.sharing_in == Sharing::On,
    }
}

fn name_of(person: &RegistryPerson) -> Result<PersonName, DomainError> {
    if let Some(name) = &person.name {
        return Ok(name.clone());
    }
    let principal: String = person
        .principal
        .as_str()
        .chars()
        .take(MAX_PERSON_NAME_CHARS)
        .collect();
    PersonName::new(principal.trim().to_owned()).or_else(|_| PersonName::new(UNNAMED_MEMBER))
}

pub fn member_binding(
    identity: &IdentitySource,
    own: &OwnFacts,
    person: &RegistryPerson,
) -> Result<MemberBinding, DomainError> {
    let subject = match &person.sign_in {
        Some(sign_in) if sign_in.issuer == identity.issuer.as_str() => sign_in.subject.clone(),
        Some(_) => {
            return Err(DomainError::InvalidValue {
                field: "member sign-in",
                reason: "signed in under another issuer than the enterprise's",
            })
        }
        None if own.local_issuer.as_ref() == Some(&identity.issuer) => {
            person.principal.as_str().to_owned()
        }
        None => {
            return Err(DomainError::InvalidValue {
                field: "member sign-in",
                reason: "a member with no sign-in of the enterprise's issuer",
            })
        }
    };
    Ok(MemberBinding {
        principal: person.principal.clone(),
        binding: Binding {
            issuer: identity.issuer.clone(),
            client: identity.client.clone(),
            subject: Subject::new(subject)?,
        },
        name: name_of(person)?,
    })
}

pub fn listed_as_ours(
    view: &EnterpriseView,
    organization: &OrganizationId,
) -> BTreeMap<Binding, PersonId> {
    view.people()
        .iter()
        .filter(|person| {
            person.standing() != nessa_enterprise::domain::Standing::Removed
                && (view.is_member(person.id(), organization)
                    || view.is_carried(person.id())
                    || view.of_one())
        })
        .flat_map(|person| {
            person
                .bindings()
                .map(|binding| (binding.clone(), person.id().clone()))
        })
        .collect()
}

pub struct Members {
    pub listed: BTreeMap<PrincipalId, PersonId>,
    pub unlisted: Vec<MemberBinding>,
}

pub fn members_of(
    view: &EnterpriseView,
    organization: &OrganizationId,
    own: &OwnFacts,
    people: &[RegistryPerson],
) -> Members {
    let ours = listed_as_ours(view, organization);
    let mut members = Members {
        listed: BTreeMap::new(),
        unlisted: Vec::new(),
    };
    for person in people {
        if let Ok(person_id) = PersonId::new(person.principal.as_str()) {
            if let Some(view_person) = view.person(&person_id) {
                if view_person.standing() != nessa_enterprise::domain::Standing::Removed {
                    members.listed.insert(person.principal.clone(), person_id);
                }
                continue;
            }
        }
        let Ok(member) = member_binding(view.identity(), own, person) else {
            tracing::warn!("a member's sign-in does not make an enterprise binding");
            continue;
        };
        match ours.get(&member.binding) {
            Some(found) => {
                members.listed.insert(member.principal, found.clone());
            }
            None => members.unlisted.push(member),
        }
    }
    members
}

pub fn asked_teams(view: &EnterpriseView, organization: &OrganizationId) -> BTreeSet<GroupId> {
    view.offers()
        .iter()
        .filter_map(|offer| match &offer.subject {
            ShareSubject::Team {
                organization: owner,
                group,
            } if owner == organization => Some(group.clone()),
            ShareSubject::Team { .. } | ShareSubject::Person(_) => None,
        })
        .collect()
}

pub struct OwnFacts {
    pub keys: OrgKeys,
    pub origin: Option<HttpOrigin>,
    pub local_issuer: Option<Issuer>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Content {
    pub policy: Option<OrgPolicy>,
    pub members: BTreeSet<PersonId>,
    pub admins: BTreeSet<PersonId>,
    pub teams: BTreeMap<GroupId, nessa_auth::domain::GroupName>,
    pub team_members: BTreeMap<GroupId, BTreeSet<PersonId>>,
}

pub fn content_of(
    snapshot: &OrganizationSnapshot,
    people: &BTreeMap<PrincipalId, PersonId>,
    asked: &BTreeSet<GroupId>,
) -> Content {
    let person = |principal: &PrincipalId| people.get(principal).cloned();
    Content {
        policy: snapshot.rule.map(policy_of),
        members: snapshot
            .people
            .iter()
            .filter_map(|member| person(&member.principal))
            .collect(),
        admins: snapshot
            .people
            .iter()
            .filter(|member| member.admin)
            .filter_map(|member| person(&member.principal))
            .collect(),
        teams: snapshot
            .teams
            .iter()
            .map(|team| (team.group.clone(), team.name.clone()))
            .collect(),
        team_members: snapshot
            .teams
            .iter()
            .filter(|team| asked.contains(&team.group))
            .map(|team| {
                (
                    team.group.clone(),
                    team.members.iter().filter_map(person).collect(),
                )
            })
            .collect(),
    }
}

pub fn publication_of(
    organization: &OrganizationId,
    revision: u64,
    content: &Content,
    own: &OwnFacts,
) -> Result<OrgPublication, DomainError> {
    OrgPublication::new(PublicationParts {
        organization: organization.clone(),
        revision,
        policy: content.policy,
        members: content.members.clone(),
        admins: content.admins.clone(),
        teams: content.teams.clone(),
        team_members: content.team_members.clone(),
        needs: BTreeSet::new(),
        keys: own.keys.clone(),
        origin: own.origin.clone(),
    })
}
