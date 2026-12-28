mod discovery;
mod discovery_authority;
pub use discovery::{
    announcement_bytes, announcement_txt, decode_announcement, discovery_from_json,
    discovery_to_json, encode_discovery_refusal, exchange, instance_label, mac_key,
    maintain_announcement, match_announcement, payload_from_txt, public_half, Announcement,
    AnnouncementStep, Audit, Commit, Discovery, DiscoveryPipe, DiscoveryRefusal, ExchangeError,
    GrantorDiscovery, Inbound, Outbound, Phase, PinnedMac, Role, Session, TokenPeer,
    DISCOVERY_WINDOW,
};
pub(crate) use discovery_authority::NotCurrentEvidence;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_ports::domain::PrincipalId;
use nessa_protocol::relay::{GatewayKey, RelayAddress};
use std::{
    future::Future,
    io,
    net::{SocketAddr, TcpStream},
    pin::Pin,
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PeerAuditUnavailable;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeerState {
    Absent,
    Pending {
        address: SocketAddr,
        relay: Option<RelayAddress>,
    },
    Active {
        address: SocketAddr,
        relay: Option<RelayAddress>,
        credential: String,
        receiver: String,
    },
    Revoked {
        address: SocketAddr,
        relay: Option<RelayAddress>,
    },
    Unreadable,
    Unknown,
    CacheUnconfirmed {
        record: Box<PeerState>,
    },
    NotRead,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CacheState {
    Present,
    Absent,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerHolding {
    pub record: PeerState,
    pub cache: CacheState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PollerCause {
    Approved,
    Ended {
        detail: Option<String>,
    },
    ResetRequired,
    CacheDamaged,
    FollowReset {
        default: bool,
        conversations: Vec<String>,
        keep_bytes: u64,
        replica_reset: bool,
        replica_reset_durable: bool,
    },
    Withdrawn {
        conversations: Vec<String>,
    },
}

pub const WITHDRAWN_PER_RECORD: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeerAuditRecord {
    EnrollRequested {
        operation: Uuid,
        initiator: PrincipalId,
        address: SocketAddr,
        relay: Option<RelayAddress>,
    },
    EnrollFinished {
        operation: Uuid,
        initiator: PrincipalId,
        address: SocketAddr,
        relay: Option<RelayAddress>,
        peer: Option<DeviceKey>,
        before: PeerState,
        after: PeerState,
        outcome: Result<(), &'static str>,
    },
    ForgetRequested {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
    },
    ForgetFinished {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        before: PeerState,
        after: PeerState,
        outcome: Result<(), &'static str>,
    },
    RelayRequested {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        relay: Option<RelayAddress>,
    },
    RelayFinished {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        relay: Option<RelayAddress>,
        before: PeerState,
        after: PeerState,
        outcome: Result<(), &'static str>,
    },
    FollowRequested {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        conversations: Vec<String>,
        keep_bytes: u64,
    },
    FollowFinished {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        before_conversations: Option<Vec<String>>,
        before_keep_bytes: Option<u64>,
        after_conversations: Option<Vec<String>>,
        after_keep_bytes: Option<u64>,
        replica_reset: bool,
        replica_reset_durable: bool,
        before: PeerState,
        after: PeerState,
        outcome: Result<(), &'static str>,
    },
    PollerChanged {
        operation: Uuid,
        peer: DeviceKey,
        cause: PollerCause,
        before: PeerHolding,
        after: PeerHolding,
        outcome: Result<(), &'static str>,
    },
}

impl PeerAuditRecord {
    pub const fn operation(&self) -> &Uuid {
        match self {
            Self::EnrollRequested { operation, .. }
            | Self::EnrollFinished { operation, .. }
            | Self::ForgetRequested { operation, .. }
            | Self::ForgetFinished { operation, .. }
            | Self::RelayRequested { operation, .. }
            | Self::RelayFinished { operation, .. }
            | Self::FollowRequested { operation, .. }
            | Self::FollowFinished { operation, .. }
            | Self::PollerChanged { operation, .. } => operation,
        }
    }
}

pub type PeerAuditFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(), PeerAuditUnavailable>> + Send + 'a>>;

pub trait PeerAudit: Send + Sync {
    fn record(&self, record: PeerAuditRecord) -> PeerAuditFuture<'static>;
}

pub type PeerConnectFuture<'a> = Pin<Box<dyn Future<Output = io::Result<TcpStream>> + Send + 'a>>;

pub trait PeerConnector: Send + Sync {
    fn connect(&self, address: SocketAddr) -> PeerConnectFuture<'_>;
    fn relay<'a>(&'a self, relay: &'a RelayAddress, key: GatewayKey) -> PeerConnectFuture<'a>;
}
