use futures_util::{future::BoxFuture, Sink, Stream};
use nessa_auth::adapters::org_statement::open;
use nessa_auth::adapters::pairing::NativeIdentity;
use nessa_auth::application::org_link::{OrgLink, OrgLinks};
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::org_statement::{
    accept_guest_dial, GuestSessionFacts, StatementBody, StatementRefusal,
};
use nessa_auth::domain::{pairing::DeviceKey, PrincipalId};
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
    pub identity: Arc<NativeIdentity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialFailure {
    Away,
    Unreachable,
}

pub trait GuestDialer: Send + Sync {
    fn dial(&self, route: GuestRoute) -> BoxFuture<'static, Result<GuestLink, DialFailure>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialRefusal {
    NotLinked,
    Capacity,
    Unavailable,
    Statement(StatementRefusal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeEnd {
    Replaced,
    HungUp,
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
    identity: Arc<NativeIdentity>,
    clock: Arc<dyn Clock>,
    dialer: Arc<dyn GuestDialer>,
    dials: Mutex<Dials>,
}

#[derive(Default)]
struct Dials {
    held: HashMap<DeviceKey, Dial>,
    next_bridge: u64,
}

struct Linked {
    link: OrgLink,
    relay: String,
    person: PrincipalId,
}

impl GuestBridges {
    pub fn new(
        identity: Arc<NativeIdentity>,
        clock: Arc<dyn Clock>,
        dialer: Arc<dyn GuestDialer>,
    ) -> Self {
        Self {
            identity,
            clock,
            dialer,
            dials: Mutex::new(Dials::default()),
        }
    }

    fn dials(&self) -> MutexGuard<'_, Dials> {
        self.dials.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn linked(links: &dyn OrgLinks) -> Result<Linked, DialRefusal> {
        let link = links
            .current()
            .await
            .map_err(|_| DialRefusal::Unavailable)?
            .ok_or(DialRefusal::NotLinked)?;
        let relay = link.relay().ok_or(DialRefusal::NotLinked)?.to_owned();
        let registration = open(link.registration()).map_err(|_| DialRefusal::NotLinked)?;
        let StatementBody::GatewayRegistration { owner, .. } = registration.statement().body()
        else {
            return Err(DialRefusal::NotLinked);
        };
        let person = owner.clone();
        Ok(Linked {
            link,
            relay,
            person,
        })
    }

    pub async fn key(&self, links: &dyn OrgLinks) -> Result<DeviceKey, DialRefusal> {
        Self::linked(links).await?;
        Ok(self.identity.device_key())
    }

    pub async fn dial(
        &self,
        links: &dyn OrgLinks,
        gateway: DeviceKey,
        sealed: String,
    ) -> Result<(), DialRefusal> {
        let linked = Self::linked(links).await?;
        let verified = open(&sealed).map_err(DialRefusal::Statement)?;
        let now = self.clock.unix_milliseconds();
        let facts = accept_guest_dial(
            &verified,
            &linked.link.trust(),
            &gateway,
            &self.identity.device_key(),
            &linked.person,
            now,
        )
        .map_err(DialRefusal::Statement)?;
        let mut dials = self.dials();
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
        links: &dyn OrgLinks,
        gateway: &DeviceKey,
    ) -> Result<(), DialRefusal> {
        Self::linked(links).await?;
        if let Some(dial) = self.dials().held.remove(gateway) {
            if let Some(bridge) = dial.bridge {
                let _ = bridge.end.send(Some(BridgeEnd::HungUp));
            }
        }
        Ok(())
    }

    pub async fn open_bridge(
        &self,
        links: &dyn OrgLinks,
        gateway: &DeviceKey,
    ) -> Option<BridgeLease> {
        let linked = Self::linked(links).await.ok()?;
        let now = self.clock.unix_milliseconds();
        let mut dials = self.dials();
        sweep(&mut dials.held, now);
        dials.next_bridge += 1;
        let id = dials.next_bridge;
        let dial = dials.held.get_mut(gateway)?;
        if dial.facts.until_ms() <= now {
            return None;
        }
        let (end, ended) = watch::channel(None);
        let (refresh, refreshes) = mpsc::channel(REFRESHES_WAITING);
        if let Some(older) = dial.bridge.replace(BridgeSlot { id, end, refresh }) {
            let _ = older.end.send(Some(BridgeEnd::Replaced));
        }
        Some(BridgeLease {
            id,
            route: GuestRoute {
                relay: linked.relay,
                gateway: *gateway,
                statement: dial.statement.clone(),
                identity: self.identity.clone(),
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
#[path = "application_tests.rs"]
mod tests;
