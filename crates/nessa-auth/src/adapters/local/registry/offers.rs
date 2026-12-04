use super::{
    groups::{membership_of, person_of, tree},
    LocalCredentialStore, LocalStoreError, Registry,
};
use crate::{
    application::{
        dto::{MembershipStateDto, PrincipalKindDto},
        org_offers::{
            GatewayRegistration, OfferRefusal, OfferRequest, OrgOffers, Reaching, ShareOffer,
            MAX_OFFERS_PER_SENDER, MAX_OFFER_RELAY, MAX_OFFER_TITLE, MAX_ORG_OFFERS,
            MAX_ORG_REGISTRATIONS,
        },
        ports::PortFuture,
    },
    domain::{
        pairing::DeviceKey, GroupId, GroupStatus, MembershipId, OrganizationId, OwnerRef,
        PrincipalId,
    },
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const MAX_REQUEST_ID: usize = 200;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredRegistration {
    organization_id: String,
    gateway_key: String,
    owner_id: String,
    issued_at_ms: u64,
    until_ms: u64,
}

#[derive(Clone, Serialize, Deserialize)]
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

pub(super) fn within_bounds(registry: &Registry) -> bool {
    registry.gateway_registrations.len() <= MAX_ORG_REGISTRATIONS
        && registry.share_offers.len() <= MAX_ORG_OFFERS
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
    registry.share_offers.retain(|offer| {
        live.iter().any(|stored| {
            stored.organization_id == offer.organization_id
                && stored.gateway_key == offer.gateway_key
                && stored.owner_id == offer.from_id
        })
    });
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

fn reaching(
    registry: &Registry,
    organization: &OrganizationId,
    caller: &PrincipalId,
    now_ms: u64,
) -> Result<Reaching, OfferRefusal> {
    let (person, membership) = person(registry, organization, caller)?;
    let groups: Vec<GroupId> = tree(registry, organization)
        .map_err(|_| OfferRefusal::Unavailable)?
        .closure(&membership);
    let offers = registry
        .share_offers
        .iter()
        .filter(|stored| stored.organization_id == organization.as_str())
        .filter(|stored| {
            live_registration(registry, organization, &stored.gateway_key, now_ms)
                .is_some_and(|live| live.owner_id == stored.from_id)
        })
        .filter(|stored| active(registry, organization, &stored.from_id))
        .filter_map(offer_of)
        .filter(|offer| match &offer.subject {
            OwnerRef::Person(principal) => principal == &person,
            OwnerRef::Group(group) => groups.contains(group),
        })
        .collect();
    Ok(Reaching {
        revision: registry.revision,
        person,
        groups,
        offers,
    })
}

fn bounded_text(text: Option<&String>, most: usize) -> Result<(), OfferRefusal> {
    match text {
        Some(text) if text.is_empty() || text.len() > most => Err(OfferRefusal::Invalid),
        _ => Ok(()),
    }
}

impl LocalCredentialStore {
    async fn change_offers<T>(
        &self,
        now_ms: u64,
        change: impl FnOnce(&mut Registry) -> Result<T, OfferRefusal>,
    ) -> Result<T, OfferRefusal> {
        let fence = Arc::clone(&self.admission).write_owned().await;
        let mut slot = self
            .fenced_slot(fence)
            .map_err(|_| OfferRefusal::Unavailable)?;
        let current = slot.as_ref().ok_or(OfferRefusal::Unavailable)?;
        let mut registry = current.clone();
        prune(&mut registry, now_ms);
        let answer = change(&mut registry)?;
        registry.revision = registry
            .revision
            .checked_add(1)
            .ok_or(OfferRefusal::Capacity)?;
        self.persist(&registry).map_err(|error| match error {
            LocalStoreError::Capacity => OfferRefusal::Capacity,
            _ => OfferRefusal::Unavailable,
        })?;
        let revision = registry.revision;
        *slot = Some(registry.clone());
        self.publish_snapshot(registry)
            .map_err(|_| OfferRefusal::Unavailable)?;
        self.publish_revision(revision);
        Ok(answer)
    }

    fn read_offers<T>(
        &self,
        read: impl FnOnce(&Registry) -> Result<T, OfferRefusal>,
    ) -> Result<T, OfferRefusal> {
        let mut answer = None;
        self.with_published_registry(|registry| {
            answer = Some(read(registry));
            Ok(())
        })
        .map_err(|_| OfferRefusal::Unavailable)?;
        answer.unwrap_or(Err(OfferRefusal::Unavailable))
    }
}

impl OrgOffers for LocalCredentialStore {
    fn register<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        registration: GatewayRegistration,
        now_ms: u64,
    ) -> PortFuture<'a, (), OfferRefusal> {
        Box::pin(async move {
            self.change_offers(now_ms, |registry| {
                let (person, _) = person(registry, organization, caller)?;
                if person != registration.owner {
                    return Err(OfferRefusal::NotAMember);
                }
                let key = registration.gateway_key.hex();
                registry.gateway_registrations.retain(|stored| {
                    !(stored.organization_id == organization.as_str() && stored.gateway_key == key)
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
                    issued_at_ms: registration.issued_at_ms,
                    until_ms: registration.until_ms,
                });
                Ok(())
            })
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
    ) -> PortFuture<'a, String, OfferRefusal> {
        Box::pin(async move {
            if request.request_id.trim().is_empty() || request.request_id.len() > MAX_REQUEST_ID {
                return Err(OfferRefusal::Invalid);
            }
            bounded_text(request.title.as_ref(), MAX_OFFER_TITLE)?;
            bounded_text(request.relay.as_ref(), MAX_OFFER_RELAY)?;
            self.change_offers(now_ms, |registry| {
                let (person, _) = person(registry, organization, caller)?;
                let key = request.gateway_key.hex();
                if let Some(repeat) = registry.share_offers.iter().find(|offer| {
                    offer.organization_id == organization.as_str()
                        && offer.from_id == person.as_str()
                        && offer.request_id == request.request_id
                }) {
                    return Ok(repeat.id.clone());
                }
                let registered = live_registration(registry, organization, &key, now_ms)
                    .is_some_and(|live| live.owner_id == person.as_str());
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
                if sent >= MAX_OFFERS_PER_SENDER || registry.share_offers.len() >= MAX_ORG_OFFERS {
                    return Err(OfferRefusal::Capacity);
                }
                let id = format!("offer-{}", registry.revision.saturating_add(1));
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
            })
            .await
        })
    }

    fn withdraw<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        offer_id: &'a str,
        now_ms: u64,
    ) -> PortFuture<'a, (), OfferRefusal> {
        Box::pin(async move {
            self.change_offers(now_ms, |registry| {
                let (person, _) = person(registry, organization, caller)?;
                let before = registry.share_offers.len();
                registry.share_offers.retain(|offer| {
                    !(offer.organization_id == organization.as_str()
                        && offer.from_id == person.as_str()
                        && offer.id == offer_id)
                });
                if registry.share_offers.len() == before {
                    return Err(OfferRefusal::NotFound);
                }
                Ok(())
            })
            .await
        })
    }

    fn reaching<'a>(
        &'a self,
        organization: &'a OrganizationId,
        caller: &'a PrincipalId,
        now_ms: u64,
    ) -> PortFuture<'a, Reaching, OfferRefusal> {
        Box::pin(async move {
            self.read_offers(|registry| reaching(registry, organization, caller, now_ms))
        })
    }
}

#[cfg(test)]
#[path = "offers_tests.rs"]
mod tests;
