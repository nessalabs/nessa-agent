use super::publication::{
    accept_needs, OrgKeys, OrgPublication, ShareSubject, MAX_PUBLISHED_PEOPLE,
};
use super::record::{
    Admins, DirectoryState, EnterpriseRecord, Invite, InviteState, InviteStatus, OrgRow,
    PersonRecord, ProviderListing, Recovery, LEAVE_MARGIN_MS,
};
use super::values::{
    AdminSet, Binding, EnterpriseId, FeedCursor, IdentitySource, InviteId, Milliseconds, OrgName,
    OrgPolicy, OrgState, PersonId, ProviderRole, Revision, Standing, VerifiedEmail,
};
use nessa_auth::{domain::DomainError, domain::OrganizationId, domain::PersonName};
use nessa_types::http_origin::HttpOrigin;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JoiningPerson {
    pub person: PersonId,
    pub binding: Binding,
    pub standing: Standing,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct JoiningPeople(Vec<JoiningPerson>);

impl JoiningPeople {
    pub fn new(people: Vec<JoiningPerson>) -> Result<Self, DomainError> {
        let invalid = |reason| {
            Err(DomainError::InvalidValue {
                field: "joining people",
                reason,
            })
        };
        if people.len() > MAX_PUBLISHED_PEOPLE {
            return invalid("too many people");
        }
        let distinct: BTreeSet<&PersonId> = people.iter().map(|joining| &joining.person).collect();
        if distinct.len() != people.len() {
            return invalid("each person joins once");
        }
        Ok(Self(people))
    }

    pub fn iter(&self) -> std::slice::Iter<'_, JoiningPerson> {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a JoiningPeople {
    type Item = &'a JoiningPerson;
    type IntoIter = std::slice::Iter<'a, JoiningPerson>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Acceptance {
    pub invite: InviteId,
    pub enterprise: EnterpriseId,
    pub organization: OrganizationId,
    pub current_enterprise: EnterpriseId,
    pub keys: OrgKeys,
    pub origin: Option<HttpOrigin>,
    pub people: JoiningPeople,
    pub accepted_by: PersonId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OrgHolder {
    Alone {
        of_one: EnterpriseId,
        people: BTreeMap<PersonId, Standing>,
    },
    Held {
        by: EnterpriseId,
    },
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    Invite {
        invite: InviteId,
        organization_name: OrgName,
        expires_at_ms: Milliseconds,
    },
    WithdrawInvite {
        invite: InviteId,
    },
    Join {
        acceptance: Acceptance,
    },
    Leave {
        organization: OrganizationId,
    },
    RemoveOrg {
        organization: OrganizationId,
    },
    FinishLeave {
        organization: OrganizationId,
        next_of_one: EnterpriseId,
    },
    SetPolicy {
        policy: OrgPolicy,
    },
    SetIdentity {
        identity: IdentitySource,
    },
    SetOwnIdentity {
        identity: IdentitySource,
    },
    SetAdmins {
        admins: AdminSet,
    },
    Bind {
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
        minted: PersonId,
    },
    Rename {
        person: PersonId,
        display_name: PersonName,
    },
    Suspend {
        person: PersonId,
    },
    Restore {
        person: PersonId,
    },
    Remove {
        person: PersonId,
    },
    RecoverAdmin {
        organization: OrganizationId,
        person: PersonId,
    },
    Offer {
        resource_org: OrganizationId,
        subject: ShareSubject,
        offer_revision: Revision,
    },
    WithdrawOffer {
        resource_org: OrganizationId,
        subject: ShareSubject,
        offer_revision: Revision,
    },
    Publish {
        publication: OrgPublication,
    },
    SyncPerson {
        binding: Binding,
        listed: bool,
        provider_role: Option<ProviderRole>,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
        cursor: Option<FeedCursor>,
        minted: PersonId,
    },
    Resync {
        listed: Vec<ListedPerson>,
        cursor: Option<FeedCursor>,
        taken_at_ms: Milliseconds,
    },
    SetDirectoryCaughtUp {
        caught_up: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListedPerson {
    pub binding: Binding,
    pub provider_role: Option<ProviderRole>,
    pub email: Option<VerifiedEmail>,
    pub display_name: PersonName,
    pub minted: PersonId,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Action {
    Invite,
    WithdrawInvite,
    Join,
    Leave,
    RemoveOrg,
    FinishLeave,
    SetPolicy,
    SetIdentity,
    SetOwnIdentity,
    SetAdmins,
    Bind,
    Rename,
    Suspend,
    Restore,
    Remove,
    RecoverAdmin,
    Offer,
    WithdrawOffer,
    Publish,
    SyncPerson,
    Resync,
    SetDirectoryCaughtUp,
}

impl Action {
    pub const ALL: [Self; 22] = [
        Self::Invite,
        Self::WithdrawInvite,
        Self::Join,
        Self::Leave,
        Self::RemoveOrg,
        Self::FinishLeave,
        Self::SetPolicy,
        Self::SetIdentity,
        Self::SetOwnIdentity,
        Self::SetAdmins,
        Self::Bind,
        Self::Rename,
        Self::Suspend,
        Self::Restore,
        Self::Remove,
        Self::RecoverAdmin,
        Self::Offer,
        Self::WithdrawOffer,
        Self::Publish,
        Self::SyncPerson,
        Self::Resync,
        Self::SetDirectoryCaughtUp,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Invite => "invite",
            Self::WithdrawInvite => "withdrawInvite",
            Self::Join => "join",
            Self::Leave => "leave",
            Self::RemoveOrg => "removeOrg",
            Self::FinishLeave => "finishLeave",
            Self::SetPolicy => "setPolicy",
            Self::SetIdentity => "setIdentity",
            Self::SetOwnIdentity => "setOwnIdentity",
            Self::SetAdmins => "setAdmins",
            Self::Bind => "bind",
            Self::Rename => "rename",
            Self::Suspend => "suspend",
            Self::Restore => "restore",
            Self::Remove => "remove",
            Self::RecoverAdmin => "recoverAdmin",
            Self::Offer => "offer",
            Self::WithdrawOffer => "withdrawOffer",
            Self::Publish => "publish",
            Self::SyncPerson => "syncPerson",
            Self::Resync => "resync",
            Self::SetDirectoryCaughtUp => "setDirectoryCaughtUp",
        }
    }
}

impl Change {
    pub const fn action(&self) -> Action {
        match self {
            Self::Invite { .. } => Action::Invite,
            Self::WithdrawInvite { .. } => Action::WithdrawInvite,
            Self::Join { .. } => Action::Join,
            Self::Leave { .. } => Action::Leave,
            Self::RemoveOrg { .. } => Action::RemoveOrg,
            Self::FinishLeave { .. } => Action::FinishLeave,
            Self::SetPolicy { .. } => Action::SetPolicy,
            Self::SetIdentity { .. } => Action::SetIdentity,
            Self::SetOwnIdentity { .. } => Action::SetOwnIdentity,
            Self::SetAdmins { .. } => Action::SetAdmins,
            Self::Bind { .. } => Action::Bind,
            Self::Rename { .. } => Action::Rename,
            Self::Suspend { .. } => Action::Suspend,
            Self::Restore { .. } => Action::Restore,
            Self::Remove { .. } => Action::Remove,
            Self::RecoverAdmin { .. } => Action::RecoverAdmin,
            Self::Offer { .. } => Action::Offer,
            Self::WithdrawOffer { .. } => Action::WithdrawOffer,
            Self::Publish { .. } => Action::Publish,
            Self::SyncPerson { .. } => Action::SyncPerson,
            Self::Resync { .. } => Action::Resync,
            Self::SetDirectoryCaughtUp { .. } => Action::SetDirectoryCaughtUp,
        }
    }

    pub fn target_org(&self) -> Option<&OrganizationId> {
        match self {
            Self::Join { acceptance } => Some(&acceptance.organization),
            Self::Leave { organization }
            | Self::RemoveOrg { organization }
            | Self::FinishLeave { organization, .. }
            | Self::RecoverAdmin { organization, .. } => Some(organization),
            Self::Offer { resource_org, .. } | Self::WithdrawOffer { resource_org, .. } => {
                Some(resource_org)
            }
            Self::Publish { publication } => Some(&publication.organization),
            Self::Invite { .. }
            | Self::WithdrawInvite { .. }
            | Self::SetPolicy { .. }
            | Self::SetIdentity { .. }
            | Self::SetOwnIdentity { .. }
            | Self::SetAdmins { .. }
            | Self::Bind { .. }
            | Self::Rename { .. }
            | Self::Suspend { .. }
            | Self::Restore { .. }
            | Self::Remove { .. }
            | Self::SyncPerson { .. }
            | Self::Resync { .. }
            | Self::SetDirectoryCaughtUp { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Permission {
    pub allowed: bool,
    pub checked_at: Revision,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Actor {
    Person(PersonId),
    Organization(OrganizationId),
    Authority,
}

impl Actor {
    fn person(&self) -> Result<&PersonId, Refusal> {
        match self {
            Self::Person(person) => Ok(person),
            Self::Organization(_) | Self::Authority => Err(Refusal::NotPermitted),
        }
    }
}

pub struct ChangeFacts<'a> {
    pub actor: &'a Actor,
    pub permission: Permission,
    pub now_ms: u64,
    pub max_age_ms: u64,
    pub holder: &'a dyn Fn(&OrganizationId) -> OrgHolder,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Refusal {
    NotPermitted,
    EnterpriseOfOne,
    OrganizationNotFree,
    UnknownInvite,
    InviteSpent,
    InviteExpired,
    AcceptanceStale,
    IdentitySourceMismatch,
    NotJoined,
    NotLeaving,
    LeaveNotDue,
    UnknownPerson,
    PersonRemoved,
    PersonIdTaken,
    NotMember,
    LastEnterpriseAdmin,
    EnterpriseIdTaken,
    OrgKeysNotRotated,
    StandingRelaxed,
    RevisionExhausted,
}

impl Refusal {
    pub const ALL: [Self; 20] = [
        Self::NotPermitted,
        Self::EnterpriseOfOne,
        Self::OrganizationNotFree,
        Self::UnknownInvite,
        Self::InviteSpent,
        Self::InviteExpired,
        Self::AcceptanceStale,
        Self::IdentitySourceMismatch,
        Self::NotJoined,
        Self::NotLeaving,
        Self::LeaveNotDue,
        Self::UnknownPerson,
        Self::PersonRemoved,
        Self::PersonIdTaken,
        Self::NotMember,
        Self::LastEnterpriseAdmin,
        Self::EnterpriseIdTaken,
        Self::OrgKeysNotRotated,
        Self::StandingRelaxed,
        Self::RevisionExhausted,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotPermitted => "forbidden",
            Self::EnterpriseOfOne => "enterprise_of_one",
            Self::OrganizationNotFree => "org_already_in_enterprise",
            Self::UnknownInvite => "invite_unknown",
            Self::InviteSpent => "invite_spent",
            Self::InviteExpired => "invite_expired",
            Self::AcceptanceStale => "acceptance_stale",
            Self::IdentitySourceMismatch => "identity_source_mismatch",
            Self::NotJoined => "enterprise_not_joined",
            Self::NotLeaving => "org_not_leaving",
            Self::LeaveNotDue => "leave_not_due",
            Self::UnknownPerson => "person_unknown",
            Self::PersonRemoved => "person_removed",
            Self::PersonIdTaken => "person_id_taken",
            Self::NotMember => "person_not_member",
            Self::LastEnterpriseAdmin => "enterprise_last_admin",
            Self::EnterpriseIdTaken => "enterprise_id_taken",
            Self::OrgKeysNotRotated => "org_keys_not_rotated",
            Self::StandingRelaxed => "standing_relaxed",
            Self::RevisionExhausted => "revision_exhausted",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Commit {
    pub record: EnterpriseRecord,
    pub retire: Option<EnterpriseId>,
    pub create: Option<EnterpriseRecord>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Decision {
    Committed(Box<Commit>),
    Unchanged,
    Conflict,
    Refused(Refusal),
}

type Step = Result<Option<Commit>, Refusal>;

fn write(record: EnterpriseRecord) -> Step {
    Ok(Some(Commit {
        record,
        retire: None,
        create: None,
    }))
}

pub fn holder_among<'a>(
    organization: &OrganizationId,
    records: impl IntoIterator<Item = &'a EnterpriseRecord>,
) -> OrgHolder {
    let mut alone = None;
    for record in records {
        if !record.holds(organization) {
            continue;
        }
        if !record.is_of_one() {
            return OrgHolder::Held {
                by: record.id().clone(),
            };
        }
        alone = Some(OrgHolder::Alone {
            of_one: record.id().clone(),
            people: record
                .people()
                .map(|person| (person.id().clone(), person.admin_standing()))
                .collect(),
        });
    }
    alone.unwrap_or(OrgHolder::Unknown)
}

impl OrgHolder {
    pub fn enterprise(&self) -> Option<&EnterpriseId> {
        match self {
            Self::Held { by } => Some(by),
            Self::Alone { of_one, .. } => Some(of_one),
            Self::Unknown => None,
        }
    }
}

pub fn found(
    record: &EnterpriseRecord,
    holder: &dyn Fn(&OrganizationId) -> OrgHolder,
) -> Result<(), Refusal> {
    let held = record
        .orgs
        .values()
        .filter(|row| row.state != OrgState::Left)
        .any(|row| holder(&row.organization) != OrgHolder::Unknown);
    if held {
        return Err(Refusal::OrganizationNotFree);
    }
    Ok(())
}

pub fn decide(
    record: &EnterpriseRecord,
    expected: Revision,
    change: &Change,
    facts: &ChangeFacts<'_>,
) -> Decision {
    if expected != record.revision || facts.permission.checked_at != record.revision {
        return Decision::Conflict;
    }
    if !facts.permission.allowed {
        return Decision::Refused(Refusal::NotPermitted);
    }
    let mut draft = record.clone();
    draft.revision = record.revision.next().unwrap_or(record.revision);
    let step = match change {
        Change::Invite {
            invite,
            organization_name,
            expires_at_ms,
        } => invite_org(draft, invite, organization_name, expires_at_ms.get(), facts),
        Change::WithdrawInvite { invite } => withdraw_invite(draft, invite, facts.now_ms),
        Change::Join { acceptance } => join(draft, acceptance, facts),
        Change::Leave { organization } | Change::RemoveOrg { organization } => {
            start_leave(draft, organization, facts)
        }
        Change::FinishLeave {
            organization,
            next_of_one,
        } => finish_leave(draft, organization, next_of_one, facts.now_ms),
        Change::SetPolicy { policy } => set_policy(draft, *policy),
        Change::SetIdentity { identity } => set_identity(draft, identity),
        Change::SetOwnIdentity { identity } => set_own_identity(draft, identity),
        Change::SetAdmins { admins } => set_admins(draft, admins.people()),
        Change::Bind {
            binding,
            email,
            display_name,
            minted,
        } => bind(draft, binding, email, display_name, minted, facts.actor),
        Change::Rename {
            person,
            display_name,
        } => rename(draft, person, display_name),
        Change::Suspend { person } => set_standing(draft, person, Standing::Suspended),
        Change::Restore { person } => set_standing(draft, person, Standing::Active),
        Change::Remove { person } => set_standing(draft, person, Standing::Removed),
        Change::RecoverAdmin {
            organization,
            person,
        } => recover_admin(draft, organization, person, expected, facts),
        Change::Offer {
            resource_org,
            subject,
            offer_revision,
        } => offer(draft, resource_org, subject, offer_revision.get()),
        Change::WithdrawOffer {
            resource_org,
            subject,
            offer_revision,
        } => withdraw_offer(draft, resource_org, subject, offer_revision.get()),
        Change::Publish { publication } => publish(draft, publication),
        Change::SyncPerson {
            binding,
            listed,
            provider_role,
            email,
            display_name,
            cursor,
            minted,
        } => sync_person(
            draft,
            binding,
            *listed,
            *provider_role,
            email,
            display_name,
            cursor,
            minted,
        ),
        Change::Resync {
            listed,
            cursor,
            taken_at_ms,
        } => resync(draft, listed, cursor, *taken_at_ms),
        Change::SetDirectoryCaughtUp { caught_up } => set_directory_caught_up(draft, *caught_up),
    };
    match step {
        Ok(Some(_)) if record.revision.next().is_none() => {
            Decision::Refused(Refusal::RevisionExhausted)
        }
        Ok(Some(committed)) => Decision::Committed(Box::new(committed)),
        Ok(None) => Decision::Unchanged,
        Err(refusal) => Decision::Refused(refusal),
    }
}

pub(crate) fn open_invite(invite: Option<&Invite>, now_ms: u64) -> Result<&Invite, Refusal> {
    let invite = invite.ok_or(Refusal::UnknownInvite)?;
    match invite.status(now_ms) {
        InviteStatus::Open => Ok(invite),
        InviteStatus::Used | InviteStatus::Withdrawn => Err(Refusal::InviteSpent),
        InviteStatus::Expired => Err(Refusal::InviteExpired),
    }
}

fn invite_org(
    mut draft: EnterpriseRecord,
    invite: &InviteId,
    organization_name: &OrgName,
    expires_at_ms: u64,
    facts: &ChangeFacts<'_>,
) -> Step {
    let issued_by = match facts.actor {
        Actor::Person(person) => Some(person.clone()),
        Actor::Authority => None,
        Actor::Organization(_) => return Err(Refusal::NotPermitted),
    };
    if draft.is_of_one() {
        return Err(Refusal::EnterpriseOfOne);
    }
    if draft.invites.contains_key(invite) {
        return Err(Refusal::InviteSpent);
    }
    if expires_at_ms <= facts.now_ms {
        return Err(Refusal::InviteExpired);
    }
    draft.invites.insert(
        invite.clone(),
        Invite {
            id: invite.clone(),
            organization_name: organization_name.clone(),
            issued_by,
            expires_at_ms,
            state: InviteState::Open,
        },
    );
    write(draft)
}

fn set_policy(mut draft: EnterpriseRecord, policy: OrgPolicy) -> Step {
    if draft.is_of_one() {
        return Err(Refusal::EnterpriseOfOne);
    }
    if draft.policy == policy {
        return Ok(None);
    }
    draft.policy = policy;
    write(draft)
}

fn reconcile_disabled_follower(draft: &mut EnterpriseRecord) {
    if !draft.identity.membership.has_follower() {
        for person in draft.people.values_mut() {
            person.provider_listing = ProviderListing::Listed;
            person.provider_role = None;
        }
    }
}

fn set_identity(mut draft: EnterpriseRecord, identity: &IdentitySource) -> Step {
    if draft.is_of_one() {
        return Err(Refusal::EnterpriseOfOne);
    }
    if draft.identity == *identity {
        return Ok(None);
    }
    draft.identity = identity.clone();
    draft.directory = DirectoryState::default();
    reconcile_disabled_follower(&mut draft);
    write(draft)
}

fn set_own_identity(mut draft: EnterpriseRecord, identity: &IdentitySource) -> Step {
    if !draft.is_of_one() {
        return Err(Refusal::NotPermitted);
    }
    if draft.identity == *identity {
        return Ok(None);
    }
    draft.identity = identity.clone();
    draft.directory = DirectoryState::default();
    reconcile_disabled_follower(&mut draft);
    write(draft)
}

fn withdraw_invite(mut draft: EnterpriseRecord, invite: &InviteId, now_ms: u64) -> Step {
    if draft.is_of_one() {
        return Err(Refusal::EnterpriseOfOne);
    }
    open_invite(draft.invites.get(invite), now_ms)?;
    if let Some(found) = draft.invites.get_mut(invite) {
        found.state = InviteState::Withdrawn;
    }
    write(draft)
}

fn join(mut draft: EnterpriseRecord, acceptance: &Acceptance, facts: &ChangeFacts<'_>) -> Step {
    let organization = &acceptance.organization;
    let holder = (facts.holder)(organization);
    let (of_one, held_people) = match holder {
        OrgHolder::Held { .. } => return Err(Refusal::OrganizationNotFree),
        OrgHolder::Alone { of_one, people } => (Some(of_one), people),
        OrgHolder::Unknown => (None, BTreeMap::new()),
    };
    if draft.holds(organization) {
        return Err(Refusal::OrganizationNotFree);
    }
    let invite = open_invite(draft.invites.get(&acceptance.invite), facts.now_ms)?;
    let name = invite.organization_name.clone();
    if acceptance.enterprise != draft.id
        || of_one
            .as_ref()
            .is_some_and(|of_one| *of_one != acceptance.current_enterprise)
    {
        return Err(Refusal::AcceptanceStale);
    }
    let mut seen_bindings = BTreeSet::new();
    let mut to_adopt = Vec::new();
    for joining in &acceptance.people {
        if !draft.identity.holds(&joining.binding) || !seen_bindings.insert(&joining.binding) {
            return Err(Refusal::IdentitySourceMismatch);
        }
        match draft.resolve(&joining.binding) {
            Some(found) => {
                if found.id != joining.person {
                    return Err(Refusal::IdentitySourceMismatch);
                }
            }
            None => {
                if draft.people.contains_key(&joining.person) {
                    return Err(Refusal::IdentitySourceMismatch);
                }
                to_adopt.push(joining);
            }
        }
    }
    let listed: BTreeSet<&PersonId> = acceptance
        .people
        .iter()
        .map(|joining| &joining.person)
        .collect();
    if held_people.keys().any(|person| !listed.contains(person)) {
        return Err(Refusal::IdentitySourceMismatch);
    }
    let brought = |joining: &JoiningPerson| {
        held_people
            .get(&joining.person)
            .copied()
            .unwrap_or_else(|| joining.standing.min(Standing::Suspended))
    };
    let relaxed = acceptance.people.iter().any(|joining| {
        draft
            .people
            .get(&joining.person)
            .map(PersonRecord::admin_standing)
            .is_some_and(|here| here < brought(joining))
    });
    if relaxed {
        return Err(Refusal::StandingRelaxed);
    }
    let changed_at = draft.revision;
    let provider_listing = if draft.identity.membership.has_follower() {
        ProviderListing::Awaited
    } else {
        ProviderListing::Listed
    };
    let founder = (draft.admins == Admins::FirstToJoin).then_some(&acceptance.accepted_by);
    for joining in to_adopt {
        let standing = brought(joining);
        let listing = if founder == Some(&joining.person) {
            ProviderListing::Listed
        } else {
            provider_listing
        };
        draft.people.insert(
            joining.person.clone(),
            PersonRecord::from_split_parts(
                joining.person.clone(),
                BTreeSet::from([joining.binding.clone()]),
                listing,
                None,
                None,
                PersonName::unnamed(),
                standing,
                None,
                changed_at,
            ),
        );
    }
    if let Some(founder) = founder {
        if !listed.contains(founder) || draft.standing(founder) != Some(Standing::Active) {
            return Err(Refusal::AcceptanceStale);
        }
        draft.admins = Admins::Named(BTreeSet::from([founder.clone()]));
    }
    if let Some(found) = draft.invites.get_mut(&acceptance.invite) {
        found.state = InviteState::Used;
    }
    draft.publications.remove(organization);
    draft.recoveries.remove(organization);
    draft
        .carry
        .insert(organization.clone(), listed.into_iter().cloned().collect());
    draft.orgs.insert(
        organization.clone(),
        OrgRow {
            organization: organization.clone(),
            name,
            keys: acceptance.keys.clone(),
            origin: acceptance.origin.clone(),
            state: OrgState::Joined,
            leave_due_at_ms: None,
        },
    );
    Ok(Some(Commit {
        record: draft,
        retire: of_one,
        create: None,
    }))
}

fn joined_row<'a>(
    draft: &'a mut EnterpriseRecord,
    organization: &OrganizationId,
) -> Result<&'a mut OrgRow, Refusal> {
    match draft.orgs.get_mut(organization) {
        Some(row) if row.state == OrgState::Joined => Ok(row),
        _ => Err(Refusal::NotJoined),
    }
}

fn start_leave(
    mut draft: EnterpriseRecord,
    organization: &OrganizationId,
    facts: &ChangeFacts<'_>,
) -> Step {
    if draft.is_of_one() {
        return Err(Refusal::EnterpriseOfOne);
    }
    let current = draft
        .orgs
        .get(organization)
        .map(|row| nessa_enterprise_core::LeaveStatus {
            state: row.state,
            leave_due_at_ms: row.leave_due_at_ms.map(Milliseconds::into_core),
        });
    let due = match nessa_enterprise_core::decide_start_leave(
        current,
        facts.now_ms,
        facts.max_age_ms,
        LEAVE_MARGIN_MS,
    ) {
        nessa_enterprise_core::StartLeaveDecision::AlreadyLeaving => return Ok(None),
        nessa_enterprise_core::StartLeaveDecision::NotJoined => return Err(Refusal::NotJoined),
        nessa_enterprise_core::StartLeaveDecision::DueTimeOverflow => {
            return Err(Refusal::RevisionExhausted);
        }
        nessa_enterprise_core::StartLeaveDecision::Started { due_at_ms } => {
            Milliseconds::from_core(due_at_ms)
        }
    };
    let row = joined_row(&mut draft, organization)?;
    row.state = OrgState::Leaving;
    row.leave_due_at_ms = Some(due);
    let published = draft.members_of(organization);
    draft
        .carry
        .entry(organization.clone())
        .or_default()
        .extend(published);
    write(draft)
}

fn keep_publication(draft: &mut EnterpriseRecord, publication: &OrgPublication) {
    let organization = &publication.organization;
    let needs = accept_needs(draft, organization, &publication.needs);
    if let Some(row) = draft.orgs.get_mut(organization) {
        row.origin = publication.origin.clone();
    }
    draft
        .publications
        .insert(organization.clone(), publication.with_needs(needs));
}

fn finish_leave(
    mut draft: EnterpriseRecord,
    organization: &OrganizationId,
    next_of_one: &EnterpriseId,
    now_ms: u64,
) -> Step {
    let current = draft
        .orgs
        .get(organization)
        .map(|row| nessa_enterprise_core::LeaveStatus {
            state: row.state,
            leave_due_at_ms: row.leave_due_at_ms.map(Milliseconds::into_core),
        });
    match nessa_enterprise_core::decide_finish_leave(current, now_ms) {
        nessa_enterprise_core::FinishLeaveDecision::NotLeaving => {
            return Err(Refusal::NotLeaving);
        }
        nessa_enterprise_core::FinishLeaveDecision::NotDue => return Err(Refusal::LeaveNotDue),
        nessa_enterprise_core::FinishLeaveDecision::Finished => {}
    }
    let row = match draft.orgs.get_mut(organization) {
        Some(row) => {
            row.state = OrgState::Left;
            row.leave_due_at_ms = None;
            row.clone()
        }
        None => return Err(Refusal::NotLeaving),
    };
    if *next_of_one == draft.id {
        return Err(Refusal::EnterpriseIdTaken);
    }
    let carried = draft.carry.remove(organization).unwrap_or_default();
    let publication = draft.publications.remove(organization);
    draft.recoveries.remove(organization);
    let ended: Vec<_> = draft
        .offers
        .iter()
        .filter(|((resource_org, subject), _)| {
            resource_org == organization || subject.is_team_of(organization)
        })
        .map(|(key, offer_revision)| (key.clone(), *offer_revision))
        .collect();
    for (key, offer_revision) in ended {
        draft.offers.remove(&key);
        draft.withdrawn.insert(key, offer_revision);
    }
    let publications = std::mem::take(&mut draft.publications);
    draft.publications = publications
        .into_iter()
        .map(|(holder, publication)| {
            let needs = accept_needs(&draft, &holder, &publication.needs);
            (holder, publication.with_needs(needs))
        })
        .collect();
    let alone = EnterpriseRecord::left_alone(&draft, next_of_one, row, publication, &carried);
    Ok(Some(Commit {
        record: draft,
        retire: None,
        create: Some(alone),
    }))
}

fn remaining_admins(had_active: bool, draft: &EnterpriseRecord) -> Result<(), Refusal> {
    let named = matches!(draft.admins, Admins::Named(_));
    if (had_active || named) && draft.active_admins().is_empty() {
        return Err(Refusal::LastEnterpriseAdmin);
    }
    Ok(())
}

fn set_admins(mut draft: EnterpriseRecord, admins: &BTreeSet<PersonId>) -> Step {
    if draft.is_of_one() {
        return Err(Refusal::EnterpriseOfOne);
    }
    if admins.iter().any(|person| draft.standing(person).is_none()) {
        return Err(Refusal::UnknownPerson);
    }
    if admins
        .iter()
        .any(|person| draft.standing(person) == Some(Standing::Removed))
    {
        return Err(Refusal::PersonRemoved);
    }
    if draft.admins == Admins::Named(admins.clone()) {
        return Ok(None);
    }
    let had_active = !draft.active_admins().is_empty();
    draft.admins = Admins::Named(admins.clone());
    remaining_admins(had_active, &draft)?;
    write(draft)
}

fn gives_another_name(record: &PersonRecord, given: &PersonName) -> bool {
    *given != PersonName::unnamed() && record.provider_name != *given
}

fn bind(
    mut draft: EnterpriseRecord,
    binding: &Binding,
    email: &Option<VerifiedEmail>,
    display_name: &PersonName,
    minted: &PersonId,
    actor: &Actor,
) -> Step {
    if !draft.identity.holds(binding) {
        return Err(Refusal::IdentitySourceMismatch);
    }
    let binder = match actor {
        Actor::Organization(organization) if !draft.is_of_one() => Some(organization.clone()),
        Actor::Organization(_) | Actor::Person(_) | Actor::Authority => None,
    };
    let changed_at = draft.revision;
    if let Some(found) = draft.resolve(binding) {
        if found.admin_standing == Standing::Removed {
            return Err(Refusal::PersonRemoved);
        }
        let person = found.id.clone();
        let mut changed = false;
        if !draft.identity.membership.has_follower() {
            if let Some(record) = draft.people.get_mut(&person) {
                let email_update = email
                    .as_ref()
                    .is_some_and(|next| record.provider_email.as_ref() != Some(next));
                let name_update = gives_another_name(record, display_name)
                    && (email.is_some() || record.provider_email.is_none());
                if email_update || name_update {
                    if let Some(next_email) = email {
                        record.provider_email = Some(next_email.clone());
                    }
                    if name_update {
                        record.provider_name = display_name.clone();
                    }
                    record.changed_at = changed_at;
                    changed = true;
                }
            }
        }
        if let Some(binder) = binder {
            if draft.carry.entry(binder).or_default().insert(person) {
                changed = true;
            }
        }
        return if changed { write(draft) } else { Ok(None) };
    }
    if draft.people.contains_key(minted) {
        return Err(Refusal::PersonIdTaken);
    }
    if let Some(binder) = binder {
        draft
            .carry
            .entry(binder)
            .or_default()
            .insert(minted.clone());
    }
    let new_person = if draft.identity.membership.has_follower() {
        PersonRecord::from_split_parts(
            minted.clone(),
            BTreeSet::from([binding.clone()]),
            ProviderListing::Awaited,
            None,
            None,
            PersonName::unnamed(),
            Standing::Active,
            None,
            changed_at,
        )
    } else {
        PersonRecord::from_parts(
            minted.clone(),
            BTreeSet::from([binding.clone()]),
            email.clone(),
            display_name.clone(),
            Standing::Active,
            changed_at,
        )
    };
    draft.people.insert(minted.clone(), new_person);
    write(draft)
}

fn living_person<'a>(
    draft: &'a mut EnterpriseRecord,
    person: &PersonId,
) -> Result<&'a mut PersonRecord, Refusal> {
    match draft.people.get_mut(person) {
        None => Err(Refusal::UnknownPerson),
        Some(found) if found.admin_standing == Standing::Removed => Err(Refusal::PersonRemoved),
        Some(found) => Ok(found),
    }
}

fn rename(mut draft: EnterpriseRecord, person: &PersonId, display_name: &PersonName) -> Step {
    let changed_at = draft.revision;
    let found = living_person(&mut draft, person)?;
    if found.admin_name.as_ref() == Some(display_name) {
        return Ok(None);
    }
    found.admin_name = Some(display_name.clone());
    found.changed_at = changed_at;
    write(draft)
}

fn set_standing(mut draft: EnterpriseRecord, person: &PersonId, standing: Standing) -> Step {
    let changed_at = draft.revision;
    let current = match draft.people.get(person) {
        None => return Err(Refusal::UnknownPerson),
        Some(found) => found.admin_standing,
    };
    if current == Standing::Removed {
        return Err(Refusal::PersonRemoved);
    }
    if current == standing {
        return Ok(None);
    }
    let had_active = !draft.active_admins().is_empty();
    if let Some(found) = draft.people.get_mut(person) {
        found.admin_standing = standing;
        found.changed_at = changed_at;
    }
    remaining_admins(had_active, &draft)?;
    write(draft)
}

#[allow(clippy::too_many_arguments)]
fn upsert_provider_person(
    draft: &mut EnterpriseRecord,
    binding: &Binding,
    listed: bool,
    provider_role: Option<ProviderRole>,
    email: &Option<VerifiedEmail>,
    display_name: &PersonName,
    minted: &PersonId,
    changed_at: Revision,
) -> Result<(PersonId, bool), Refusal> {
    if let Some(id) = draft.resolve(binding).map(|person| person.id.clone()) {
        let mut changed = false;
        if let Some(record) = draft.people.get_mut(&id) {
            let listing = record.provider_listing.observed(listed);
            let name_update = gives_another_name(record, display_name);
            if record.provider_listing != listing
                || record.provider_role != provider_role
                || record.provider_email != *email
                || name_update
            {
                record.provider_listing = listing;
                record.provider_role = provider_role;
                record.provider_email = email.clone();
                if name_update {
                    record.provider_name = display_name.clone();
                }
                record.changed_at = changed_at;
                changed = true;
            }
        }
        return Ok((id, changed));
    }
    if draft.people.contains_key(minted) {
        return Err(Refusal::PersonIdTaken);
    }
    draft.people.insert(
        minted.clone(),
        PersonRecord::from_split_parts(
            minted.clone(),
            BTreeSet::from([binding.clone()]),
            ProviderListing::Awaited.observed(listed),
            provider_role,
            email.clone(),
            display_name.clone(),
            Standing::Active,
            None,
            changed_at,
        ),
    );
    Ok((minted.clone(), true))
}

#[allow(clippy::too_many_arguments)]
fn sync_person(
    mut draft: EnterpriseRecord,
    binding: &Binding,
    listed: bool,
    provider_role: Option<ProviderRole>,
    email: &Option<VerifiedEmail>,
    display_name: &PersonName,
    cursor: &Option<FeedCursor>,
    minted: &PersonId,
) -> Step {
    if !draft.identity.membership.has_follower() || !draft.identity.holds(binding) {
        return Err(Refusal::IdentitySourceMismatch);
    }
    let changed_at = draft.revision;
    let (_, mut changed) = upsert_provider_person(
        &mut draft,
        binding,
        listed,
        provider_role,
        email,
        display_name,
        minted,
        changed_at,
    )?;
    if cursor.is_some() && draft.directory.cursor != *cursor {
        draft.directory.cursor = cursor.clone();
        changed = true;
    }
    if changed {
        write(draft)
    } else {
        Ok(None)
    }
}

fn resync(
    mut draft: EnterpriseRecord,
    listed: &[ListedPerson],
    cursor: &Option<FeedCursor>,
    taken_at_ms: Milliseconds,
) -> Step {
    if !draft.identity.membership.has_follower() {
        return Err(Refusal::IdentitySourceMismatch);
    }
    for entry in listed {
        if !draft.identity.holds(&entry.binding) {
            return Err(Refusal::IdentitySourceMismatch);
        }
    }
    let changed_at = draft.revision;
    let mut seen = BTreeSet::new();
    for entry in listed {
        let (id, _) = upsert_provider_person(
            &mut draft,
            &entry.binding,
            true,
            entry.provider_role,
            &entry.email,
            &entry.display_name,
            &entry.minted,
            changed_at,
        )?;
        seen.insert(id);
    }
    let identity = draft.identity.clone();
    for (id, record) in &mut draft.people {
        if !seen.contains(id)
            && record.provider_listing == ProviderListing::Listed
            && record
                .bindings
                .iter()
                .any(|binding| identity.holds(binding))
        {
            record.provider_listing = record.provider_listing.observed(false);
            record.changed_at = changed_at;
        }
    }
    draft.directory.cursor = cursor.clone();
    draft.directory.resynced_at_ms = Some(taken_at_ms);
    write(draft)
}

fn set_directory_caught_up(mut draft: EnterpriseRecord, caught_up: bool) -> Step {
    if !draft.identity.membership.has_follower() {
        return Err(Refusal::IdentitySourceMismatch);
    }
    if draft.directory.caught_up == caught_up {
        return Ok(None);
    }
    draft.directory.caught_up = caught_up;
    write(draft)
}

fn recover_admin(
    mut draft: EnterpriseRecord,
    organization: &OrganizationId,
    person: &PersonId,
    at_revision: Revision,
    facts: &ChangeFacts<'_>,
) -> Step {
    let requested_by = facts.actor.person()?.clone();
    if draft.is_of_one() {
        return Err(Refusal::EnterpriseOfOne);
    }
    if !draft.is_joined(organization) {
        return Err(Refusal::NotJoined);
    }
    match draft.standing(person) {
        None => return Err(Refusal::UnknownPerson),
        Some(Standing::Removed) => return Err(Refusal::PersonRemoved),
        Some(Standing::Suspended) => return Err(Refusal::NotMember),
        Some(Standing::Active) => {}
    }
    if !draft.members_of(organization).contains(person) {
        return Err(Refusal::NotMember);
    }
    draft.recoveries.insert(
        organization.clone(),
        Recovery {
            organization: organization.clone(),
            person: person.clone(),
            at_revision,
            requested_by,
        },
    );
    write(draft)
}

fn subject_open(draft: &EnterpriseRecord, subject: &ShareSubject) -> Result<(), Refusal> {
    match subject {
        ShareSubject::Person(person) => match draft.standing(person) {
            None => Err(Refusal::UnknownPerson),
            Some(Standing::Removed) => Err(Refusal::PersonRemoved),
            Some(_) => Ok(()),
        },
        ShareSubject::Team { organization, .. } if draft.is_joined(organization) => Ok(()),
        ShareSubject::Team { .. } => Err(Refusal::NotJoined),
    }
}

fn offer(
    mut draft: EnterpriseRecord,
    resource_org: &OrganizationId,
    subject: &ShareSubject,
    offer_revision: u64,
) -> Step {
    if !draft.is_joined(resource_org) {
        return Err(Refusal::NotJoined);
    }
    subject_open(&draft, subject)?;
    let key = (resource_org.clone(), subject.clone());
    let seen = draft.offers.get(&key).max(draft.withdrawn.get(&key));
    if seen.is_some_and(|held| *held >= offer_revision) {
        return Ok(None);
    }
    draft.offers.insert(key, offer_revision);
    write(draft)
}

fn withdraw_offer(
    mut draft: EnterpriseRecord,
    resource_org: &OrganizationId,
    subject: &ShareSubject,
    offer_revision: u64,
) -> Step {
    let key = (resource_org.clone(), subject.clone());
    let seen = draft.offers.get(&key).max(draft.withdrawn.get(&key));
    if seen.is_some_and(|held| *held > offer_revision)
        || draft.withdrawn.get(&key) == Some(&offer_revision)
    {
        return Ok(None);
    }
    let unseen = !draft.offers.contains_key(&key);
    if unseen && (!draft.holds(resource_org) || subject_open(&draft, subject).is_err()) {
        return Ok(None);
    }
    draft.offers.remove(&key);
    draft.withdrawn.insert(key, offer_revision);
    if let Some(publication) = draft.publications.get(resource_org) {
        let mut needs = publication.needs.clone();
        needs.remove(subject);
        let trimmed = publication.with_needs(needs);
        draft.publications.insert(resource_org.clone(), trimmed);
    }
    write(draft)
}

fn publish(mut draft: EnterpriseRecord, publication: &OrgPublication) -> Step {
    let organization = &publication.organization;
    if !draft.is_joined(organization) {
        return Err(Refusal::NotJoined);
    }
    if draft.publications.get(organization).is_some_and(|kept| {
        kept.revision > publication.revision
            || (kept.revision == publication.revision && kept.origin == publication.origin)
    }) {
        return Ok(None);
    }
    if draft
        .org(organization)
        .is_some_and(|row| row.keys != publication.keys)
    {
        return Err(Refusal::OrgKeysNotRotated);
    }
    keep_publication(&mut draft, publication);
    write(draft)
}
