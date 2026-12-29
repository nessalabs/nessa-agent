use crate::tunnel::application::{TunnelMode, TunnelToken};
use nessa_protocol::tunnel::TunnelAddress;
use std::{future::Future, net::SocketAddr, pin::Pin, sync::Arc};
use tokio::sync::watch;

type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, LinkingError>> + Send + 'a>>;

pub trait NativeLinking: Send + Sync {
    fn set(&self, caller: LinkingCaller, enabled: bool) -> Answer<'_, LinkingChange>;

    fn set_tunnel(&self, caller: LinkingCaller, request: TunnelRequest)
        -> Answer<'_, TunnelChange>;

    fn tunnel(&self) -> Answer<'_, SavedTunnel>;

    fn account_devices(&self) -> AccountDevices;

    fn set_account_devices(
        &self,
        caller: LinkingCaller,
        request_id: String,
        devices: AccountDevices,
    ) -> Answer<'_, AccountDevices>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountDevices {
    #[default]
    Ask,
    Always,
}

#[derive(Clone, Default)]
pub struct AccountDevicesChoice(watch::Sender<AccountDevices>);

impl AccountDevicesChoice {
    pub fn get(&self) -> AccountDevices {
        *self.0.borrow()
    }

    pub fn set(&self, devices: AccountDevices) {
        self.0.send_replace(devices);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkingFollowed {
    TurnedOn,
    Left,
}

pub type StillSignedIn = Arc<dyn Fn() -> bool + Send + Sync>;

pub trait LinkingFollowsSignIn: Send + Sync {
    fn signed_in(&self, still: StillSignedIn) -> Answer<'_, LinkingFollowed>;
}

#[derive(Clone)]
pub struct LinkingSwitch(watch::Sender<bool>);

impl LinkingSwitch {
    pub fn new(on: bool) -> Self {
        Self(watch::Sender::new(on))
    }

    pub fn is_on(&self) -> bool {
        *self.0.borrow()
    }

    pub fn turn_on(&self) {
        self.0.send_replace(true);
    }

    pub fn changes(&self) -> watch::Receiver<bool> {
        self.0.subscribe()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TunnelRequest {
    pub enabled: bool,
    pub mode: Option<TunnelMode>,
    pub hostname: Option<TunnelAddress>,
    pub token: Option<TunnelToken>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TunnelChange {
    pub enabled: bool,
    pub mode: TunnelMode,
    pub applies: LinkingApply,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedTunnel {
    pub enabled: bool,
    pub mode: TunnelMode,
    pub hostname: Option<TunnelAddress>,
    pub has_token: bool,
    pub ingress: SocketAddr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkingCaller {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkingInitiator {
    Caller(LinkingCaller),
    SignIn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkingChange {
    pub enabled: bool,
    pub applies: LinkingApply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkingApply {
    Unchanged,
    Started,
    Restarting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkingError {
    Busy,
    AddressInUse,
    Unavailable,
    AuditUnavailable,
    LinkingOff,
    TunnelIncomplete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkingAuditRecord {
    pub operation_id: String,
    pub initiator: LinkingInitiator,
    pub subject: LinkingSubject,
    pub enabled: bool,
    pub running: bool,
    pub phase: LinkingAuditPhase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkingSubject {
    Linking,
    AccountDevices { request_id: String },
    Tunnel { mode: Option<TunnelMode> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkingAuditPhase {
    Requested,
    Applied {
        applies: LinkingApply,
        written: bool,
        moved: Option<ListenMoved>,
        tunnel: Option<Box<TunnelReplaced>>,
        relay_named: Option<nessa_protocol::relay::RelayAddress>,
    },
    Refused(LinkingError),
    Restart(LinkingRestart),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListenMoved {
    pub from: std::net::SocketAddr,
    pub to: std::net::SocketAddr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TunnelReplaced {
    pub before: Option<TunnelSnapshot>,
    pub after: TunnelSnapshot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TunnelSnapshot {
    pub enabled: bool,
    pub mode: TunnelMode,
    pub hostname: Option<String>,
    pub token: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkingRestart {
    Exec,
    ExecFailed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkingAuditUnavailable;

pub trait LinkingAudit: Send + Sync {
    fn record(&self, record: &LinkingAuditRecord) -> Result<(), LinkingAuditUnavailable>;
}
