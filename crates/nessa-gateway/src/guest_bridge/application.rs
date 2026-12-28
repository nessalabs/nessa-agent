use futures_util::{future::BoxFuture, Sink, Stream};
use nessa_auth::{
    application::org_link::LinkUseFacts, application::org_link::LinkUsePolicy,
    application::org_link::OrgLink,
};
use nessa_auth::{
    application::ports::AccessError, application::ports::Clock, application::ports::PortFuture,
};
use nessa_auth::{
    domain::org_statement::accept_guest_dial, domain::org_statement::GuestSessionFacts,
    domain::org_statement::StatementRefusal, domain::org_statement::VerifiedStatement,
};
use nessa_auth::{domain::OrganizationId, domain::PrincipalId};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use std::collections::HashMap;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::{mpsc, watch};

pub const MAX_GUEST_DIALS: usize = 16;

const REFRESHES_WAITING: usize = 4;

pub trait GuestConnection:
    Stream<Item = io::Result<Vec<u8>>> + Sink<Vec<u8>, Error = io::Error> + Send
{
}
impl<T> GuestConnection for T where
    T: Stream<Item = io::Result<Vec<u8>>> + Sink<Vec<u8>, Error = io::Error> + Send
{
}

pub type GuestLink = Pin<Box<dyn GuestConnection>>;

pub struct GuestRoute {
    pub relay: String,
    pub gateway: DeviceKey,
    pub statement: String,
}

pub type StatementOpener = fn(&str) -> Result<VerifiedStatement, StatementRefusal>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialFailure {
    Away,
    Unreachable,
}

pub struct HeldLink {
    pub link: OrgLink,
    pub linked_by: PrincipalId,
}

pub trait HeldLinks: Send + Sync {
    fn held(&self) -> PortFuture<'_, Option<HeldLink>, AccessError>;
}

pub trait GuestDialer: Send + Sync {
    fn dial(&self, route: GuestRoute) -> BoxFuture<'static, Result<GuestLink, DialFailure>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialRefusal {
    NotLinked,
    NotTheLinker,
    NotDialed,
    Capacity,
    Unavailable,
    Statement(StatementRefusal),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeEnd {
    Replaced,
    HungUp { by: PrincipalId },
    Unlinked,
    RefreshRefused,
}

pub struct BridgeLease {
    pub id: u64,
    pub route: GuestRoute,
    pub ended: watch::Receiver<Option<BridgeEnd>>,
    pub refreshes: mpsc::Receiver<String>,
}

struct BridgeSlot {
    id: u64,
    end: watch::Sender<Option<BridgeEnd>>,
    refresh: mpsc::Sender<String>,
}

struct Dial {
    statement: String,
    facts: GuestSessionFacts,
    bridge: Option<BridgeSlot>,
}

pub struct GuestBridges {
    guest_key: DeviceKey,
    open: StatementOpener,
    clock: Arc<dyn Clock>,
    dialer: Arc<dyn GuestDialer>,
    uses: Arc<dyn LinkUsePolicy>,
    dials: Mutex<Dials>,
}

#[derive(Default)]
struct Dials {
    held: HashMap<DeviceKey, Dial>,
    next_bridge: u64,
    under: Option<Holder>,
}

#[derive(Clone, PartialEq, Eq)]
struct Holder {
    organization: OrganizationId,
    person: PrincipalId,
    linked_by: PrincipalId,
}

impl Dials {
    fn follow(&mut self, under: Option<Holder>) {
        if self.under == under {
            return;
        }
        for (_, dial) in self.held.drain() {
            if let Some(bridge) = dial.bridge {
                let _ = bridge.end.send(Some(BridgeEnd::Unlinked));
            }
        }
        self.under = under;
    }
}

struct Linked {
    link: OrgLink,
    relay: String,
    person: PrincipalId,
    linked_by: PrincipalId,
}

impl GuestBridges {
    pub fn new(
        guest_key: DeviceKey,
        open: StatementOpener,
        clock: Arc<dyn Clock>,
        dialer: Arc<dyn GuestDialer>,
        uses: Arc<dyn LinkUsePolicy>,
    ) -> Self {
        Self {
            guest_key,
            open,
            clock,
            dialer,
            uses,
            dials: Mutex::new(Dials::default()),
        }
    }

    fn dials(&self) -> MutexGuard<'_, Dials> {
        self.dials.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn under(&self, linked: &Linked) -> MutexGuard<'_, Dials> {
        let mut dials = self.dials();
        dials.follow(Some(Holder {
            organization: linked.link.organization().clone(),
            person: linked.person.clone(),
            linked_by: linked.linked_by.clone(),
        }));
        dials
    }

    pub async fn follow_link(&self, links: &dyn HeldLinks) {
        if let Ok(linked) = self.linked(links).await {
            drop(self.under(&linked));
        }
    }

    async fn linked(&self, links: &dyn HeldLinks) -> Result<Linked, DialRefusal> {
        let linked = self.read_link(links).await;
        if matches!(linked, Err(DialRefusal::NotLinked)) {
            self.dials().follow(None);
        }
        linked
    }

    async fn linked_for(
        &self,
        links: &dyn HeldLinks,
        caller: &PrincipalId,
    ) -> Result<Linked, DialRefusal> {
        let linked = self.linked(links).await?;
        let facts = LinkUseFacts {
            caller,
            linked_by: &linked.linked_by,
        };
        match self.uses.admits(&facts) {
            Ok(true) => Ok(linked),
            Ok(false) => Err(DialRefusal::NotTheLinker),
            Err(_) => Err(DialRefusal::Unavailable),
        }
    }

