use super::{
    groups::{membership_of, person_of, tree},
    org_rules::OrganizationStore,
    LocalStoreError, Registry,
};
use nessa_auth::{
    application::dto::MembershipStateDto, application::dto::PrincipalKindDto,
    application::org_offers::GatewayRegistration, application::org_offers::GuestAdmission,
    application::org_offers::GuestStatementSeal, application::org_offers::OfferAction,
    application::org_offers::OfferPolicyEvaluator, application::org_offers::OfferPolicyFacts,
    application::org_offers::OfferRefusal, application::org_offers::OfferRequest,
    application::org_offers::OrgOffers, application::org_offers::Reaching,
    application::org_offers::SealedStatement, application::org_offers::ShareOffer,
    application::org_offers::KEPT_GUEST_ADMISSIONS,
    application::org_offers::MAX_GATEWAY_PROOF_AGE_MS,
    application::org_offers::MAX_OFFERS_PER_SENDER, application::org_offers::MAX_OFFER_RELAY,
    application::org_offers::MAX_OFFER_TITLE, application::org_offers::MAX_ORG_OFFERS,
    application::org_offers::MAX_ORG_REGISTRATIONS, application::ports::Decision,
    application::ports::PortFuture, domain::org_statement::CLOCK_SKEW_MS,
    domain::org_statement::MAX_SESSION_LIFE_MS, domain::GroupId, domain::GroupStatus,
    domain::MembershipId, domain::OrganizationId, domain::OwnerRef, domain::PrincipalId,
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use serde::{Deserialize, Serialize};

const MAX_REQUEST_ID: usize = 200;
const KEPT_OFFER_TRANSITIONS: usize = 512;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredRegistration {
    organization_id: String,
    gateway_key: String,
    owner_id: String,
    proved_at_ms: u64,
    issued_at_ms: u64,
    until_ms: u64,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredOffer {
    id: String,
    request_id: String,
    organization_id: String,
    gateway_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<String>,
    from_id: String,
    subject_kind: String,
    subject_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    offered_at_ms: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredWithdrawn {
    organization_id: String,
    gateway_key: String,
    from_id: String,
    request_id: String,
    offer_id: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum OfferRecord {
    Registration(StoredRegistration),
    Offer(StoredOffer),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct OfferActor {
    principal: String,
    person: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cause", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum OfferChange {
    Registered {
        registration: StoredRegistration,
        by: OfferActor,
    },
    Replaced {
        record: OfferRecord,
        by: OfferActor,
    },
    Offered {
        offer: StoredOffer,
        by: OfferActor,
    },
    Withdrawn {
        offer: StoredOffer,
        by: OfferActor,
    },
    Lapsed {
        record: OfferRecord,
    },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredOfferTransition {
    sequence: u64,
    revision: u64,
    change: OfferChange,
    at: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredGuestAdmission {
    sequence: u64,
    revision: u64,
    organization_id: String,
    gateway_key: String,
    guest_key: String,
    by: OfferActor,
    decision: GuestDecision,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    offer_ids: Vec<String>,
    at: u64,
    until_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum GuestDecision {
    Issued,
    NoOffer,
}

#[derive(Clone, Copy)]
enum Operation {
    Expiry,
    Register,
    Offer,
    Withdraw,
    Admit,
}

fn change_of(
    operation: Operation,
    removed: bool,
    record: OfferRecord,
    actor: Option<&OfferActor>,
) -> Option<OfferChange> {
    let by = actor.cloned();
    Some(match (operation, removed, record) {
        (Operation::Expiry, true, record) => OfferChange::Lapsed { record },
        (Operation::Register, true, record) => OfferChange::Replaced { record, by: by? },
        (Operation::Register, false, OfferRecord::Registration(registration)) => {
            OfferChange::Registered {
                registration,
                by: by?,
            }
        }
        (Operation::Offer, false, OfferRecord::Offer(offer)) => {
            OfferChange::Offered { offer, by: by? }
        }
        (Operation::Withdraw, true, OfferRecord::Offer(offer)) => {
            OfferChange::Withdrawn { offer, by: by? }
        }
        _ => return None,
    })
}

fn fits(change: &OfferChange, revision: u64) -> bool {
    match change {
        OfferChange::Registered { registration, by } => registration.owner_id == by.person,
        OfferChange::Offered { offer, by } => {
            offer.from_id == by.person && offer.id == format!("offer-{revision}")
        }
        OfferChange::Withdrawn { offer, by } => offer.from_id == by.person,
        OfferChange::Replaced {
            record: OfferRecord::Offer(offer),
            by,
        } => offer.from_id != by.person,
        OfferChange::Replaced {
            record: OfferRecord::Registration(_),
            ..
        }
        | OfferChange::Lapsed { .. } => true,
    }
}

fn removed_offer(change: &OfferChange) -> Option<&StoredOffer> {
    match change {
        OfferChange::Withdrawn { offer, .. }
        | OfferChange::Replaced {
            record: OfferRecord::Offer(offer),
            ..
        }
        | OfferChange::Lapsed {
            record: OfferRecord::Offer(offer),
        } => Some(offer),
        _ => None,
    }
}

fn actor_of(change: &OfferChange) -> Option<&OfferActor> {
    match change {
        OfferChange::Registered { by, .. }
        | OfferChange::Replaced { by, .. }
        | OfferChange::Offered { by, .. }
        | OfferChange::Withdrawn { by, .. } => Some(by),
        OfferChange::Lapsed { .. } => None,
    }
}

fn actor_known(registry: &Registry, by: &OfferActor) -> bool {
    [&by.principal, &by.person].iter().all(|id| {
        registry
            .principals
            .iter()
            .any(|principal| &principal.id == *id)
    })
}

fn admissions_hold(registry: &Registry) -> bool {
    let issued = &registry.guest_admissions;
    issued.len() <= KEPT_GUEST_ADMISSIONS
        && issued
            .windows(2)
            .all(|pair| pair[0].sequence < pair[1].sequence && pair[0].revision < pair[1].revision)
        && issued.iter().all(|issuance| {
            issuance.revision <= registry.revision
                && actor_known(registry, &issuance.by)
                && (issuance.decision == GuestDecision::Issued) != issuance.offer_ids.is_empty()
                && issuance.offer_ids.len() <= MAX_ORG_OFFERS
                && issuance.until_ms > issuance.at
                && issuance.until_ms - issuance.at <= MAX_SESSION_LIFE_MS
                && DeviceKey::from_hex(&issuance.gateway_key).is_some()
                && DeviceKey::from_hex(&issuance.guest_key).is_some()
                && admission_offers_hold(registry, issuance)
        })
}

fn offer_on_record<'a>(registry: &'a Registry, id: &str) -> Option<&'a StoredOffer> {
    registry
        .share_offers
        .iter()
        .find(|live| live.id == id)
        .or_else(|| {
            registry
                .offer_transitions
                .iter()
                .find_map(|transition| match &transition.change {
                    OfferChange::Offered { offer, .. } if offer.id == id => Some(offer),
                    change => removed_offer(change).filter(|offer| offer.id == id),
                })
        })
}

fn admission_offers_hold(registry: &Registry, issuance: &StoredGuestAdmission) -> bool {
    issuance.offer_ids.iter().enumerate().all(|(at, id)| {
        !issuance.offer_ids[..at].contains(id)
            && id
                .strip_prefix("offer-")
                .and_then(|made| made.parse::<u64>().ok())
                .is_some_and(|made| made < issuance.revision)
            && offer_on_record(registry, id).is_none_or(|offer| {
                offer.organization_id == issuance.organization_id
                    && offer.gateway_key == issuance.gateway_key
                    && offer.offered_at_ms <= issuance.at
            })
    })
}

pub(super) fn history_holds(registry: &Registry) -> bool {
    admissions_hold(registry) && offer_history_holds(registry)
}

fn offer_history_holds(registry: &Registry) -> bool {
    let transitions = &registry.offer_transitions;
    transitions.iter().enumerate().all(|(at, transition)| {
        let later = &transitions[at + 1..];
        fits(&transition.change, transition.revision)
            && actor_of(&transition.change).is_none_or(|by| actor_known(registry, by))
            && removed_offer(&transition.change).is_none_or(|gone| {
                registry.share_offers.iter().all(|live| live.id != gone.id)
                    && !later.iter().any(|next| {
                        removed_offer(&next.change).is_some_and(|again| again.id == gone.id)
                    })
            }) && match &transition.change {
            OfferChange::Replaced { record, by } => later.iter().any(|next| {
                next.revision == transition.revision
                    && matches!(&next.change, OfferChange::Registered { registration, by: next_by }
                            if next_by == by
                                && registration.gateway_key == key_of(record))
            }),
            OfferChange::Offered { .. } => !later.iter().any(|next| {
                next.revision == transition.revision
                    && matches!(next.change, OfferChange::Offered { .. })
            }),
            _ => true,
        }
    })
}

fn key_of(record: &OfferRecord) -> &str {
    match record {
        OfferRecord::Registration(registration) => &registration.gateway_key,
        OfferRecord::Offer(offer) => &offer.gateway_key,
    }
}

pub(super) fn within_bounds(registry: &Registry) -> bool {
    registry.gateway_registrations.len() <= MAX_ORG_REGISTRATIONS
        && registry.share_offers.len() <= MAX_ORG_OFFERS
        && registry.offer_transitions.len() <= KEPT_OFFER_TRANSITIONS
        && registry.withdrawn_offers.len() <= MAX_ORG_OFFERS
        && registry
            .offer_transitions
            .windows(2)
            .all(|pair| pair[0].sequence < pair[1].sequence && pair[0].revision <= pair[1].revision)
        && registry
            .offer_transitions
            .iter()
            .all(|transition| transition.revision <= registry.revision)
}

fn records(registry: &Registry) -> Vec<OfferRecord> {
    registry
        .gateway_registrations
        .iter()
        .cloned()
        .map(OfferRecord::Registration)
        .chain(
            registry
                .share_offers
                .iter()
                .cloned()
                .map(OfferRecord::Offer),
        )
        .collect()
}

fn journal(
    registry: &mut Registry,
    before: &[OfferRecord],
    operation: Operation,
    actor: Option<&OfferActor>,
    at: u64,
) -> Result<(), OfferRefusal> {
    let after = records(registry);
    let removed = before
        .iter()
        .filter(|record| !after.contains(record))
        .map(|record| (true, record.clone()));
    let added = after
        .iter()
        .filter(|record| !before.contains(record))
        .map(|record| (false, record.clone()));
    let changes: Vec<_> = removed.chain(added).collect();
    for (gone, record) in changes {
        let change = change_of(operation, gone, record, actor)
            .filter(|change| fits(change, registry.revision))
            .ok_or(OfferRefusal::Unavailable)?;
        let sequence = registry
            .offer_transitions
            .last()
            .map_or(1, |last| last.sequence + 1);
        registry.offer_transitions.push(StoredOfferTransition {
            sequence,
            revision: registry.revision,
            change,
            at,
        });
    }
    let overflow = registry
        .offer_transitions
        .len()
        .saturating_sub(KEPT_OFFER_TRANSITIONS);
    registry.offer_transitions.drain(..overflow);
    Ok(())
}

fn person(
    registry: &Registry,
    organization: &OrganizationId,
    caller: &PrincipalId,
) -> Result<(PrincipalId, MembershipId), OfferRefusal> {
    let membership = membership_of(registry, organization, caller)
        .filter(|membership| membership.state == MembershipStateDto::Active)
        .ok_or(OfferRefusal::NotAMember)?;
    let person = person_of(registry, &membership.id);
    let principal = registry
        .memberships
        .iter()
        .find(|candidate| candidate.id == person && candidate.state == MembershipStateDto::Active)
        .filter(|candidate| {
            registry.principals.iter().any(|principal| {
                principal.id == candidate.principal_id && principal.kind == PrincipalKindDto::Human
            })
        })
        .ok_or(OfferRefusal::NotAMember)?;
    Ok((
        PrincipalId::new(principal.principal_id.clone()).map_err(|_| OfferRefusal::Unavailable)?,
        MembershipId::new(person.to_owned()).map_err(|_| OfferRefusal::Unavailable)?,
    ))
}

fn active(registry: &Registry, organization: &OrganizationId, principal: &str) -> bool {
    PrincipalId::new(principal.to_owned())
        .ok()
        .is_some_and(|principal| person(registry, organization, &principal).is_ok())
}

fn live_registration<'a>(
    registry: &'a Registry,
    organization: &OrganizationId,
    gateway_key: &str,
    now_ms: u64,
) -> Option<&'a StoredRegistration> {
    registry.gateway_registrations.iter().find(|stored| {
        stored.organization_id == organization.as_str()
            && stored.gateway_key == gateway_key
            && stored.until_ms > now_ms
    })
}

fn prune(registry: &mut Registry, now_ms: u64) {
    registry
        .gateway_registrations
        .retain(|stored| stored.until_ms > now_ms);
    let live = registry.gateway_registrations.clone();
    let held = |organization: &str, key: &str, from: &str| {
        live.iter().any(|stored| {
            stored.organization_id == organization
                && stored.gateway_key == key
                && stored.owner_id == from
        })
    };
    registry
        .share_offers
        .retain(|offer| held(&offer.organization_id, &offer.gateway_key, &offer.from_id));
    registry
        .withdrawn_offers
        .retain(|gone| held(&gone.organization_id, &gone.gateway_key, &gone.from_id));
}

fn keep_withdrawn(registry: &mut Registry, offer: &StoredOffer) {
    registry.withdrawn_offers.push(StoredWithdrawn {
        organization_id: offer.organization_id.clone(),
        gateway_key: offer.gateway_key.clone(),
        from_id: offer.from_id.clone(),
        request_id: offer.request_id.clone(),
        offer_id: offer.id.clone(),
    });
    let sender = |gone: &StoredWithdrawn| {
        gone.organization_id == offer.organization_id && gone.from_id == offer.from_id
    };
    if registry
        .withdrawn_offers
        .iter()
        .filter(|gone| sender(gone))
        .count()
        > MAX_OFFERS_PER_SENDER
    {
        if let Some(oldest) = registry.withdrawn_offers.iter().position(sender) {
            registry.withdrawn_offers.remove(oldest);
        }
    }
    let overflow = registry
        .withdrawn_offers
        .len()
        .saturating_sub(MAX_ORG_OFFERS);
    registry.withdrawn_offers.drain(..overflow);
}

fn offer_of(stored: &StoredOffer) -> Option<ShareOffer> {
    Some(ShareOffer {
        id: stored.id.clone(),
        gateway_key: DeviceKey::from_hex(&stored.gateway_key)?,
        relay: stored.relay.clone(),
        from: PrincipalId::new(stored.from_id.clone()).ok()?,
        subject: OwnerRef::parse(&stored.subject_kind, &stored.subject_id)?,
        title: stored.title.clone(),
        offered_at_ms: stored.offered_at_ms,
    })
}

fn subject_live(
    registry: &Registry,
    organization: &OrganizationId,
    subject: &OwnerRef,
) -> Result<bool, OfferRefusal> {
    Ok(match subject {
        OwnerRef::Person(principal) => {
            person(registry, organization, principal).is_ok_and(|(person, _)| &person == principal)
        }
        OwnerRef::Group(group) => tree(registry, organization)
            .map_err(|_| OfferRefusal::Unavailable)?
            .groups()
            .iter()
            .any(|live| &live.id == group && live.status == GroupStatus::Active),
    })
}

fn allowed(
    policy: &dyn OfferPolicyEvaluator,
    facts: OfferPolicyFacts<'_>,
) -> Result<bool, OfferRefusal> {
    policy
        .evaluate(&facts)
        .map(|decision| decision == Decision::Allow)
        .map_err(|_| OfferRefusal::Unavailable)
}

fn reaching(
    registry: &Registry,
    organization: &OrganizationId,
    caller: &PrincipalId,
    now_ms: u64,
    policy: &dyn OfferPolicyEvaluator,
) -> Result<Reaching, OfferRefusal> {
    let (person, membership) = person(registry, organization, caller)?;
    let groups: Vec<GroupId> = tree(registry, organization)
        .map_err(|_| OfferRefusal::Unavailable)?
        .closure(&membership);
    let mut offers = Vec::new();
    for offer in registry
        .share_offers
        .iter()
        .filter(|stored| stored.organization_id == organization.as_str())
        .filter(|stored| {
            live_registration(registry, organization, &stored.gateway_key, now_ms)
                .is_some_and(|live| live.owner_id == stored.from_id)
        })
        .filter(|stored| active(registry, organization, &stored.from_id))
        .filter_map(offer_of)
    {
        let reaches = allowed(
            policy,
            OfferPolicyFacts {
                action: OfferAction::Reach,
                person: &person,
                groups: &groups,
                registration_owner: None,
                offer_from: Some(&offer.from),
                subject: Some(&offer.subject),
            },
        )?;
        if reaches {
            offers.push(offer);
        }
    }
    Ok(Reaching {
        revision: registry.revision,
        person,
        groups,
        offers,
    })
}

fn sent(
    registry: &Registry,
    organization: &OrganizationId,
    caller: &PrincipalId,
    policy: &dyn OfferPolicyEvaluator,
) -> Result<Vec<ShareOffer>, OfferRefusal> {
    let (person, membership) = person(registry, organization, caller)?;
    let groups: Vec<GroupId> = tree(registry, organization)
        .map_err(|_| OfferRefusal::Unavailable)?
        .closure(&membership);
    let mut offers = Vec::new();
    for offer in registry
        .share_offers
        .iter()
        .filter(|stored| stored.organization_id == organization.as_str())
        .filter_map(offer_of)
    {
        let own = allowed(
            policy,
            OfferPolicyFacts {
                action: OfferAction::Withdraw,
                person: &person,
                groups: &groups,
                registration_owner: None,
                offer_from: Some(&offer.from),
                subject: Some(&offer.subject),
            },
        )?;
        if own {
            offers.push(offer);
        }
    }
    Ok(offers)
}

fn bounded_text(text: Option<&String>, most: usize) -> Result<(), OfferRefusal> {
    match text {
        Some(text) if text.is_empty() || text.len() > most => Err(OfferRefusal::Invalid),
        _ => Ok(()),
    }
}

impl OrganizationStore {
    async fn change_offers<T>(
        &self,
        now_ms: u64,
        organization: &OrganizationId,
        caller: &PrincipalId,
        operation: Operation,
        change: impl FnOnce(&mut Registry, &PrincipalId, &MembershipId) -> Result<T, OfferRefusal>,
    ) -> Result<T, OfferRefusal> {
        let mut slot = self
            .file
            .waited_slot()
            .await
            .map_err(|_| OfferRefusal::Unavailable)?;
        let current = slot.as_ref().ok_or(OfferRefusal::Unavailable)?;
        let mut registry = current.clone();
        registry.revision = registry
            .revision
            .checked_add(1)
            .ok_or(OfferRefusal::Capacity)?;
        let stored = records(&registry);
        prune(&mut registry, now_ms);
        journal(&mut registry, &stored, Operation::Expiry, None, now_ms)?;
        let pruned = records(&registry);
        let (person, membership) = person(&registry, organization, caller)?;
        let answer = change(&mut registry, &person, &membership)?;
        let actor = OfferActor {
            principal: caller.as_str().to_owned(),
            person: person.as_str().to_owned(),
        };
        journal(&mut registry, &pruned, operation, Some(&actor), now_ms)?;
        self.file.persist(&registry).map_err(|error| match error {
            LocalStoreError::Capacity => OfferRefusal::Capacity,
            _ => OfferRefusal::Unavailable,
        })?;
        let revision = registry.revision;
        *slot = Some(registry.clone());
        self.file
            .publish_snapshot(registry)
            .map_err(|_| OfferRefusal::Unavailable)?;
        self.file.publish_revision(revision);
        Ok(answer)
    }

    fn read_offers<T>(
        &self,
        read: impl FnOnce(&Registry) -> Result<T, OfferRefusal>,
    ) -> Result<T, OfferRefusal> {
        let mut answer = None;
        self.file
            .with_published_registry(|registry| {
                answer = Some(read(registry));
                Ok(())
            })
            .map_err(|_| OfferRefusal::Unavailable)?;
        answer.unwrap_or(Err(OfferRefusal::Unavailable))
    }
}

impl OrgOffers for OrganizationStore {
    fn register<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        registration: GatewayRegistration,
        now_ms: u64,
    ) -> PortFuture<'a, (), OfferRefusal> {
        Box::pin(async move {
            self.change_offers(
                now_ms,
                organization,
                caller,
                Operation::Register,
                |registry, person, _| {
                    if person != &registration.owner {
                        return Err(OfferRefusal::NotAMember);
                    }
                    let key = registration.gateway_key.hex();
                    let proved = registration.proved_at_ms;
                    if proved > now_ms.saturating_add(CLOCK_SKEW_MS)
                        || now_ms.saturating_sub(proved) > MAX_GATEWAY_PROOF_AGE_MS
                        || live_registration(registry, organization, &key, now_ms).is_some_and(
                            |held| {
                                held.proved_at_ms > proved
                                    || (held.proved_at_ms == proved
                                        && held.owner_id != person.as_str())
                            },
                        )
                    {
                        return Err(OfferRefusal::StaleProof);
                    }
                    registry.gateway_registrations.retain(|stored| {
                        !(stored.organization_id == organization.as_str()
                            && stored.gateway_key == key)
                    });
                    registry.share_offers.retain(|offer| {
                        !(offer.organization_id == organization.as_str()
                            && offer.gateway_key == key
                            && offer.from_id != person.as_str())
                    });
                    if registry.gateway_registrations.len() >= MAX_ORG_REGISTRATIONS {
                        return Err(OfferRefusal::Capacity);
                    }
                    registry.gateway_registrations.push(StoredRegistration {
                        organization_id: organization.as_str().to_owned(),
                        gateway_key: key,
                        owner_id: person.as_str().to_owned(),
                        proved_at_ms: proved,
                        issued_at_ms: registration.issued_at_ms,
                        until_ms: registration.until_ms,
                    });
                    Ok(())
                },
            )
            .await
        })
    }

    fn person<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
    ) -> PortFuture<'a, PrincipalId, OfferRefusal> {
        Box::pin(async move {
            self.read_offers(|registry| {
                person(registry, organization, caller).map(|(principal, _)| principal)
            })
        })
    }

    fn offer<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        request: OfferRequest,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, String, OfferRefusal> {
        Box::pin(async move {
            if request.request_id.trim().is_empty() || request.request_id.len() > MAX_REQUEST_ID {
                return Err(OfferRefusal::Invalid);
            }
            bounded_text(request.title.as_ref(), MAX_OFFER_TITLE)?;
            bounded_text(request.relay.as_ref(), MAX_OFFER_RELAY)?;
            self.change_offers(
                now_ms,
                organization,
                caller,
                Operation::Offer,
                |registry, person, membership| {
                    let key = request.gateway_key.hex();
                    if let Some(repeat) = registry.share_offers.iter().find(|offer| {
                        offer.organization_id == organization.as_str()
                            && offer.from_id == person.as_str()
                            && offer.request_id == request.request_id
                    }) {
                        return Ok(repeat.id.clone());
                    }
                    if let Some(gone) = registry.withdrawn_offers.iter().find(|gone| {
                        gone.organization_id == organization.as_str()
                            && gone.from_id == person.as_str()
                            && gone.request_id == request.request_id
                    }) {
                        return Ok(gone.offer_id.clone());
                    }
                    let owner = live_registration(registry, organization, &key, now_ms)
                        .and_then(|live| PrincipalId::new(live.owner_id.clone()).ok());
                    let groups = tree(registry, organization)
                        .map_err(|_| OfferRefusal::Unavailable)?
                        .closure(membership);
                    let registered = allowed(
                        policy,
                        OfferPolicyFacts {
                            action: OfferAction::Offer,
                            person,
                            groups: &groups,
                            registration_owner: owner.as_ref(),
                            offer_from: None,
                            subject: Some(&request.subject),
                        },
                    )?;
                    if !registered {
                        return Err(OfferRefusal::NotRegistered);
                    }
                    if !subject_live(registry, organization, &request.subject)? {
                        return Err(OfferRefusal::SubjectNotFound);
                    }
                    let sent = registry
                        .share_offers
                        .iter()
                        .filter(|offer| {
                            offer.organization_id == organization.as_str()
                                && offer.from_id == person.as_str()
                        })
                        .count();
                    if sent >= MAX_OFFERS_PER_SENDER
                        || registry.share_offers.len() >= MAX_ORG_OFFERS
                    {
                        return Err(OfferRefusal::Capacity);
                    }
                    let id = format!("offer-{}", registry.revision);
                    registry.share_offers.push(StoredOffer {
                        id: id.clone(),
                        request_id: request.request_id.clone(),
                        organization_id: organization.as_str().to_owned(),
                        gateway_key: key,
                        relay: request.relay.clone(),
                        from_id: person.as_str().to_owned(),
                        subject_kind: request.subject.kind().to_owned(),
                        subject_id: request.subject.id().to_owned(),
                        title: request.title.clone(),
                        offered_at_ms: now_ms,
                    });
                    Ok(id)
                },
            )
            .await
        })
    }

    fn withdraw<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        offer_id: &'a str,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, (), OfferRefusal> {
        Box::pin(async move {
            self.change_offers(
                now_ms,
                organization,
                caller,
                Operation::Withdraw,
                |registry, person, membership| {
                    let at = registry
                        .share_offers
                        .iter()
                        .position(|offer| {
                            offer.organization_id == organization.as_str() && offer.id == offer_id
                        })
                        .ok_or(OfferRefusal::NotFound)?;
                    let stored =
                        offer_of(&registry.share_offers[at]).ok_or(OfferRefusal::Unavailable)?;
                    let groups = tree(registry, organization)
                        .map_err(|_| OfferRefusal::Unavailable)?
                        .closure(membership);
                    let own = allowed(
                        policy,
                        OfferPolicyFacts {
                            action: OfferAction::Withdraw,
                            person,
                            groups: &groups,
                            registration_owner: None,
                            offer_from: Some(&stored.from),
                            subject: Some(&stored.subject),
                        },
                    )?;
                    if !own {
                        return Err(OfferRefusal::NotFound);
                    }
                    let withdrawn = registry.share_offers.remove(at);
                    keep_withdrawn(registry, &withdrawn);
                    Ok(())
                },
            )
            .await
        })
    }

    fn reaching<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, Reaching, OfferRefusal> {
        Box::pin(async move {
            self.read_offers(|registry| reaching(registry, organization, caller, now_ms, policy))
        })
    }

    fn sent<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        policy: &'a dyn OfferPolicyEvaluator,
    ) -> PortFuture<'a, Vec<ShareOffer>, OfferRefusal> {
        Box::pin(async move {
            self.read_offers(|registry| sent(registry, organization, caller, policy))
        })
    }

    fn admit_guest<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        admission: GuestAdmission,
        now_ms: u64,
        policy: &'a dyn OfferPolicyEvaluator,
        seal: &'a dyn GuestStatementSeal,
    ) -> PortFuture<'a, SealedStatement, OfferRefusal> {
        Box::pin(async move {
            if admission.until_ms <= now_ms || admission.until_ms - now_ms > MAX_SESSION_LIFE_MS {
                return Err(OfferRefusal::Invalid);
            }
            self.change_offers(
                now_ms,
                organization,
                caller,
                Operation::Admit,
                |registry, person, _| {
                    let mut found = reaching(registry, organization, caller, now_ms, policy)?;
                    found
                        .offers
                        .retain(|offer| offer.gateway_key == admission.gateway_key);
                    let by = OfferActor {
                        principal: caller.as_str().to_owned(),
                        person: person.as_str().to_owned(),
                    };
                    let ids: Vec<String> =
                        found.offers.iter().map(|offer| offer.id.clone()).collect();
                    found.revision = registry.revision;
                    let sealed = if ids.is_empty() {
                        None
                    } else {
                        Some(seal.seal(&found).ok_or(OfferRefusal::Unavailable)?)
                    };
                    let decision = if sealed.is_some() {
                        GuestDecision::Issued
                    } else {
                        GuestDecision::NoOffer
                    };
                    keep_admission(registry, organization, admission, by, decision, ids, now_ms);
                    Ok(sealed.ok_or(OfferRefusal::NoOffer))
                },
            )
            .await?
        })
    }
}

fn keep_admission(
    registry: &mut Registry,
    organization: &OrganizationId,
    admission: GuestAdmission,
    by: OfferActor,
    decision: GuestDecision,
    offer_ids: Vec<String>,
    at: u64,
) {
    let sequence = registry
        .guest_admissions
        .last()
        .map_or(1, |last| last.sequence + 1);
    registry.guest_admissions.push(StoredGuestAdmission {
        sequence,
        revision: registry.revision,
        organization_id: organization.as_str().to_owned(),
        gateway_key: admission.gateway_key.hex(),
        guest_key: admission.guest_key.hex(),
        by,
        decision,
        offer_ids,
        at,
        until_ms: admission.until_ms,
    });
    let overflow = registry
        .guest_admissions
        .len()
        .saturating_sub(KEPT_GUEST_ADMISSIONS);
    registry.guest_admissions.drain(..overflow);
}

#[cfg(test)]
#[path = "offers_tests.rs"]
mod tests;
