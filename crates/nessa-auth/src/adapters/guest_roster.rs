use crate::{
    application::{
        group_admin::{GroupClosure, GroupClosureReader},
        ports::{AccessError, Clock},
        session::{GuestSession, GuestSessionEnd, HeldGuests, GUEST_CREDENTIAL_PREFIX},
    },
    domain::{
        org_statement::{is_org_qualified, GuestSessionFacts},
        CredentialId, GroupId, OrganizationId, PrincipalId,
    },
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::sync::watch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestSlot {
    principal: PrincipalId,
    generation: u64,
}

impl GuestSlot {
    pub fn principal(&self) -> &PrincipalId {
        &self.principal
    }
}

pub struct Transition<'a> {
    _turn: tokio::sync::MutexGuard<'a, ()>,
}

#[derive(Default)]
struct Held {
    next: u64,
    live: HashMap<PrincipalId, (u64, GuestSession)>,
    last: HashMap<u64, Last>,
}

struct Last {
    session: GuestSession,
    end: Option<(GuestSessionEnd, Option<PrincipalId>)>,
}

pub struct Released {
    pub session: GuestSession,
    pub end: GuestSessionEnd,
    pub initiator: Option<PrincipalId>,
}

pub struct GuestRoster {
    organization: OrganizationId,
    registry: Arc<dyn GroupClosureReader>,
    clock: Arc<dyn Clock>,
    held: Mutex<Held>,
    transitions: tokio::sync::Mutex<()>,
    changed: watch::Sender<u64>,
}

impl GuestRoster {
    pub fn new(
        organization: OrganizationId,
        registry: Arc<dyn GroupClosureReader>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            organization,
            registry,
            clock,
            held: Mutex::default(),
            transitions: tokio::sync::Mutex::new(()),
            changed: watch::channel(0).0,
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn bump(&self) {
        self.changed
            .send_modify(|count| *count = count.wrapping_add(1));
    }

    pub async fn begin(&self) -> Transition<'_> {
        Transition {
            _turn: self.transitions.lock().await,
        }
    }

    pub fn hold(&self, _: &Transition<'_>, session: GuestSession) -> (GuestSlot, GuestSession) {
        let mut held = self.held();
        held.next += 1;
        let slot = GuestSlot {
            principal: session.principal().clone(),
            generation: held.next,
        };
        let credential = CredentialId::new(format!(
            "{GUEST_CREDENTIAL_PREFIX}{}.{}",
            session.guest_key().hex(),
            slot.generation
        ))
        .unwrap_or_else(|_| session.identity().context().credential_id().clone());
        let session = session.bound_to(credential);
        held.last.insert(
            slot.generation,
            Last {
                session: session.clone(),
                end: None,
            },
        );
        if let Some((replaced, _)) = held
            .live
            .insert(slot.principal.clone(), (slot.generation, session.clone()))
        {
            if let Some(last) = held.last.get_mut(&replaced) {
                last.end = Some((GuestSessionEnd::Replaced, None));
            }
        }
        drop(held);
        self.bump();
        (slot, session)
    }

    pub fn refresh(&self, _: &Transition<'_>, slot: &GuestSlot, session: GuestSession) -> bool {
        let mut held = self.held();
        let current = match held.live.get_mut(&slot.principal) {
            Some((generation, current)) if *generation == slot.generation => current,
            _ => return false,
        };
        if session.principal() != &slot.principal
            || session.guest_key() != current.guest_key()
            || !session.facts().newer_than(current.facts())
        {
            return false;
        }
        let session = session.bound_to(current.identity().context().credential_id().clone());
        *current = session.clone();
        if let Some(last) = held.last.get_mut(&slot.generation) {
            last.session = session;
        }
        drop(held);
        self.bump();
        true
    }

    pub fn current(&self, slot: &GuestSlot) -> Option<GuestSession> {
        let now = self.clock.unix_milliseconds();
        self.held()
            .live
            .get(&slot.principal)
            .filter(|(generation, session)| {
                *generation == slot.generation && now < session.until_ms()
            })
            .map(|(_, session)| session.clone())
    }

    pub fn current_by_credential(&self, credential: &CredentialId) -> Option<GuestSession> {
        let now = self.clock.unix_milliseconds();
        self.held()
            .live
            .values()
            .map(|(_, session)| session)
            .find(|session| {
                session.identity().context().credential_id() == credential
                    && now < session.until_ms()
            })
            .cloned()
    }

    pub fn refresh_by_credential(
        &self,
        transition: &Transition<'_>,
        credential: &CredentialId,
        session: GuestSession,
    ) -> bool {
        let slot = self
            .held()
            .live
            .iter()
            .find(|(_, (_, held))| held.identity().context().credential_id() == credential)
            .map(|(principal, (generation, _))| GuestSlot {
                principal: principal.clone(),
                generation: *generation,
            });
        slot.is_some_and(|slot| self.refresh(transition, &slot, session))
    }

    pub fn release(&self, _: &Transition<'_>, slot: &GuestSlot) -> Option<Released> {
        let now = self.clock.unix_milliseconds();
        let mut held = self.held();
        let last = held.last.remove(&slot.generation).map(|last| {
            let (end, initiator) = last.end.unwrap_or(if now < last.session.until_ms() {
                (GuestSessionEnd::Closed, None)
            } else {
                (GuestSessionEnd::Expired, None)
            });
            Released {
                session: last.session,
                end,
                initiator,
            }
        });
        if held
            .live
            .get(&slot.principal)
            .is_some_and(|(generation, _)| *generation == slot.generation)
        {
            held.live.remove(&slot.principal);
            drop(held);
            self.bump();
        }
        last
    }

    pub fn release_all(&self, _: &Transition<'_>, initiator: &PrincipalId) {
        let emptied = {
            let mut held = self.held();
            let any = !held.live.is_empty();
            let ended: Vec<u64> = held
                .live
                .drain()
                .map(|(_, (generation, _))| generation)
                .collect();
            for generation in ended {
                if let Some(last) = held.last.get_mut(&generation) {
                    last.end = Some((GuestSessionEnd::Unlinked, Some(initiator.clone())));
                }
            }
            any
        };
        if emptied {
            self.bump();
        }
    }

    pub fn earliest_until_ms(&self) -> Option<u64> {
        self.held()
            .live
            .values()
            .map(|(_, session)| session.until_ms())
            .min()
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }
}

impl HeldGuests for GuestRoster {
    fn held_facts(&self, principal: &PrincipalId) -> Option<GuestSessionFacts> {
        let now = self.clock.unix_milliseconds();
        self.held()
            .live
            .get(principal)
            .filter(|(_, session)| now < session.until_ms())
            .map(|(_, session)| session.facts().clone())
    }
}

impl GroupClosureReader for GuestRoster {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        if !is_org_qualified(principal.as_str()) {
            return self.registry.closure(organization, principal);
        }
        if organization != &self.organization {
            return Err(AccessError::Denied);
        }
        let now = self.clock.unix_milliseconds();
        let held = self.held();
        let Some((_, session)) = held.live.get(principal) else {
            return Err(AccessError::Denied);
        };
        if now >= session.until_ms() {
            return Err(AccessError::InactiveMembership);
        }
        let facts = session.facts();
        Ok(GroupClosure {
            revision: facts.registry_revision(),
            groups: facts
                .qualified_groups()
                .into_iter()
                .filter_map(|id| GroupId::new(id).ok())
                .collect(),
        })
    }
}

#[cfg(test)]
#[path = "guest_roster_tests.rs"]
mod tests;