    async fn read_link(&self, links: &dyn HeldLinks) -> Result<Linked, DialRefusal> {
        let HeldLink { link, linked_by } = links
            .held()
            .await
            .map_err(|_| DialRefusal::Unavailable)?
            .ok_or(DialRefusal::NotLinked)?;
        let relay = link.relay().ok_or(DialRefusal::NotLinked)?.to_owned();
        let registration = (self.open)(link.registration()).map_err(|_| DialRefusal::NotLinked)?;
        let person = registration
            .registered_owner()
            .ok_or(DialRefusal::NotLinked)?
            .clone();
        Ok(Linked {
            link,
            relay,
            person,
            linked_by,
        })
    }

    pub async fn key(
        &self,
        links: &dyn HeldLinks,
        caller: &PrincipalId,
    ) -> Result<DeviceKey, DialRefusal> {
        let linked = self.linked_for(links, caller).await?;
        drop(self.under(&linked));
        Ok(self.guest_key)
    }

    pub async fn dial(
        &self,
        links: &dyn HeldLinks,
        caller: &PrincipalId,
        gateway: DeviceKey,
        sealed: String,
    ) -> Result<(), DialRefusal> {
        let linked = self.linked_for(links, caller).await?;
        let verified = (self.open)(&sealed).map_err(DialRefusal::Statement)?;
        let now = self.clock.unix_milliseconds();
        let facts = accept_guest_dial(
            &verified,
            &linked.link.trust(),
            &gateway,
            &self.guest_key,
            &linked.person,
            now,
        )
        .map_err(DialRefusal::Statement)?;
        let mut dials = self.under(&linked);
        sweep(&mut dials.held, now);
        let full = dials.held.len() >= MAX_GUEST_DIALS;
        match dials.held.get_mut(&gateway) {
            Some(held) => {
                if facts.newer_than(&held.facts) {
                    held.statement = sealed.clone();
                    held.facts = facts;
                    if let Some(bridge) = &held.bridge {
                        if bridge.refresh.try_send(sealed).is_err() {
                            let _ = bridge.end.send(Some(BridgeEnd::RefreshRefused));
                        }
                    }
                }
                Ok(())
            }
            None if full => Err(DialRefusal::Capacity),
            None => {
                dials.held.insert(
                    gateway,
                    Dial {
                        statement: sealed,
                        facts,
                        bridge: None,
                    },
                );
                Ok(())
            }
        }
    }

    pub async fn hang_up(
        &self,
        links: &dyn HeldLinks,
        gateway: &DeviceKey,
        by: &PrincipalId,
    ) -> Result<(), DialRefusal> {
        let linked = self.linked_for(links, by).await?;
        if let Some(dial) = self.under(&linked).held.remove(gateway) {
            if let Some(bridge) = dial.bridge {
                let _ = bridge.end.send(Some(BridgeEnd::HungUp { by: by.clone() }));
            }
        }
        Ok(())
    }

    pub async fn open_bridge(
        &self,
        links: &dyn HeldLinks,
        caller: &PrincipalId,
        gateway: &DeviceKey,
    ) -> Result<BridgeLease, DialRefusal> {
        let linked = self.linked_for(links, caller).await?;
        let now = self.clock.unix_milliseconds();
        let mut dials = self.under(&linked);
        sweep(&mut dials.held, now);
        dials.next_bridge += 1;
        let id = dials.next_bridge;
        let dial = dials
            .held
            .get_mut(gateway)
            .filter(|dial| dial.facts.until_ms() > now)
            .ok_or(DialRefusal::NotDialed)?;
        let (end, ended) = watch::channel(None);
        let (refresh, refreshes) = mpsc::channel(REFRESHES_WAITING);
        if let Some(older) = dial.bridge.replace(BridgeSlot { id, end, refresh }) {
            let _ = older.end.send(Some(BridgeEnd::Replaced));
        }
        Ok(BridgeLease {
            id,
            route: GuestRoute {
                relay: linked.relay,
                gateway: *gateway,
                statement: dial.statement.clone(),
            },
            ended,
            refreshes,
        })
    }

    pub fn bridge_closed(&self, gateway: &DeviceKey, id: u64) {
        let mut dials = self.dials();
        if let Some(dial) = dials.held.get_mut(gateway) {
            if dial.bridge.as_ref().is_some_and(|bridge| bridge.id == id) {
                dial.bridge = None;
            }
        }
    }

    pub fn refresh_refused(&self, gateway: &DeviceKey, id: u64) {
        let dials = self.dials();
        if let Some(bridge) = dials
            .held
            .get(gateway)
            .and_then(|dial| dial.bridge.as_ref())
            .filter(|bridge| bridge.id == id)
        {
            let _ = bridge.end.send(Some(BridgeEnd::RefreshRefused));
        }
    }

    pub fn dialer(&self) -> &Arc<dyn GuestDialer> {
        &self.dialer
    }

    pub fn held(&self) -> usize {
        self.dials().held.len()
    }
}

fn sweep(held: &mut HashMap<DeviceKey, Dial>, now_ms: u64) {
    held.retain(|_, dial| dial.bridge.is_some() || dial.facts.until_ms() > now_ms);
}

#[cfg(test)]
#[path = "../../tests/guest_bridge/application_tests.rs"]
mod tests;
