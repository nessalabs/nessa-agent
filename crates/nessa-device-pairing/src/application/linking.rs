use crate::tunnel::application::{TunnelMode, TunnelToken};
use nessa_protocol::tunnel::TunnelAddress;
use std::{future::Future, net::SocketAddr, pin::Pin};

type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, LinkingError>> + Send + 'a>>;

pub trait NativeLinking: Send + Sync {
    fn set(&self, caller: LinkingCaller, enabled: bool) -> Answer<'_, LinkingChange>;

    fn set_tunnel(&self, caller: LinkingCaller, request: TunnelRequest)
        -> Answer<'_, TunnelChange>;

    fn tunnel(&self) -> Answer<'_, SavedTunnel>;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkingChange {
    pub enabled: bool,
    pub applies: LinkingApply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkingApply {
    Unchanged,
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
    pub caller: LinkingCaller,
    pub subject: LinkingSubject,
    pub enabled: bool,
    pub running: bool,
    pub phase: LinkingAuditPhase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkingSubject {
    Linking,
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
