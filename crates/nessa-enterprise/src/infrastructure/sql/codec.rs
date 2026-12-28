use crate::domain::{
    Acceptance, Actor, AdminSet, Admins, AuditCause, AuditEntry, AuditOutcome, Change,
    DirectoryState, EnterpriseId, EnterpriseName, EnterpriseRecord, FeedCursor, ImpossibleAudit,
    Invite, InviteId, InviteState, ListedPerson, Milliseconds, OrgName, OrgRow, OrgState,
    Permission, PersonId, PersonRecord, ProviderListing, ProviderRole, Recovery, Refusal,
    ShareSubject, Standing, VerifiedEmail, MAX_ENTERPRISE_ADMINS,
};
use crate::infrastructure::wire::{
    acceptance_of, binding, counter, domain, identity, instant, milliseconds, org_keys,
    organization, origin, parse_enum, people, person_id, policy, publication, revision, subject,
    wire_binding, wire_identity, wire_joining, wire_keys, wire_policy, wire_publication,
    wire_subject, AcceptanceParts, WireBinding, WireError, WireIdentity, WireJoiningPerson,
    WirePolicy, WirePublication, WireSubject,
};
use nessa_auth::{domain::OrganizationId, domain::PersonName};
use nessa_types::http_origin::HttpOrigin;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub struct CodecError(pub String);

impl From<WireError> for CodecError {
    fn from(error: WireError) -> Self {
        Self(error.0)
    }
}

