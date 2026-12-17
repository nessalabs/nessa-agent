use super::record::EnterpriseRecord;
use super::values::{OrgPolicy, PersonId};
use nessa_auth::domain::org_statement::MAX_ORG_KEYS;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{DomainError, GroupId, GroupName, OrganizationId};
use nessa_types::http_origin::HttpOrigin;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_PUBLISHED_PEOPLE: usize = 10_000;
pub const MAX_PUBLISHED_TEAMS: usize = 1_000;
pub const MAX_NEEDS: usize = 10_000;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ShareSubject {
    Person(PersonId),
    Team {
        organization: OrganizationId,
        group: GroupId,
    },
}

impl ShareSubject {
    pub fn is_team_of(&self, organization: &OrganizationId) -> bool {
        matches!(self, Self::Team { organization: owner, .. } if owner == organization)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrgKeys(Vec<DeviceKey>);

impl OrgKeys {
    pub fn new(keys: Vec<DeviceKey>) -> Result<Self, DomainError> {
        let distinct: BTreeSet<_> = keys.iter().map(DeviceKey::bytes).collect();
        if keys.is_empty() || keys.len() > MAX_ORG_KEYS || distinct.len() != keys.len() {
            return Err(DomainError::InvalidValue {
                field: "organization keys",
                reason: "must be 1 to 4 distinct keys",
            });
        }
        Ok(Self(keys))
    }

    pub fn keys(&self) -> &[DeviceKey] {
        &self.0
    }

    pub fn contains(&self, key: &DeviceKey) -> bool {
        self.0.contains(key)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrgPublication {
    pub(crate) organization: OrganizationId,
    pub(crate) revision: u64,
    pub(crate) policy: Option<OrgPolicy>,
    pub(crate) members: BTreeSet<PersonId>,
    pub(crate) admins: BTreeSet<PersonId>,
    pub(crate) teams: BTreeMap<GroupId, GroupName>,
    pub(crate) team_members: BTreeMap<GroupId, BTreeSet<PersonId>>,
    pub(crate) needs: BTreeSet<ShareSubject>,
    pub(crate) keys: OrgKeys,
    pub(crate) origin: Option<HttpOrigin>,
}

pub struct PublicationParts {
    pub organization: OrganizationId,
    pub revision: u64,
    pub policy: Option<OrgPolicy>,
    pub members: BTreeSet<PersonId>,
    pub admins: BTreeSet<PersonId>,
    pub teams: BTreeMap<GroupId, GroupName>,
    pub team_members: BTreeMap<GroupId, BTreeSet<PersonId>>,
    pub needs: BTreeSet<ShareSubject>,
    pub keys: OrgKeys,
    pub origin: Option<HttpOrigin>,
}

impl OrgPublication {
    pub fn new(parts: PublicationParts) -> Result<Self, DomainError> {
        let invalid = |reason| {
            Err(DomainError::InvalidValue {
                field: "organization publication",
                reason,
            })
        };
        if parts.revision == 0 {
            return invalid("revision must be at least 1");
        }
        if parts.members.len() > MAX_PUBLISHED_PEOPLE
            || parts.teams.len() > MAX_PUBLISHED_TEAMS
            || parts.needs.len() > MAX_NEEDS
        {
            return invalid("over a published bound");
        }
        if !parts.admins.is_subset(&parts.members) {
            return invalid("every admin must be a member");
        }
        for (group, members) in &parts.team_members {
            if !parts.teams.contains_key(group) || !members.is_subset(&parts.members) {
                return invalid("team members must name a published team and its members");
            }
        }
        if parts.needs.iter().any(|need| {
            matches!(need, ShareSubject::Team { organization, .. } if *organization == parts.organization)
        }) {
            return invalid("an organization does not need its own teams");
        }
        Ok(Self {
            organization: parts.organization,
            revision: parts.revision,
            policy: parts.policy,
            members: parts.members,
            admins: parts.admins,
            teams: parts.teams,
            team_members: parts.team_members,
            needs: parts.needs,
            keys: parts.keys,
            origin: parts.origin,
        })
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn policy(&self) -> Option<OrgPolicy> {
        self.policy
    }

    pub fn members(&self) -> &BTreeSet<PersonId> {
        &self.members
    }

    pub fn admins(&self) -> &BTreeSet<PersonId> {
        &self.admins
    }

    pub fn teams(&self) -> &BTreeMap<GroupId, GroupName> {
        &self.teams
    }

    pub fn team_members(&self) -> &BTreeMap<GroupId, BTreeSet<PersonId>> {
        &self.team_members
    }

    pub fn needs(&self) -> &BTreeSet<ShareSubject> {
        &self.needs
    }

    pub fn keys(&self) -> &OrgKeys {
        &self.keys
    }

    pub fn origin(&self) -> Option<&HttpOrigin> {
        self.origin.as_ref()
    }

    pub(crate) fn for_organization(&self, organization: &OrganizationId) -> Self {
        Self {
            organization: organization.clone(),
            ..self.clone()
        }
    }

    pub(crate) fn with_needs(&self, needs: BTreeSet<ShareSubject>) -> Self {
        Self {
            needs,
            ..self.clone()
        }
    }
}

pub fn accept_needs(
    record: &EnterpriseRecord,
    organization: &OrganizationId,
    needs: &BTreeSet<ShareSubject>,
) -> BTreeSet<ShareSubject> {
    needs
        .iter()
        .filter(|need| record.offer(organization, need).is_some())
        .cloned()
        .collect()
}
