use crate::{
    application::{
        group_admin::{GroupClosure, GroupClosureReader},
        ports::{AccessError, Clock, PortFuture, RegistryFence},
        session::{GuestSession, HeldGuests, SessionEnd, GUEST_CREDENTIAL_PREFIX},
    },
    domain::{
        org_statement::{is_org_qualified, GuestSessionFacts},
        pairing::DeviceKey,
        CredentialId, GroupId, OrganizationId, PrincipalId,
    },
};
use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::sync::watch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestSlot {
    principal: PrincipalId,
    generation: u64,
}

pub struct GuestTicket {
    generation: u64,
    credential: CredentialId,
}

impl GuestTicket {
    pub fn session(&self) -> &CredentialId {
        &self.credential
    }
}

impl GuestSlot {
    pub fn principal(&self) -> &PrincipalId {
        &self.principal
    }
}

pub struct Transition {
    _turn: tokio::sync::OwnedRwLockWriteGuard<()>,
}

#[derive(Default)]
struct Held {
    next: u64,
    live: HashMap<PrincipalId, (u64, GuestSession)>,
    last: HashMap<u64, Last>,
}

struct Last {
    session: GuestSession,
    end: Option<(SessionEnd, Option<PrincipalId>)>,
}

pub struct Released {
    pub session: GuestSession,
    pub end: SessionEnd,
    pub initiator: Option<PrincipalId>,
}

pub struct GuestRoster {
    organization: OrganizationId,
    registry: Arc<dyn GroupClosureReader>,
    clock: Arc<dyn Clock>,
    held: Mutex<Held>,
    transitions: Arc<tokio::sync::RwLock<()>>,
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
            transitions: Arc::new(tokio::sync::RwLock::new(())),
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

    #[cfg(test)]
    pub(crate) async fn begin(&self) -> Transition {
        Transition {
            _turn: Arc::clone(&self.transitions).write_owned().await,
        }
    }

    pub async fn transact<F, Work, T>(&self, work: F) -> T
    where
        F: FnOnce(Transition) -> Work + Send + 'static,
        Work: Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        let transitions = Arc::clone(&self.transitions);
        let settled = tokio::spawn(async move {
            let transition = Transition {
                _turn: transitions.write_owned().await,
            };
            work(transition).await
        })
        .await;
        match settled {
            Ok(value) => value,
            Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
            Err(_) => std::future::pending().await,
        }
    }

    pub async fn steady(&self) -> tokio::sync::OwnedRwLockReadGuard<()> {
        Arc::clone(&self.transitions).read_owned().await
    }

    pub fn mint(&self, _: &Transition, key: &DeviceKey) -> Option<GuestTicket> {
        let mut held = self.held();
        held.next += 1;
        let generation = held.next;
        let credential = CredentialId::new(format!(
            "{GUEST_CREDENTIAL_PREFIX}{}.{generation}",
            key.hex()
        ))
        .ok()?;
        Some(GuestTicket {
            generation,
            credential,
        })
    }

    pub fn hold(
        &self,
        _: &Transition,
        ticket: GuestTicket,
        session: GuestSession,
    ) -> (GuestSlot, GuestSession) {
        let mut held = self.held();
        let slot = GuestSlot {
            principal: session.principal().clone(),
            generation: ticket.generation,
        };
        let session = nessa_auth_ports::for_stores::bind_guest_session(session, ticket.credential);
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
                last.end = Some((SessionEnd::Replaced, None));
            }
        }
        drop(held);
        self.bump();
        (slot, session)
    }

    pub fn refresh(&self, _: &Transition, slot: &GuestSlot, session: GuestSession) -> bool {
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
        let session = nessa_auth_ports::for_stores::bind_guest_session(
            session,
            current.identity().context().credential_id().clone(),
        );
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

    pub fn ended_by_credential(&self, credential: &CredentialId) -> Option<SessionEnd> {
        self.held()
            .last
            .values()
            .find(|last| last.session.identity().context().credential_id() == credential)
            .and_then(|last| last.end.as_ref().map(|(end, _)| *end))
    }

    pub fn refresh_by_credential(
        &self,
        transition: &Transition,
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

    pub fn release(&self, _: &Transition, slot: &GuestSlot) -> Option<Released> {
        let now = self.clock.unix_milliseconds();
        let mut held = self.held();
        let last = held.last.remove(&slot.generation).map(|last| {
            let (end, initiator) = last.end.unwrap_or(if now < last.session.until_ms() {
                (SessionEnd::Closed, None)
            } else {
                (SessionEnd::Expired, None)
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

    pub fn release_all(&self, _: &Transition, initiator: &PrincipalId) {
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
                    last.end = Some((SessionEnd::Unlinked, Some(initiator.clone())));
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
            stands_for: None,
        })
    }
}

pub struct GuestFence {
    pub roster: Arc<GuestRoster>,
    pub registry: Arc<dyn RegistryFence>,
}

impl RegistryFence for GuestFence {
    fn steady(&self) -> PortFuture<'_, Box<dyn Send>> {
        Box::pin(async move {
            let guests = self.roster.steady().await;
            let registry = self.registry.steady().await?;
            Ok(Box::new((guests, registry)) as Box<dyn Send>)
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/guest_roster_tests.rs"]
mod tests;