type Decoded<T> = Result<T, CodecError>;

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum StoredAdmins {
    FirstToJoin,
    Named { people: Vec<String> },
    OfOrganization { organization: String },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredOrg {
    organization: String,
    name: String,
    keys: Vec<String>,
    origin: Option<String>,
    state: String,
    leave_due_at_ms: Option<u64>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredInvite {
    id: String,
    organization_name: String,
    issued_by: Option<String>,
    expires_at_ms: u64,
    state: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredPerson {
    id: String,
    bindings: Vec<WireBinding>,
    provider_listed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    awaits_listing: Option<bool>,
    provider_role: Option<String>,
    provider_email: Option<String>,
    provider_name: String,
    admin_standing: String,
    admin_name: Option<String>,
    changed_at: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredDirectory {
    cursor: Option<String>,
    resynced_at_ms: Option<u64>,
    caught_up: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredListedPerson {
    binding: WireBinding,
    provider_role: Option<String>,
    email: Option<String>,
    display_name: String,
    minted: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredOffer {
    organization: String,
    subject: WireSubject,
    revision: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredRecovery {
    organization: String,
    person: String,
    at_revision: u64,
    requested_by: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredRecord {
    id: String,
    name: String,
    admins: StoredAdmins,
    revision: u64,
    identity: WireIdentity,
    directory: StoredDirectory,
    policy: WirePolicy,
    orgs: Vec<StoredOrg>,
    invites: Vec<StoredInvite>,
    people: Vec<StoredPerson>,
    publications: Vec<WirePublication>,
    offers: Vec<StoredOffer>,
    withdrawn: Vec<StoredOffer>,
    recoveries: Vec<StoredRecovery>,
    carry: Vec<StoredCarry>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredCarry {
    organization: String,
    people: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum StoredActor {
    Person { person: String },
    Organization { organization: String },
    Authority,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredAcceptance {
    invite: String,
    enterprise: String,
    organization: String,
    current_enterprise: String,
    keys: Vec<String>,
    origin: Option<String>,
    people: Vec<WireJoiningPerson>,
    accepted_by: String,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum StoredChange {
    #[serde(rename_all = "camelCase")]
    Invite {
        invite: String,
        organization_name: String,
        expires_at_ms: u64,
    },
    WithdrawInvite {
        invite: String,
    },
    Join {
        acceptance: StoredAcceptance,
    },
    Leave {
        organization: String,
    },
    RemoveOrg {
        organization: String,
    },
    #[serde(rename_all = "camelCase")]
    FinishLeave {
        organization: String,
        next_of_one: String,
    },
    SetPolicy {
        policy: WirePolicy,
    },
    SetIdentity {
        identity: WireIdentity,
    },
    SetOwnIdentity {
        identity: WireIdentity,
    },
    #[serde(rename_all = "camelCase")]
    SyncPerson {
        binding: WireBinding,
        listed: bool,
        provider_role: Option<String>,
        email: Option<String>,
        display_name: String,
        cursor: Option<String>,
        minted: String,
    },
    #[serde(rename_all = "camelCase")]
    Resync {
        listed: Vec<StoredListedPerson>,
        cursor: Option<String>,
        taken_at_ms: u64,
    },
    #[serde(rename_all = "camelCase")]
    SetDirectoryCaughtUp {
        caught_up: bool,
    },
    SetAdmins {
        admins: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    Bind {
        binding: WireBinding,
        email: Option<String>,
        display_name: String,
        minted: String,
    },
    #[serde(rename_all = "camelCase")]
    Rename {
        person: String,
        display_name: String,
    },
    Suspend {
        person: String,
    },
    Restore {
        person: String,
    },
    Remove {
        person: String,
    },
    RecoverAdmin {
        organization: String,
        person: String,
    },
    #[serde(rename_all = "camelCase")]
    Offer {
        resource_org: String,
        subject: WireSubject,
        offer_revision: u64,
    },
    #[serde(rename_all = "camelCase")]
    WithdrawOffer {
        resource_org: String,
        subject: WireSubject,
        offer_revision: u64,
    },
    Publish {
        publication: WirePublication,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredPermission {
    allowed: bool,
    checked_at: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum StoredCause {
    Founding,
    Request {
        enterprise: String,
        before: u64,
        change: Box<StoredChange>,
        permission: StoredPermission,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum StoredOutcome {
    Founded {
        revision: u64,
    },
    Committed {
        revision: u64,
        retired: Option<String>,
        created: Option<String>,
    },
    SplitFrom {
        enterprise: String,
        revision: u64,
    },
    RetiredInto {
        enterprise: String,
        revision: u64,
    },
    Refused {
        refusal: String,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredAudit {
    enterprise: String,
    actor: StoredActor,
    at_ms: u64,
    cause: StoredCause,
    outcome: StoredOutcome,
}

trait Text {
    fn text(&self) -> String;
}

macro_rules! text {
    ($($kind:ty),*) => {$(
        impl Text for $kind {
            fn text(&self) -> String {
                self.as_str().to_owned()
            }
        }
    )*};
}

text!(
    EnterpriseId,
    EnterpriseName,
    InviteId,
    OrgName,
    OrganizationId,
    PersonId,
    PersonName,
    VerifiedEmail
);

fn text<T: Text>(value: &T) -> String {
    value.text()
}

fn ids<'a, T: Text + 'a>(items: impl IntoIterator<Item = &'a T>) -> Vec<String> {
    items.into_iter().map(text).collect()
}

fn enterprise_id(value: String) -> Decoded<EnterpriseId> {
    Ok(domain(EnterpriseId::new(value))?)
}

fn invite_id(value: String) -> Decoded<InviteId> {
    Ok(domain(InviteId::new(value))?)
}

fn email(value: Option<String>) -> Decoded<Option<VerifiedEmail>> {
    Ok(value
        .map(|value| domain(VerifiedEmail::parse(&value)))
        .transpose()?)
}

fn person_name(value: String) -> Decoded<PersonName> {
    Ok(domain(PersonName::new(value))?)
}

fn admins(values: Vec<String>) -> Decoded<BTreeSet<PersonId>> {
    Ok(people(values, MAX_ENTERPRISE_ADMINS, "admins")?)
}

fn keyed<K: Ord, V>(
    items: impl Iterator<Item = Decoded<(K, V)>>,
    field: &str,
) -> Decoded<BTreeMap<K, V>> {
    let mut map = BTreeMap::new();
    for item in items {
        let (key, value) = item?;
        if map.insert(key, value).is_some() {
            return Err(CodecError(format!("{field}: duplicate")));
        }
    }
    Ok(map)
}

fn origin_text(value: Option<&HttpOrigin>) -> Option<String> {
    value.map(|origin| origin.as_str().to_owned())
}

fn stored_offers<'a>(
    offers: impl Iterator<Item = (&'a OrganizationId, &'a ShareSubject, u64)>,
) -> Vec<StoredOffer> {
    offers
        .map(|(organization, subject, revision)| StoredOffer {
            organization: text(organization),
            subject: wire_subject(subject),
            revision,
        })
        .collect()
}

fn offers(
    stored: Vec<StoredOffer>,
    field: &str,
) -> Decoded<BTreeMap<(OrganizationId, ShareSubject), u64>> {
    keyed(
        stored.into_iter().map(|offer| {
            Ok((
                (organization(offer.organization)?, subject(offer.subject)?),
                counter(offer.revision)?,
            ))
        }),
        field,
    )
}

fn stored_person(person: &PersonRecord) -> StoredPerson {
    StoredPerson {
        id: text(&person.id),
        bindings: person.bindings.iter().map(wire_binding).collect(),
        provider_listed: person.provider_listing == ProviderListing::Listed,
        awaits_listing: (person.provider_listing == ProviderListing::Awaited).then_some(true),
        provider_role: person.provider_role.map(|role| role.as_str().to_owned()),
        provider_email: person.provider_email.as_ref().map(text),
        provider_name: text(&person.provider_name),
        admin_standing: person.admin_standing.as_str().to_owned(),
        admin_name: person.admin_name.as_ref().map(text),
        changed_at: person.changed_at.get(),
    }
}

fn provider_role(value: Option<String>) -> Decoded<Option<ProviderRole>> {
    value
        .map(|raw| parse_enum(&ProviderRole::ALL, &raw, ProviderRole::as_str))
        .transpose()
        .map_err(CodecError::from)
}

fn feed_cursor(value: Option<String>) -> Decoded<Option<FeedCursor>> {
    value
        .map(|raw| domain(FeedCursor::new(raw)))
        .transpose()
        .map_err(CodecError::from)
}

fn person(stored: StoredPerson) -> Decoded<PersonRecord> {
    Ok(PersonRecord {
        id: person_id(stored.id)?,
        bindings: stored
            .bindings
            .into_iter()
            .map(binding)
            .collect::<Result<_, _>>()?,
        provider_listing: match (stored.provider_listed, stored.awaits_listing) {
            (true, None) => ProviderListing::Listed,
            (false, None) => ProviderListing::Delisted,
            (false, Some(true)) => ProviderListing::Awaited,
            (_, Some(_)) => return Err(CodecError("awaitsListing".to_owned())),
        },
        provider_role: provider_role(stored.provider_role)?,
        provider_email: email(stored.provider_email)?,
        provider_name: person_name(stored.provider_name)?,
        admin_standing: parse_enum(&Standing::ALL, &stored.admin_standing, Standing::as_str)?,
        admin_name: stored.admin_name.map(person_name).transpose()?,
        changed_at: revision(stored.changed_at)?,
    })
}

fn stored_record(record: &EnterpriseRecord) -> StoredRecord {
    StoredRecord {
        id: text(&record.id),
        name: text(&record.name),
        admins: match &record.admins {
            Admins::FirstToJoin => StoredAdmins::FirstToJoin,
            Admins::Named(people) => StoredAdmins::Named {
                people: ids(people),
            },
            Admins::OfOrganization(organization) => StoredAdmins::OfOrganization {
                organization: text(organization),
            },
        },
        revision: record.revision.get(),
        identity: wire_identity(&record.identity),
        directory: StoredDirectory {
            cursor: record
                .directory
                .cursor
                .as_ref()
                .map(|cursor| cursor.as_str().to_owned()),
            resynced_at_ms: record.directory.resynced_at_ms.map(Milliseconds::get),
            caught_up: record.directory.caught_up,
        },
        policy: wire_policy(record.policy),
        orgs: record
            .orgs
            .values()
            .map(|row| StoredOrg {
                organization: text(&row.organization),
                name: text(&row.name),
                keys: wire_keys(&row.keys),
                origin: origin_text(row.origin.as_ref()),
                state: row.state.as_str().to_owned(),
                leave_due_at_ms: row.leave_due_at_ms.map(Milliseconds::get),
            })
            .collect(),
        invites: record
            .invites
            .values()
            .map(|invite| StoredInvite {
                id: text(&invite.id),
                organization_name: text(&invite.organization_name),
                issued_by: invite.issued_by.as_ref().map(text),
                expires_at_ms: invite.expires_at_ms,
                state: invite.state.as_str().to_owned(),
            })
            .collect(),
        people: record.people.values().map(stored_person).collect(),
        publications: record.publications.values().map(wire_publication).collect(),
        offers: stored_offers(record.offers()),
        withdrawn: stored_offers(record.withdrawals()),
        recoveries: record
            .recoveries
            .values()
            .map(|recovery| StoredRecovery {
                organization: text(&recovery.organization),
                person: text(&recovery.person),
                at_revision: recovery.at_revision.get(),
                requested_by: text(&recovery.requested_by),
            })
            .collect(),
        carry: record
            .carry
            .iter()
            .map(|(organization, people)| StoredCarry {
                organization: text(organization),
                people: people.iter().map(text).collect(),
            })
            .collect(),
    }
}

fn record(stored: StoredRecord) -> Decoded<EnterpriseRecord> {
    let orgs = keyed(
        stored.orgs.into_iter().map(|row| {
            let organization = organization(row.organization)?;
            let state = parse_enum(&OrgState::ALL, &row.state, OrgState::as_str)?;
            let leave_due_at_ms = row.leave_due_at_ms.map(instant).transpose()?;
            if leave_due_at_ms.is_some() != (state == OrgState::Leaving) {
                return Err(CodecError(
                    "orgs: a leave due time is kept exactly while Leaving".into(),
                ));
            }
            Ok((
                organization.clone(),
                OrgRow {
                    organization,
                    name: domain(OrgName::new(row.name))?,
                    keys: org_keys(row.keys)?,
                    origin: origin(row.origin)?,
                    state,
                    leave_due_at_ms,
                },
            ))
        }),
        "orgs",
    )?;
    let invites = keyed(
        stored.invites.into_iter().map(|invite| {
            let id = invite_id(invite.id)?;
            Ok((
                id.clone(),
                Invite {
                    id,
                    organization_name: domain(OrgName::new(invite.organization_name))?,
                    issued_by: invite.issued_by.map(person_id).transpose()?,
                    expires_at_ms: milliseconds(invite.expires_at_ms)?,
                    state: parse_enum(&InviteState::ALL, &invite.state, InviteState::as_str)?,
                },
            ))
        }),
        "invites",
    )?;
    let persons = keyed(
        stored
            .people
            .into_iter()
            .map(|stored| person(stored).map(|person| (person.id.clone(), person))),
        "people",
    )?;
    let publications = keyed(
        stored.publications.into_iter().map(|wire| {
            let kept = publication(wire)?;
            Ok((kept.organization().clone(), kept))
        }),
        "publications",
    )?;
    let recoveries = keyed(
        stored.recoveries.into_iter().map(|recovery| {
            let organization = organization(recovery.organization)?;
            Ok((
                organization.clone(),
                Recovery::from_parts(
                    organization,
                    person_id(recovery.person)?,
                    revision(recovery.at_revision)?,
                    person_id(recovery.requested_by)?,
                ),
            ))
        }),
        "recoveries",
    )?;
    let carry = keyed(
        stored.carry.into_iter().map(|carried| {
            let people = keyed(
                carried
                    .people
                    .into_iter()
                    .map(|person| Ok((person_id(person)?, ()))),
                "carry people",
            )?;
            Ok((
                organization(carried.organization)?,
                people.into_keys().collect(),
            ))
        }),
        "carry",
    )?;
    Ok(EnterpriseRecord {
        id: enterprise_id(stored.id)?,
        name: domain(EnterpriseName::new(stored.name))?,
        admins: match stored.admins {
            StoredAdmins::FirstToJoin => Admins::FirstToJoin,
            StoredAdmins::Named { people: named } => Admins::Named(admins(named)?),
            StoredAdmins::OfOrganization { organization: org } => {
                Admins::OfOrganization(organization(org)?)
            }
        },
        revision: revision(stored.revision)?,
        identity: identity(stored.identity)?,
        directory: DirectoryState {
            cursor: feed_cursor(stored.directory.cursor)?,
            resynced_at_ms: stored.directory.resynced_at_ms.map(instant).transpose()?,
            caught_up: stored.directory.caught_up,
        },
        policy: policy(&stored.policy),
        orgs,
        invites,
        people: persons,
        publications,
        offers: offers(stored.offers, "offers")?,
        withdrawn: offers(stored.withdrawn, "withdrawn")?,
        recoveries,
        carry,
    })
}

fn stored_actor(actor: &Actor) -> StoredActor {
    match actor {
        Actor::Person(person) => StoredActor::Person {
            person: text(person),
        },
        Actor::Organization(organization) => StoredActor::Organization {
            organization: text(organization),
        },
        Actor::Authority => StoredActor::Authority,
    }
}

fn actor(stored: StoredActor) -> Decoded<Actor> {
    Ok(match stored {
        StoredActor::Person { person } => Actor::Person(person_id(person)?),
        StoredActor::Organization { organization: org } => Actor::Organization(organization(org)?),
        StoredActor::Authority => Actor::Authority,
    })
}

fn stored_acceptance(acceptance: &Acceptance) -> StoredAcceptance {
    StoredAcceptance {
        invite: text(&acceptance.invite),
        enterprise: text(&acceptance.enterprise),
        organization: text(&acceptance.organization),
        current_enterprise: text(&acceptance.current_enterprise),
        keys: wire_keys(&acceptance.keys),
        origin: origin_text(acceptance.origin.as_ref()),
        people: wire_joining(acceptance),
        accepted_by: text(&acceptance.accepted_by),
    }
}

fn acceptance(stored: StoredAcceptance) -> Decoded<Acceptance> {
    Ok(acceptance_of(AcceptanceParts {
        invite: stored.invite,
        enterprise: stored.enterprise,
        organization: stored.organization,
        current_enterprise: stored.current_enterprise,
        keys: stored.keys,
        origin: stored.origin,
        people: stored.people,
        accepted_by: stored.accepted_by,
    })?)
}

fn stored_change(change: &Change) -> StoredChange {
    match change {
        Change::Invite {
            invite,
            organization_name,
            expires_at_ms,
        } => StoredChange::Invite {
            invite: text(invite),
            organization_name: text(organization_name),
            expires_at_ms: expires_at_ms.get(),
        },
        Change::WithdrawInvite { invite } => StoredChange::WithdrawInvite {
            invite: text(invite),
        },
        Change::Join { acceptance } => StoredChange::Join {
            acceptance: stored_acceptance(acceptance),
        },
        Change::Leave { organization } => StoredChange::Leave {
            organization: text(organization),
        },
        Change::RemoveOrg { organization } => StoredChange::RemoveOrg {
            organization: text(organization),
        },
        Change::FinishLeave {
            organization,
            next_of_one,
        } => StoredChange::FinishLeave {
            organization: text(organization),
            next_of_one: text(next_of_one),
        },
        Change::SetPolicy { policy } => StoredChange::SetPolicy {
            policy: wire_policy(*policy),
        },
        Change::SetIdentity { identity } => StoredChange::SetIdentity {
            identity: wire_identity(identity),
        },
        Change::SetOwnIdentity { identity } => StoredChange::SetOwnIdentity {
            identity: wire_identity(identity),
        },
        Change::SyncPerson {
            binding,
            listed,
            provider_role,
            email,
            display_name,
            cursor,
            minted,
        } => StoredChange::SyncPerson {
            binding: wire_binding(binding),
            listed: *listed,
            provider_role: provider_role.map(|role| role.as_str().to_owned()),
            email: email.as_ref().map(text),
            display_name: text(display_name),
            cursor: cursor.as_ref().map(|cursor| cursor.as_str().to_owned()),
            minted: text(minted),
        },
        Change::Resync {
            listed,
            cursor,
            taken_at_ms,
        } => StoredChange::Resync {
            listed: listed
                .iter()
                .map(|entry| StoredListedPerson {
                    binding: wire_binding(&entry.binding),
                    provider_role: entry.provider_role.map(|role| role.as_str().to_owned()),
                    email: entry.email.as_ref().map(text),
                    display_name: text(&entry.display_name),
                    minted: text(&entry.minted),
                })
                .collect(),
            cursor: cursor.as_ref().map(|cursor| cursor.as_str().to_owned()),
            taken_at_ms: taken_at_ms.get(),
        },
        Change::SetDirectoryCaughtUp { caught_up } => StoredChange::SetDirectoryCaughtUp {
            caught_up: *caught_up,
        },
        Change::SetAdmins { admins } => StoredChange::SetAdmins {
            admins: ids(admins.people()),
        },
        Change::Bind {
            binding,
            email,
            display_name,
            minted,
        } => StoredChange::Bind {
            binding: wire_binding(binding),
            email: email.as_ref().map(text),
            display_name: text(display_name),
            minted: text(minted),
        },
        Change::Rename {
            person,
            display_name,
        } => StoredChange::Rename {
            person: text(person),
            display_name: text(display_name),
        },
        Change::Suspend { person } => StoredChange::Suspend {
            person: text(person),
        },
        Change::Restore { person } => StoredChange::Restore {
            person: text(person),
        },
        Change::Remove { person } => StoredChange::Remove {
            person: text(person),
        },
        Change::RecoverAdmin {
            organization,
            person,
        } => StoredChange::RecoverAdmin {
            organization: text(organization),
            person: text(person),
        },
        Change::Offer {
            resource_org,
            subject,
            offer_revision,
        } => StoredChange::Offer {
            resource_org: text(resource_org),
            subject: wire_subject(subject),
            offer_revision: offer_revision.get(),
        },
        Change::WithdrawOffer {
            resource_org,
            subject,
            offer_revision,
        } => StoredChange::WithdrawOffer {
            resource_org: text(resource_org),
            subject: wire_subject(subject),
            offer_revision: offer_revision.get(),
        },
        Change::Publish { publication } => StoredChange::Publish {
            publication: wire_publication(publication),
        },
    }
}

fn change(stored: StoredChange) -> Decoded<Change> {
    Ok(match stored {
        StoredChange::Invite {
            invite,
            organization_name,
            expires_at_ms,
        } => Change::Invite {
            invite: invite_id(invite)?,
            organization_name: domain(OrgName::new(organization_name))?,
            expires_at_ms: instant(expires_at_ms)?,
        },
        StoredChange::WithdrawInvite { invite } => Change::WithdrawInvite {
            invite: invite_id(invite)?,
        },
        StoredChange::Join { acceptance: stored } => Change::Join {
            acceptance: acceptance(stored)?,
        },
        StoredChange::Leave { organization: org } => Change::Leave {
            organization: organization(org)?,
        },
        StoredChange::RemoveOrg { organization: org } => Change::RemoveOrg {
            organization: organization(org)?,
        },
        StoredChange::FinishLeave {
            organization: org,
            next_of_one,
        } => Change::FinishLeave {
            organization: organization(org)?,
            next_of_one: enterprise_id(next_of_one)?,
        },
        StoredChange::SetPolicy { policy: wire } => Change::SetPolicy {
            policy: policy(&wire),
        },
        StoredChange::SetIdentity { identity: wire } => Change::SetIdentity {
            identity: identity(wire)?,
        },
        StoredChange::SetOwnIdentity { identity: wire } => Change::SetOwnIdentity {
            identity: identity(wire)?,
        },
        StoredChange::SyncPerson {
            binding: wire,
            listed,
            provider_role: stored_role,
            email: stored_email,
            display_name,
            cursor,
            minted,
        } => Change::SyncPerson {
            binding: binding(wire)?,
            listed,
            provider_role: provider_role(stored_role)?,
            email: email(stored_email)?,
            display_name: person_name(display_name)?,
            cursor: feed_cursor(cursor)?,
            minted: person_id(minted)?,
        },
        StoredChange::Resync {
            listed,
            cursor,
            taken_at_ms,
        } => Change::Resync {
            listed: listed
                .into_iter()
                .map(|entry| {
                    Ok(ListedPerson {
                        binding: binding(entry.binding)?,
                        provider_role: provider_role(entry.provider_role)?,
                        email: email(entry.email)?,
                        display_name: person_name(entry.display_name)?,
                        minted: person_id(entry.minted)?,
                    })
                })
                .collect::<Decoded<Vec<_>>>()?,
            cursor: feed_cursor(cursor)?,
            taken_at_ms: instant(taken_at_ms)?,
        },
        StoredChange::SetDirectoryCaughtUp { caught_up } => {
            Change::SetDirectoryCaughtUp { caught_up }
        }
        StoredChange::SetAdmins { admins: named } => Change::SetAdmins {
            admins: domain(AdminSet::new(admins(named)?))?,
        },
        StoredChange::Bind {
            binding: wire,
            email: stored,
            display_name,
            minted,
        } => Change::Bind {
            binding: binding(wire)?,
            email: email(stored)?,
            display_name: person_name(display_name)?,
            minted: person_id(minted)?,
        },
        StoredChange::Rename {
            person,
            display_name,
        } => Change::Rename {
            person: person_id(person)?,
            display_name: person_name(display_name)?,
        },
        StoredChange::Suspend { person } => Change::Suspend {
            person: person_id(person)?,
        },
        StoredChange::Restore { person } => Change::Restore {
            person: person_id(person)?,
        },
        StoredChange::Remove { person } => Change::Remove {
            person: person_id(person)?,
        },
        StoredChange::RecoverAdmin {
            organization: org,
            person,
        } => Change::RecoverAdmin {
            organization: organization(org)?,
            person: person_id(person)?,
        },
        StoredChange::Offer {
            resource_org,
            subject: wire,
            offer_revision,
        } => Change::Offer {
            resource_org: organization(resource_org)?,
            subject: subject(wire)?,
            offer_revision: revision(offer_revision)?,
        },
        StoredChange::WithdrawOffer {
            resource_org,
            subject: wire,
            offer_revision,
        } => Change::WithdrawOffer {
            resource_org: organization(resource_org)?,
            subject: subject(wire)?,
            offer_revision: revision(offer_revision)?,
        },
        StoredChange::Publish { publication: wire } => Change::Publish {
            publication: publication(wire)?,
        },
    })
}

fn stored_outcome(outcome: &AuditOutcome) -> StoredOutcome {
    match outcome {
        AuditOutcome::Founded { revision } => StoredOutcome::Founded {
            revision: revision.get(),
        },
        AuditOutcome::Committed {
            revision,
            retired,
            created,
        } => StoredOutcome::Committed {
            revision: revision.get(),
            retired: retired.as_ref().map(text),
            created: created.as_ref().map(text),
        },
        AuditOutcome::SplitFrom {
            enterprise,
            revision,
        } => StoredOutcome::SplitFrom {
            enterprise: text(enterprise),
            revision: revision.get(),
        },
        AuditOutcome::RetiredInto {
            enterprise,
            revision,
        } => StoredOutcome::RetiredInto {
            enterprise: text(enterprise),
            revision: revision.get(),
        },
        AuditOutcome::Refused(refusal) => StoredOutcome::Refused {
            refusal: refusal.as_str().to_owned(),
        },
    }
}

fn outcome(stored: StoredOutcome) -> Decoded<AuditOutcome> {
    Ok(match stored {
        StoredOutcome::Founded { revision: at } => AuditOutcome::Founded {
            revision: revision(at)?,
        },
        StoredOutcome::Committed {
            revision: at,
            retired,
            created,
        } => AuditOutcome::Committed {
            revision: revision(at)?,
            retired: retired.map(enterprise_id).transpose()?,
            created: created.map(enterprise_id).transpose()?,
        },
        StoredOutcome::SplitFrom {
            enterprise,
            revision: at,
        } => AuditOutcome::SplitFrom {
            enterprise: enterprise_id(enterprise)?,
            revision: revision(at)?,
        },
        StoredOutcome::RetiredInto {
            enterprise,
            revision: at,
        } => AuditOutcome::RetiredInto {
            enterprise: enterprise_id(enterprise)?,
            revision: revision(at)?,
        },
        StoredOutcome::Refused { refusal } => {
            AuditOutcome::Refused(parse_enum(&Refusal::ALL, &refusal, Refusal::as_str)?)
        }
    })
}

fn stored_audit(entry: &AuditEntry) -> StoredAudit {
    StoredAudit {
        enterprise: text(entry.enterprise()),
        actor: stored_actor(entry.actor()),
        at_ms: entry.at_ms(),
        cause: match entry.cause() {
            AuditCause::Founding => StoredCause::Founding,
            AuditCause::Request {
                enterprise,
                before,
                change,
                permission,
            } => StoredCause::Request {
                enterprise: text(enterprise),
                before: before.get(),
                change: Box::new(stored_change(change)),
                permission: StoredPermission {
                    allowed: permission.allowed,
                    checked_at: permission.checked_at.get(),
                },
            },
        },
        outcome: stored_outcome(entry.outcome()),
    }
}

fn audit(stored: StoredAudit) -> Decoded<AuditEntry> {
    AuditEntry::restored(
        enterprise_id(stored.enterprise)?,
        actor(stored.actor)?,
        milliseconds(stored.at_ms)?,
        match stored.cause {
            StoredCause::Founding => AuditCause::Founding,
            StoredCause::Request {
                enterprise,
                before,
                change: stored,
                permission,
            } => AuditCause::Request {
                enterprise: enterprise_id(enterprise)?,
                before: revision(before)?,
                change: Box::new(change(*stored)?),
                permission: Permission {
                    allowed: permission.allowed,
                    checked_at: revision(permission.checked_at)?,
                },
            },
        },
        outcome(stored.outcome)?,
    )
    .map_err(|ImpossibleAudit(why)| CodecError(why.into()))
}

fn encode<T: Serialize>(value: &T) -> Decoded<Vec<u8>> {
    serde_json::to_vec(value).map_err(|error| CodecError(error.to_string()))
}

fn parse<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Decoded<T> {
    serde_json::from_slice(bytes).map_err(|error| CodecError(error.to_string()))
}

pub fn encode_record(value: &EnterpriseRecord) -> Decoded<Vec<u8>> {
    encode(&stored_record(value))
}

pub fn decode_record(bytes: &[u8]) -> Decoded<EnterpriseRecord> {
    record(parse(bytes)?)
}

pub fn encode_audit(entry: &AuditEntry) -> Decoded<Vec<u8>> {
    encode(&stored_audit(entry))
}

pub fn decode_audit(bytes: &[u8]) -> Decoded<AuditEntry> {
    audit(parse(bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        ClientId, Issuer, MembershipSource, OrgKeys, OrgPolicy, OrgPublication, PublicationParts,
        Subject,
    };
    use crate::domain::{Directory, IdentitySource, Sharing};
    use crate::domain::{
        JoiningPeople, JoiningPerson, Milliseconds, Revision, MAX_PUBLISHED_PEOPLE, MAX_REVISION,
    };
    use nessa_auth::{domain::GroupId, domain::GroupName};
    use nessa_auth_pairing::domain::pairing::DeviceKey;

    fn org(name: &str) -> OrganizationId {
        OrganizationId::new(name).unwrap()
    }

    fn pid(seed: u8) -> PersonId {
        PersonId::from_bytes([seed; 17])
    }

    fn keys(seed: u8) -> OrgKeys {
        OrgKeys::new(vec![DeviceKey::new([seed; DeviceKey::LENGTH])]).unwrap()
    }

    fn bound(subject: &str) -> crate::domain::Binding {
        crate::domain::Binding {
            issuer: Issuer::new("https://sign-in.example").unwrap(),
            client: ClientId::new("nessa").unwrap(),
            subject: Subject::new(subject).unwrap(),
        }
    }

    fn team() -> ShareSubject {
        ShareSubject::Team {
            organization: org("o2"),
            group: GroupId::new("g1").unwrap(),
        }
    }

    fn published() -> OrgPublication {
        published_at(3).unwrap()
    }

    fn published_at(revision: u64) -> Result<OrgPublication, nessa_auth::domain::DomainError> {
        OrgPublication::new(PublicationParts {
            organization: org("o1"),
            revision,
            policy: Some(OrgPolicy {
                directory: Directory::Hidden,
                sharing_out: Sharing::Off,
                sharing_in: Sharing::On,
            }),
            members: BTreeSet::from([pid(1), pid(2)]),
            admins: BTreeSet::from([pid(1)]),
            teams: BTreeMap::from([(GroupId::new("g1").unwrap(), GroupName::new("Team").unwrap())]),
            team_members: BTreeMap::from([(GroupId::new("g1").unwrap(), BTreeSet::from([pid(2)]))]),
            needs: BTreeSet::from([ShareSubject::Person(pid(3))]),
            keys: keys(4),
            origin: HttpOrigin::parse("https://o1.example"),
        })
    }

    fn full() -> EnterpriseRecord {
        let person = PersonRecord::from_parts(
            pid(1),
            BTreeSet::from([bound("sub-1"), bound("sub-1b")]),
            Some(VerifiedEmail::parse("one@example.com").unwrap()),
            PersonName::new("One").unwrap(),
            Standing::Suspended,
            Revision::new(4).unwrap(),
        );
        let quiet = PersonRecord::from_parts(
            pid(2),
            BTreeSet::from([bound("sub-2")]),
            None,
            PersonName::new("Two").unwrap(),
            Standing::Removed,
            Revision::FIRST,
        );
        EnterpriseRecord {
            id: EnterpriseId::new("ent-e").unwrap(),
            name: EnterpriseName::new("Example").unwrap(),
            admins: Admins::Named(BTreeSet::from([pid(1)])),
            revision: Revision::new(9).unwrap(),
            identity: IdentitySource {
                issuer: Issuer::new("https://sign-in.example").unwrap(),
                client: ClientId::new("nessa").unwrap(),
                membership: MembershipSource::Feed,
            },
            directory: DirectoryState {
                cursor: Some(FeedCursor::new("cur-1").unwrap()),
                resynced_at_ms: Some(Milliseconds::new(500).unwrap()),
                caught_up: true,
            },
            policy: OrgPolicy {
                directory: Directory::Hidden,
                sharing_out: Sharing::On,
                sharing_in: Sharing::Off,
            },
            orgs: BTreeMap::from([
                (
                    org("o1"),
                    OrgRow {
                        organization: org("o1"),
                        name: OrgName::new("Org one").unwrap(),
                        keys: keys(4),
                        origin: HttpOrigin::parse("https://o1.example"),
                        state: OrgState::Leaving,
                        leave_due_at_ms: Some(Milliseconds::new(9).unwrap()),
                    },
                ),
                (
                    org("o2"),
                    OrgRow {
                        organization: org("o2"),
                        name: OrgName::new("Org two").unwrap(),
                        keys: keys(5),
                        origin: None,
                        state: OrgState::Joined,
                        leave_due_at_ms: None,
                    },
                ),
            ]),
            invites: BTreeMap::from([(
                InviteId::new("inv-1").unwrap(),
                Invite {
                    id: InviteId::new("inv-1").unwrap(),
                    organization_name: OrgName::new("Org three").unwrap(),
                    issued_by: Some(pid(1)),
                    expires_at_ms: 1_000,
                    state: InviteState::Withdrawn,
                },
            )]),
            people: BTreeMap::from([(pid(1), person), (pid(2), quiet)]),
            publications: BTreeMap::from([(org("o1"), published())]),
            offers: BTreeMap::from([((org("o1"), team()), 2)]),
            withdrawn: BTreeMap::from([((org("o2"), ShareSubject::Person(pid(1))), 5)]),
            recoveries: BTreeMap::from([(
                org("o2"),
                Recovery::from_parts(org("o2"), pid(2), Revision::new(7).unwrap(), pid(1)),
            )]),
            carry: BTreeMap::from([
                (org("o1"), BTreeSet::from([pid(1), pid(2)])),
                (org("o2"), BTreeSet::new()),
            ]),
        }
    }

    fn every_change() -> Vec<Change> {
        vec![
            Change::Invite {
                invite: InviteId::new("inv-2").unwrap(),
                organization_name: OrgName::new("Org").unwrap(),
                expires_at_ms: Milliseconds::new(7).unwrap(),
            },
            Change::WithdrawInvite {
                invite: InviteId::new("inv-2").unwrap(),
            },
            Change::Join {
                acceptance: Acceptance {
                    invite: InviteId::new("inv-2").unwrap(),
                    enterprise: EnterpriseId::new("ent-e").unwrap(),
                    organization: org("o3"),
                    current_enterprise: EnterpriseId::new("solo-o3").unwrap(),
                    keys: keys(6),
                    origin: HttpOrigin::parse("https://o3.example"),
                    people: JoiningPeople::new(vec![JoiningPerson {
                        person: pid(3),
                        binding: bound("sub-3"),
                        standing: Standing::Suspended,
                    }])
                    .unwrap(),
                    accepted_by: pid(1),
                },
            },
            Change::Leave {
                organization: org("o1"),
            },
            Change::RemoveOrg {
                organization: org("o2"),
            },
            Change::FinishLeave {
                organization: org("o1"),
                next_of_one: EnterpriseId::new("solo-next").unwrap(),
            },
            Change::SetPolicy {
                policy: OrgPolicy::OPEN,
            },
            Change::SetIdentity {
                identity: IdentitySource {
                    issuer: Issuer::new("https://other.example").unwrap(),
                    client: ClientId::new("nessa").unwrap(),
                    membership: MembershipSource::Roster,
                },
            },
            Change::SetOwnIdentity {
                identity: IdentitySource {
                    issuer: Issuer::new("https://own.example").unwrap(),
                    client: ClientId::new("nessa").unwrap(),
                    membership: MembershipSource::Roster,
                },
            },
            Change::SyncPerson {
                binding: bound("sub-1"),
                listed: true,
                provider_role: Some(ProviderRole::Admin),
                email: Some(VerifiedEmail::parse("one@example.com").unwrap()),
                display_name: PersonName::new("One").unwrap(),
                cursor: Some(FeedCursor::new("cur-2").unwrap()),
                minted: pid(1),
            },
            Change::Resync {
                listed: vec![ListedPerson {
                    binding: bound("sub-1"),
                    provider_role: Some(ProviderRole::Member),
                    email: Some(VerifiedEmail::parse("one@example.com").unwrap()),
                    display_name: PersonName::new("One").unwrap(),
                    minted: pid(1),
                }],
                cursor: Some(FeedCursor::new("cur-3").unwrap()),
                taken_at_ms: Milliseconds::new(900).unwrap(),
            },
            Change::SetDirectoryCaughtUp { caught_up: true },
            Change::SetAdmins {
                admins: AdminSet::new(BTreeSet::from([pid(1), pid(2)])).unwrap(),
            },
            Change::Bind {
                binding: bound("sub-4"),
                email: Some(VerifiedEmail::parse("four@example.com").unwrap()),
                display_name: PersonName::new("Four").unwrap(),
                minted: pid(4),
            },
            Change::Rename {
                person: pid(1),
                display_name: PersonName::new("Uno").unwrap(),
            },
            Change::Suspend { person: pid(1) },
            Change::Restore { person: pid(1) },
            Change::Remove { person: pid(2) },
            Change::RecoverAdmin {
                organization: org("o2"),
                person: pid(2),
            },
            Change::Offer {
                resource_org: org("o1"),
                subject: team(),
                offer_revision: Revision::new(3).unwrap(),
            },
            Change::WithdrawOffer {
                resource_org: org("o1"),
                subject: ShareSubject::Person(pid(2)),
                offer_revision: Revision::new(4).unwrap(),
            },
            Change::Publish {
                publication: published(),
            },
            Change::Invite {
                invite: InviteId::new("inv-3").unwrap(),
                organization_name: OrgName::new("Org").unwrap(),
                expires_at_ms: Milliseconds::new(0).unwrap(),
            },
            Change::Invite {
                invite: InviteId::new("inv-4").unwrap(),
                organization_name: OrgName::new("Org").unwrap(),
                expires_at_ms: Milliseconds::new(MAX_REVISION).unwrap(),
            },
            Change::Offer {
                resource_org: org("o1"),
                subject: team(),
                offer_revision: Revision::FIRST,
            },
            Change::WithdrawOffer {
                resource_org: org("o1"),
                subject: team(),
                offer_revision: Revision::new(MAX_REVISION).unwrap(),
            },
            Change::Publish {
                publication: published_at(MAX_REVISION).unwrap(),
            },
        ]
    }

    #[test]
    fn a_request_value_the_audit_could_not_read_back_cannot_be_built() {
        assert!(Revision::new(0).is_err());
        assert!(Revision::new(MAX_REVISION + 1).is_err());
        assert!(Milliseconds::new(MAX_REVISION + 1).is_err());
        assert!(published_at(0).is_err());
        assert!(published_at(MAX_REVISION + 1).is_err());
        let joining = |seed: u8| JoiningPerson {
            person: pid(seed),
            binding: bound(&format!("sub-{seed}")),
            standing: Standing::Active,
        };
        assert!(JoiningPeople::new(vec![joining(1), joining(1)]).is_err());
        assert!(JoiningPeople::new(vec![joining(1); MAX_PUBLISHED_PEOPLE + 1]).is_err());
        assert!(JoiningPeople::new(vec![joining(1), joining(2)]).is_ok());
    }

    fn every_value() -> EnterpriseRecord {
        let mut record = full();
        for (name, state) in [
            ("inv-open", InviteState::Open),
            ("inv-used", InviteState::Used),
        ] {
            let id = InviteId::new(name).unwrap();
            record.invites.insert(
                id.clone(),
                Invite {
                    id,
                    organization_name: OrgName::new("Org").unwrap(),
                    issued_by: Some(pid(1)),
                    expires_at_ms: 9,
                    state,
                },
            );
        }
        record.orgs.insert(
            org("o3"),
            OrgRow {
                organization: org("o3"),
                name: OrgName::new("Org three").unwrap(),
                keys: keys(6),
                origin: None,
                state: OrgState::Left,
                leave_due_at_ms: None,
            },
        );
        record.people.insert(
            pid(3),
            PersonRecord::from_parts(
                pid(3),
                BTreeSet::from([bound("sub-3")]),
                None,
                PersonName::new("Three").unwrap(),
                Standing::Active,
                Revision::FIRST,
            ),
        );
        record.publications.insert(
            org("o2"),
            OrgPublication::new(PublicationParts {
                organization: org("o2"),
                revision: 1,
                policy: None,
                members: BTreeSet::new(),
                admins: BTreeSet::new(),
                teams: BTreeMap::new(),
                team_members: BTreeMap::new(),
                needs: BTreeSet::new(),
                keys: keys(5),
                origin: None,
            })
            .unwrap(),
        );
        record
    }

    #[test]
    fn a_record_with_every_field_set_reads_back_unchanged() {
        let record = every_value();
        for state in InviteState::ALL {
            assert!(record.invites.values().any(|invite| invite.state == state));
        }
        for state in OrgState::ALL {
            assert!(record.orgs.values().any(|row| row.state == state));
        }
        for standing in Standing::ALL {
            assert!(record
                .people
                .values()
                .any(|person| person.standing() == standing));
        }
        let bytes = encode_record(&record).unwrap();
        assert_eq!(decode_record(&bytes).unwrap(), record);
        let mut alone = full();
        alone.admins = Admins::OfOrganization(org("o2"));
        let bytes = encode_record(&alone).unwrap();
        assert_eq!(decode_record(&bytes).unwrap(), alone);
    }

    #[test]
    fn every_change_and_outcome_reads_back_unchanged_in_its_audit_entry() {
        let changes = every_change();
        assert_eq!(
            changes
                .iter()
                .map(Change::action)
                .collect::<BTreeSet<_>>()
                .len(),
            crate::domain::Action::ALL.len()
        );
        let ent = |name: &str| EnterpriseId::new(name).unwrap();
        let request = |change: &Change, allowed: bool| AuditCause::Request {
            enterprise: ent("ent-e"),
            before: Revision::FIRST,
            change: Box::new(change.clone()),
            permission: Permission {
                allowed,
                checked_at: Revision::FIRST,
            },
        };
        let actors = [
            Actor::Person(pid(1)),
            Actor::Organization(org("o1")),
            Actor::Authority,
        ];
        let next = Revision::new(2).unwrap();
        let mut entries = vec![AuditEntry::founded(
            ent("ent-e"),
            Revision::FIRST,
            Actor::Authority,
            3,
        )];
        for (index, change) in changes.iter().enumerate() {
            let actor = actors[index % actors.len()].clone();
            let entry = |enterprise: &str, allowed: bool, outcome: AuditOutcome| {
                AuditEntry::restored(
                    ent(enterprise),
                    actor.clone(),
                    index as u64,
                    request(change, allowed),
                    outcome,
                )
                .unwrap()
            };
            entries.push(entry(
                "ent-e",
                false,
                AuditOutcome::Refused(Refusal::NotPermitted),
            ));
            entries.push(entry(
                "ent-e",
                true,
                AuditOutcome::Refused(Refusal::ALL[index % Refusal::ALL.len()]),
            ));
            entries.push(entry(
                "ent-e",
                true,
                AuditOutcome::Committed {
                    revision: next,
                    retired: Some(ent("solo-o3")),
                    created: Some(ent("solo-next")),
                },
            ));
            entries.push(entry(
                "solo-o3",
                true,
                AuditOutcome::RetiredInto {
                    enterprise: ent("ent-e"),
                    revision: next,
                },
            ));
            entries.push(entry(
                "solo-next",
                true,
                AuditOutcome::SplitFrom {
                    enterprise: ent("ent-e"),
                    revision: Revision::FIRST,
                },
            ));
        }
        for refusal in Refusal::ALL {
            entries.push(
                AuditEntry::restored(
                    ent("ent-e"),
                    Actor::Authority,
                    0,
                    request(&changes[0], true),
                    AuditOutcome::Refused(refusal),
                )
                .unwrap(),
            );
        }
        for entry in entries {
            let bytes = encode_audit(&entry).unwrap();
            assert_eq!(decode_audit(&bytes).unwrap(), entry);
        }
    }

    #[test]
    fn a_stored_audit_entry_that_no_transition_makes_is_refused() {
        let ent = |name: &str| EnterpriseId::new(name).unwrap();
        let change = every_change().remove(0);
        let request = |before: u64, checked_at: u64, allowed: bool| AuditCause::Request {
            enterprise: ent("ent-e"),
            before: Revision::new(before).unwrap(),
            change: Box::new(change.clone()),
            permission: Permission {
                allowed,
                checked_at: Revision::new(checked_at).unwrap(),
            },
        };
        let committed =
            |revision: u64, retired: Option<&str>, created: Option<&str>| AuditOutcome::Committed {
                revision: Revision::new(revision).unwrap(),
                retired: retired.map(ent),
                created: created.map(ent),
            };
        let retired_into = |enterprise: &str, revision: u64| AuditOutcome::RetiredInto {
            enterprise: ent(enterprise),
            revision: Revision::new(revision).unwrap(),
        };
        let split_from = |enterprise: &str| AuditOutcome::SplitFrom {
            enterprise: ent(enterprise),
            revision: Revision::FIRST,
        };
        let founded = AuditOutcome::Founded {
            revision: Revision::FIRST,
        };
        let impossible = [
            ("ent-e", AuditCause::Founding, committed(2, None, None)),
            ("ent-e", request(1, 1, true), founded),
            (
                "ent-e",
                request(2, 1, true),
                AuditOutcome::Refused(Refusal::EnterpriseIdTaken),
            ),
            (
                "ent-o",
                request(1, 1, true),
                AuditOutcome::Refused(Refusal::EnterpriseIdTaken),
            ),
            (
                "ent-e",
                request(1, 1, false),
                AuditOutcome::Refused(Refusal::EnterpriseIdTaken),
            ),
            ("ent-e", request(1, 1, false), committed(2, None, None)),
            ("ent-e", request(1, 1, true), committed(3, None, None)),
            ("ent-o", request(1, 1, true), committed(2, None, None)),
            (
                "ent-e",
                request(1, 1, true),
                committed(2, Some("ent-e"), None),
            ),
            (
                "ent-e",
                request(1, 1, true),
                committed(2, None, Some("ent-e")),
            ),
            (
                "ent-e",
                request(1, 1, true),
                committed(2, Some("ent-o"), Some("ent-o")),
            ),
            ("ent-o", request(1, 1, true), retired_into("ent-x", 2)),
            ("ent-e", request(1, 1, true), retired_into("ent-e", 2)),
            ("ent-o", request(1, 1, true), retired_into("ent-e", 3)),
            ("ent-o", request(1, 1, false), retired_into("ent-e", 2)),
            ("ent-o", request(1, 1, true), split_from("ent-x")),
            ("ent-e", request(1, 1, true), split_from("ent-e")),
        ];
        for (index, (enterprise, cause, outcome)) in impossible.into_iter().enumerate() {
            let entry = AuditEntry {
                enterprise: ent(enterprise),
                actor: Actor::Authority,
                at_ms: 0,
                cause,
                outcome,
            };
            assert!(entry.possible().is_err(), "case {index}");
            assert!(
                decode_audit(&encode_audit(&entry).unwrap()).is_err(),
                "case {index}"
            );
        }
    }

    #[test]
    fn a_stored_body_with_an_unknown_field_or_value_is_refused() {
        let mut stored: serde_json::Value =
            serde_json::from_slice(&encode_record(&full()).unwrap()).unwrap();
        stored["extra"] = serde_json::json!(1);
        assert!(decode_record(&serde_json::to_vec(&stored).unwrap()).is_err());
        let mut stored: serde_json::Value =
            serde_json::from_slice(&encode_record(&full()).unwrap()).unwrap();
        stored["people"][0]["standing"] = serde_json::json!("gone");
        assert!(decode_record(&serde_json::to_vec(&stored).unwrap()).is_err());
    }

    #[test]
    fn a_stored_person_says_awaits_listing_exactly_while_awaited() {
        for (listing, listed, awaits) in [
            (ProviderListing::Awaited, false, Some(true)),
            (ProviderListing::Listed, true, None),
            (ProviderListing::Delisted, false, None),
        ] {
            let mut record = full();
            for person in record.people.values_mut() {
                person.provider_listing = listing;
            }
            let bytes = encode_record(&record).unwrap();
            assert_eq!(decode_record(&bytes).unwrap(), record);
            let stored: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let person = &stored["people"][0];
            assert_eq!(person["providerListed"], listed);
            assert_eq!(
                person
                    .get("awaitsListing")
                    .and_then(serde_json::Value::as_bool),
                awaits
            );
            for (listed, awaits) in [(true, true), (true, false), (false, false)] {
                let mut changed = stored.clone();
                changed["people"][0]["providerListed"] = serde_json::json!(listed);
                changed["people"][0]["awaitsListing"] = serde_json::json!(awaits);
                assert!(decode_record(&serde_json::to_vec(&changed).unwrap()).is_err());
            }
        }
    }

    #[test]
    fn a_stored_org_keeps_a_leave_due_time_exactly_while_leaving() {
        let stored: serde_json::Value =
            serde_json::from_slice(&encode_record(&every_value()).unwrap()).unwrap();
        let orgs = stored["orgs"].as_array().unwrap().clone();
        for (index, row) in orgs.iter().enumerate() {
            let leaving = row["state"] == "leaving";
            let mut changed = stored.clone();
            changed["orgs"][index]["leaveDueAtMs"] = if leaving {
                serde_json::Value::Null
            } else {
                serde_json::json!(9)
            };
            assert!(
                decode_record(&serde_json::to_vec(&changed).unwrap()).is_err(),
                "a {} row with leaveDueAtMs {}",
                row["state"],
                changed["orgs"][index]["leaveDueAtMs"]
            );
        }
    }

    #[test]
    fn a_stored_body_naming_one_key_twice_is_refused() {
        for (field, index) in [
            ("orgs", 0),
            ("invites", 0),
            ("people", 0),
            ("publications", 0),
            ("offers", 0),
            ("withdrawn", 0),
            ("recoveries", 0),
            ("carry", 0),
        ] {
            let mut stored: serde_json::Value =
                serde_json::from_slice(&encode_record(&every_value()).unwrap()).unwrap();
            let item = stored[field][index].clone();
            stored[field].as_array_mut().unwrap().push(item);
            assert!(
                decode_record(&serde_json::to_vec(&stored).unwrap()).is_err(),
                "{field}"
            );
        }
        let mut stored: serde_json::Value =
            serde_json::from_slice(&encode_record(&full()).unwrap()).unwrap();
        stored["admins"]["people"] = serde_json::json!([pid(1).as_str(), pid(1).as_str()]);
        assert!(decode_record(&serde_json::to_vec(&stored).unwrap()).is_err());
    }
}
