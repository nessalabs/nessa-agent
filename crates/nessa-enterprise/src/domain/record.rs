use super::publication::{OrgKeys, OrgPublication, ShareSubject};
use super::values::{
    Binding, EnterpriseId, EnterpriseName, FeedCursor, IdentitySource, InviteId, Milliseconds,
    OrgName, OrgPolicy, OrgState, PersonId, ProviderRole, Revision, Standing, VerifiedEmail,
};
use nessa_auth::domain::org_statement::CLOCK_SKEW_MS;
use nessa_auth::{domain::OrganizationId, domain::PersonName};
use nessa_types::http_origin::HttpOrigin;
use std::collections::{BTreeMap, BTreeSet};

pub const LEAVE_MARGIN_MS: u64 = 2 * CLOCK_SKEW_MS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderListing {
    Awaited,
    Listed,
    Delisted,
}

impl ProviderListing {
    pub const fn observed(self, listed: bool) -> Self {
        match (self, listed) {
            (_, true) => Self::Listed,
            (Self::Awaited, false) => Self::Awaited,
            (Self::Listed | Self::Delisted, false) => Self::Delisted,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersonRecord {
    pub(crate) id: PersonId,
    pub(crate) bindings: BTreeSet<Binding>,
    pub(crate) provider_listing: ProviderListing,
    pub(crate) provider_role: Option<ProviderRole>,
    pub(crate) provider_email: Option<VerifiedEmail>,
    pub(crate) provider_name: PersonName,
    pub(crate) admin_standing: Standing,
    pub(crate) admin_name: Option<PersonName>,
    pub(crate) changed_at: Revision,
}

impl PersonRecord {
    pub fn from_parts(
        id: PersonId,
        bindings: BTreeSet<Binding>,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
        standing: Standing,
        changed_at: Revision,
    ) -> Self {
        Self {
            id,
            bindings,
            provider_listing: ProviderListing::Listed,
            provider_role: None,
            provider_email: email,
            provider_name: display_name,
            admin_standing: standing,
            admin_name: None,
            changed_at,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_split_parts(
        id: PersonId,
        bindings: BTreeSet<Binding>,
        provider_listing: ProviderListing,
        provider_role: Option<ProviderRole>,
        provider_email: Option<VerifiedEmail>,
        provider_name: PersonName,
        admin_standing: Standing,
        admin_name: Option<PersonName>,
        changed_at: Revision,
    ) -> Self {
        Self {
            id,
            bindings,
            provider_listing,
            provider_role,
            provider_email,
            provider_name,
            admin_standing,
            admin_name,
            changed_at,
        }
    }

    pub fn id(&self) -> &PersonId {
        &self.id
    }

    pub fn bindings(&self) -> impl Iterator<Item = &Binding> {
        self.bindings.iter()
    }

    pub fn provider_listing(&self) -> ProviderListing {
        self.provider_listing
    }

    pub fn provider_role(&self) -> Option<ProviderRole> {
        self.provider_role
    }

    pub fn provider_email(&self) -> Option<&VerifiedEmail> {
        self.provider_email.as_ref()
    }

    pub fn provider_name(&self) -> &PersonName {
        &self.provider_name
    }

    pub fn admin_standing(&self) -> Standing {
        self.admin_standing
    }

    pub fn admin_name(&self) -> Option<&PersonName> {
        self.admin_name.as_ref()
    }

    pub fn email(&self) -> Option<&VerifiedEmail> {
        self.provider_email.as_ref()
    }

    pub fn display_name(&self) -> &PersonName {
        self.admin_name.as_ref().unwrap_or(&self.provider_name)
    }

    pub fn standing(&self) -> Standing {
        match self.admin_standing {
            Standing::Removed => Standing::Removed,
            Standing::Suspended => Standing::Suspended,
            Standing::Active => match self.provider_listing {
                ProviderListing::Listed => Standing::Active,
                ProviderListing::Awaited | ProviderListing::Delisted => Standing::Suspended,
            },
        }
    }

    pub fn awaits_listing(&self) -> bool {
        self.admin_standing == Standing::Active && self.provider_listing == ProviderListing::Awaited
    }

    pub fn changed_at(&self) -> Revision {
        self.changed_at
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrgRow {
    pub(crate) organization: OrganizationId,
    pub(crate) name: OrgName,
    pub(crate) keys: OrgKeys,
    pub(crate) origin: Option<HttpOrigin>,
    pub(crate) state: OrgState,
    pub(crate) leave_due_at_ms: Option<Milliseconds>,
}

impl OrgRow {
    pub fn leave_due_at_ms(&self) -> Option<Milliseconds> {
        self.leave_due_at_ms
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn name(&self) -> &OrgName {
        &self.name
    }

    pub fn keys(&self) -> &OrgKeys {
        &self.keys
    }

    pub fn origin(&self) -> Option<&HttpOrigin> {
        self.origin.as_ref()
    }

    pub fn state(&self) -> OrgState {
        self.state
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InviteState {
    Open,
    Used,
    Withdrawn,
}

impl InviteState {
    pub const ALL: [Self; 3] = [Self::Open, Self::Used, Self::Withdrawn];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Used => "used",
            Self::Withdrawn => "withdrawn",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InviteStatus {
    Open,
    Used,
    Withdrawn,
    Expired,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Invite {
    pub(crate) id: InviteId,
    pub(crate) organization_name: OrgName,
    pub(crate) issued_by: Option<PersonId>,
    pub(crate) expires_at_ms: u64,
    pub(crate) state: InviteState,
}

impl Invite {
    pub fn id(&self) -> &InviteId {
        &self.id
    }

    pub fn organization_name(&self) -> &OrgName {
        &self.organization_name
    }

    pub fn issued_by(&self) -> Option<&PersonId> {
        self.issued_by.as_ref()
    }

    pub fn expires_at_ms(&self) -> u64 {
        self.expires_at_ms
    }

    pub fn status(&self, now_ms: u64) -> InviteStatus {
        match self.state {
            InviteState::Used => InviteStatus::Used,
            InviteState::Withdrawn => InviteStatus::Withdrawn,
            InviteState::Open if now_ms >= self.expires_at_ms => InviteStatus::Expired,
            InviteState::Open => InviteStatus::Open,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Admins {
    FirstToJoin,
    Named(BTreeSet<PersonId>),
    OfOrganization(OrganizationId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Recovery {
    pub(crate) organization: OrganizationId,
    pub(crate) person: PersonId,
    pub(crate) at_revision: Revision,
    pub(crate) requested_by: PersonId,
}

impl Recovery {
    pub fn from_parts(
        organization: OrganizationId,
        person: PersonId,
        at_revision: Revision,
        requested_by: PersonId,
    ) -> Self {
        Self {
            organization,
            person,
            at_revision,
            requested_by,
        }
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn person(&self) -> &PersonId {
        &self.person
    }

    pub fn at_revision(&self) -> Revision {
        self.at_revision
    }

    pub fn requested_by(&self) -> &PersonId {
        &self.requested_by
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryState {
    pub cursor: Option<FeedCursor>,
    pub resynced_at_ms: Option<Milliseconds>,
    pub caught_up: bool,
}

impl Default for DirectoryState {
    fn default() -> Self {
        Self {
            cursor: None,
            resynced_at_ms: None,
            caught_up: true,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnterpriseRecord {
    pub(crate) id: EnterpriseId,
    pub(crate) name: EnterpriseName,
    pub(crate) admins: Admins,
    pub(crate) revision: Revision,
    pub(crate) identity: IdentitySource,
    pub(crate) directory: DirectoryState,
    pub(crate) policy: OrgPolicy,
    pub(crate) orgs: BTreeMap<OrganizationId, OrgRow>,
    pub(crate) invites: BTreeMap<InviteId, Invite>,
    pub(crate) people: BTreeMap<PersonId, PersonRecord>,
    pub(crate) publications: BTreeMap<OrganizationId, OrgPublication>,
    pub(crate) offers: BTreeMap<(OrganizationId, ShareSubject), u64>,
    pub(crate) withdrawn: BTreeMap<(OrganizationId, ShareSubject), u64>,
    pub(crate) recoveries: BTreeMap<OrganizationId, Recovery>,
    pub(crate) carry: BTreeMap<OrganizationId, BTreeSet<PersonId>>,
}

pub struct ServedEnterprise {
    pub id: EnterpriseId,
    pub name: EnterpriseName,
    pub identity: IdentitySource,
    pub founder: Option<Founder>,
}

pub struct Founder {
    pub person: PersonId,
    pub binding: Binding,
    pub email: Option<VerifiedEmail>,
    pub display_name: PersonName,
}

pub struct EnterpriseOfOne {
    pub id: EnterpriseId,
    pub name: EnterpriseName,
    pub identity: IdentitySource,
    pub organization: OrganizationId,
    pub organization_name: OrgName,
    pub keys: OrgKeys,
    pub origin: Option<HttpOrigin>,
}

impl EnterpriseRecord {
    pub fn served(start: ServedEnterprise) -> Self {
        let founder = start.founder.map(|founder| {
            PersonRecord::from_parts(
                founder.person,
                BTreeSet::from([founder.binding]),
                founder.email,
                founder.display_name,
                Standing::Active,
                Revision::FIRST,
            )
        });
        let admins = match &founder {
            Some(founder) => Admins::Named(BTreeSet::from([founder.id().clone()])),
            None => Admins::FirstToJoin,
        };
        Self {
            id: start.id,
            name: start.name,
            admins,
            revision: Revision::FIRST,
            identity: start.identity,
            directory: DirectoryState::default(),
            policy: OrgPolicy::OPEN,
            orgs: BTreeMap::new(),
            invites: BTreeMap::new(),
            people: founder
                .into_iter()
                .map(|founder| (founder.id().clone(), founder))
                .collect(),
            publications: BTreeMap::new(),
            offers: BTreeMap::new(),
            withdrawn: BTreeMap::new(),
            recoveries: BTreeMap::new(),
            carry: BTreeMap::new(),
        }
    }

    pub fn of_one(start: EnterpriseOfOne) -> Self {
        let row = OrgRow {
            organization: start.organization.clone(),
            name: start.organization_name,
            keys: start.keys,
            origin: start.origin,
            state: OrgState::Joined,
            leave_due_at_ms: None,
        };
        Self {
            id: start.id,
            name: start.name,
            admins: Admins::OfOrganization(start.organization.clone()),
            revision: Revision::FIRST,
            identity: start.identity,
            directory: DirectoryState::default(),
            policy: OrgPolicy::OPEN,
            orgs: BTreeMap::from([(start.organization, row)]),
            invites: BTreeMap::new(),
            people: BTreeMap::new(),
            publications: BTreeMap::new(),
            offers: BTreeMap::new(),
            withdrawn: BTreeMap::new(),
            recoveries: BTreeMap::new(),
            carry: BTreeMap::new(),
        }
    }

    pub(crate) fn left_alone(
        served: &EnterpriseRecord,
        id: &EnterpriseId,
        mut row: OrgRow,
        publication: Option<OrgPublication>,
        carried: &BTreeSet<PersonId>,
    ) -> Self {
        let organization = row.organization.clone();
        row.state = OrgState::Joined;
        let publication = publication.map(|kept| kept.with_needs(BTreeSet::new()));
        let people: BTreeMap<PersonId, PersonRecord> = carried
            .iter()
            .filter_map(|person| served.people.get(person))
            .map(|found| {
                (
                    found.id.clone(),
                    PersonRecord {
                        changed_at: Revision::FIRST,
                        ..found.clone()
                    },
                )
            })
            .collect();
        Self {
            id: id.clone(),
            name: EnterpriseName::from(&row.name),
            admins: Admins::OfOrganization(organization.clone()),
            revision: Revision::FIRST,
            identity: served.identity.clone(),
            directory: DirectoryState::default(),
            policy: OrgPolicy::OPEN,
            orgs: BTreeMap::from([(organization.clone(), row)]),
            invites: BTreeMap::new(),
            people,
            publications: publication
                .map(|kept| BTreeMap::from([(organization, kept)]))
                .unwrap_or_default(),
            offers: BTreeMap::new(),
            withdrawn: BTreeMap::new(),
            recoveries: BTreeMap::new(),
            carry: BTreeMap::new(),
        }
    }

    pub fn id(&self) -> &EnterpriseId {
        &self.id
    }

    pub fn name(&self) -> &EnterpriseName {
        &self.name
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }

    pub fn identity(&self) -> &IdentitySource {
        &self.identity
    }

    pub fn default_policy(&self) -> OrgPolicy {
        self.policy
    }

    pub fn is_of_one(&self) -> bool {
        matches!(self.admins, Admins::OfOrganization(_))
    }

    pub fn admins(&self) -> BTreeSet<PersonId> {
        match &self.admins {
            Admins::FirstToJoin => BTreeSet::new(),
            Admins::Named(named) => named.clone(),
            Admins::OfOrganization(organization) => self
                .publications
                .get(organization)
                .map(|publication| publication.admins.clone())
                .unwrap_or_default(),
        }
    }

    pub fn active_admins(&self) -> BTreeSet<PersonId> {
        self.admins()
            .into_iter()
            .filter(|person| self.standing(person) == Some(Standing::Active))
            .collect()
    }

    pub fn org(&self, organization: &OrganizationId) -> Option<&OrgRow> {
        self.orgs.get(organization)
    }

    pub fn orgs(&self) -> impl Iterator<Item = &OrgRow> {
        self.orgs.values()
    }

    pub fn org_state(&self, organization: &OrganizationId) -> Option<OrgState> {
        self.orgs.get(organization).map(OrgRow::state)
    }

    pub fn is_joined(&self, organization: &OrganizationId) -> bool {
        self.org_state(organization) == Some(OrgState::Joined)
    }

    pub fn holds(&self, organization: &OrganizationId) -> bool {
        matches!(
            self.org_state(organization),
            Some(OrgState::Joined | OrgState::Leaving)
        )
    }

    pub fn invite(&self, invite: &InviteId) -> Option<&Invite> {
        self.invites.get(invite)
    }

    pub fn open_invite_by_ref(&self, invite_ref: &super::InviteRef) -> Option<&Invite> {
        self.invites.values().find(|invite| {
            invite.state == InviteState::Open && super::InviteRef::of(&invite.id) == *invite_ref
        })
    }

    pub fn person(&self, person: &PersonId) -> Option<&PersonRecord> {
        self.people.get(person)
    }

    pub fn people(&self) -> impl Iterator<Item = &PersonRecord> {
        self.people.values()
    }

    pub fn standing(&self, person: &PersonId) -> Option<Standing> {
        self.people.get(person).map(PersonRecord::standing)
    }

    pub fn resolve(&self, binding: &Binding) -> Option<&PersonRecord> {
        self.people
            .values()
            .find(|person| person.bindings.contains(binding))
    }

    pub fn publication(&self, organization: &OrganizationId) -> Option<&OrgPublication> {
        self.publications.get(organization)
    }

    pub fn policy_of(&self, organization: &OrganizationId) -> OrgPolicy {
        self.publications
            .get(organization)
            .and_then(|publication| publication.policy)
            .unwrap_or(self.policy)
    }

    pub fn members_of(&self, organization: &OrganizationId) -> BTreeSet<PersonId> {
        self.publications
            .get(organization)
            .map(|publication| publication.members.clone())
            .unwrap_or_default()
    }

    pub fn offer(&self, resource_org: &OrganizationId, subject: &ShareSubject) -> Option<u64> {
        self.offers
            .get(&(resource_org.clone(), subject.clone()))
            .copied()
    }

    pub fn withdrawn(&self, resource_org: &OrganizationId, subject: &ShareSubject) -> Option<u64> {
        self.withdrawn
            .get(&(resource_org.clone(), subject.clone()))
            .copied()
    }

    pub fn withdrawals(&self) -> impl Iterator<Item = (&OrganizationId, &ShareSubject, u64)> {
        self.withdrawn
            .iter()
            .map(|((organization, subject), mark)| (organization, subject, *mark))
    }

    pub fn offers(&self) -> impl Iterator<Item = (&OrganizationId, &ShareSubject, u64)> {
        self.offers
            .iter()
            .map(|((organization, subject), revision)| (organization, subject, *revision))
    }

    pub fn recovery(&self, organization: &OrganizationId) -> Option<&Recovery> {
        self.recoveries.get(organization)
    }

    pub fn carry_of(&self, organization: &OrganizationId) -> BTreeSet<PersonId> {
        self.carry.get(organization).cloned().unwrap_or_default()
    }

    pub fn directory(&self) -> &DirectoryState {
        &self.directory
    }

    pub fn directory_caught_up(&self) -> bool {
        !self.identity.membership.has_follower() || self.directory.caught_up
    }
}
