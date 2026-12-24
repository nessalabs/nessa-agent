//! What the owner's peer commands change, as evidence: the records they hand
//! to an injected audit port before they answer. Serialization, record
//! identity and observation time belong to the adapter that keeps them.
//!
//! Every call of a command writes an intent before anything else, even before
//! it checks whether it may run, and an outcome on every way it can end,
//! correlated by one operation id. No intent, no effect: a command whose
//! intent cannot be kept changes nothing. An outcome that cannot be kept
//! turns the answer into a refusal, while the effect it describes stays.
//!
//! The poller changes what this gateway holds of a peer on its own, with no
//! owner asking: it saves a credential, marks an ended enrollment, empties a
//! cache, or drops the conversations a peer stopped granting. Each change is
//! handed over as one record right after it is made, while the poller still
//! holds the owner's commands' turn, naming the system as its initiator; the
//! poller waits for it to be kept only after it gives the turn back. A
//! record that cannot be kept is logged and the change stands: cleanup is
//! never held back for its evidence.
mod discovery;
mod discovery_authority;
pub use discovery::{
    announcement_bytes, announcement_txt, connection_allowed, decode_announcement,
    discovery_from_json, discovery_to_json, encode_discovery_refusal, exchange, instance_label,
    mac_key, maintain_announcement, match_announcement, payload_from_txt, public_half,
    Announcement, AnnouncementStep, Audit, Commit, Discovery, DiscoveryPipe, DiscoveryRefusal,
    ExchangeError, GrantorDiscovery, Inbound, Outbound, Phase, PinnedMac, Role, Session, TokenPeer,
    DISCOVERY_WINDOW,
};
pub(crate) use discovery_authority::NotCurrentEvidence;
use nessa_auth::domain::{pairing::DeviceKey, PrincipalId};
use nessa_protocol::relay::{GatewayKey, RelayAddress};
use std::{
    future::Future,
    io,
    net::{SocketAddr, TcpStream},
    pin::Pin,
};
use uuid::Uuid;

/// The audit port refused or could not keep a record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PeerAuditUnavailable;

/// What a peer's record held, as the owner's command found it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeerState {
    /// No record for that peer.
    Absent,
    /// Claimed, waiting on the peer's owner, or not yet confirmed.
    Pending {
        /// Where the peer last answered.
        address: SocketAddr,
        /// The relay to ask for it there.
        relay: Option<RelayAddress>,
    },
    /// The peer issued this gateway a credential.
    Active {
        /// Where the peer last answered.
        address: SocketAddr,
        /// The relay to ask for it there.
        relay: Option<RelayAddress>,
        /// The issued credential's identifier, not a secret.
        credential: String,
        /// The receiver the peer paired with it.
        receiver: String,
    },
    /// The peer ended the enrollment; the record stays until forgotten.
    Revoked {
        /// Where the peer last answered.
        address: SocketAddr,
        /// The relay to ask for it there.
        relay: Option<RelayAddress>,
    },
    /// A record is there and this build cannot read it.
    Unreadable,
    /// Storage did not confirm whether the change landed.
    Unknown,
    /// The record is as it was, and the removal of its cache, which comes
    /// first, was not confirmed durable.
    CacheUnconfirmed {
        /// The record, untouched.
        record: Box<PeerState>,
    },
    /// The command ended before it read the record.
    NotRead,
}

/// Whether a peer's retained cache was there.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CacheState {
    Present,
    Absent,
    /// Storage could not say.
    Unknown,
}

/// A peer's record and its retained cache, as one poller change found or
/// left them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerHolding {
    pub record: PeerState,
    pub cache: CacheState,
}

/// Why the poller changed what this gateway holds of a peer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PollerCause {
    /// The peer's owner approved: an Active status, whose credential was saved.
    Approved,
    /// The peer ended the enrollment: a Terminal status (its owner revoked
    /// the credential, or the invitation ended), or an Unclaimed one (this
    /// attempt can never claim). `detail` names that status's cause or
    /// outcome; `None` when the status failed after the change began.
    Ended { detail: Option<String> },
    /// The cache cannot continue against what the peer serves; it is emptied.
    ResetRequired,
    /// The cache is damaged or has an older shape; it is emptied.
    CacheDamaged,
    /// Local default-none or a previously stored choice reset, before any
    /// remote status request. Initiated by the system, not a new human choice.
    FollowReset {
        default: bool,
        conversations: Vec<String>,
        keep_bytes: u64,
        replica_reset: bool,
        replica_reset_durable: bool,
    },
    /// The peer no longer grants these conversations, which one read found;
    /// each left the cache. At most [`WITHDRAWN_PER_RECORD`] in one record.
    Withdrawn { conversations: Vec<String> },
}

/// The most conversations one withdrawal record names; a read that withdrew
/// more keeps one record for each run of this many.
pub const WITHDRAWN_PER_RECORD: usize = 64;

/// One owner transition over this gateway's peers, or one change the poller
/// made. Every record names the operation it belongs to and who asked: the
/// owner's principal, or the system.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PeerAuditRecord {
    /// `peerGateways.add` asked: nothing has been checked or dialed yet.
    EnrollRequested {
        operation: Uuid,
        initiator: PrincipalId,
        address: SocketAddr,
        relay: Option<RelayAddress>,
    },
    /// That enrollment ended. `peer` is known once the peer presented its
    /// key; `outcome` is the refusal the owner was given, if any.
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
    /// `peerGateways.remove` asked: nothing has been checked or removed yet.
    ForgetRequested {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
    },
    /// That forget ended.
    ForgetFinished {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        before: PeerState,
        after: PeerState,
        outcome: Result<(), &'static str>,
    },
    /// `peerGateways.setRelay` asked to set (or, `None`, clear) `peer`'s relay:
    /// nothing has been checked or written yet.
    RelayRequested {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        relay: Option<RelayAddress>,
    },
    /// That change ended.
    RelayFinished {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        relay: Option<RelayAddress>,
        before: PeerState,
        after: PeerState,
        outcome: Result<(), &'static str>,
    },
    /// `peerGateways.setCopied` asked to store which conversations to replicate.
    /// Nothing has been checked or written yet.
    FollowRequested {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        conversations: Vec<String>,
        keep_bytes: u64,
    },
    /// That choice ended. `before` is the rule that was stored, `after` the
    /// rule stored now; either is absent when no rule was stored.
    /// `replica_reset` is whether the local replica was dropped.
    FollowFinished {
        operation: Uuid,
        initiator: PrincipalId,
        peer: DeviceKey,
        before_conversations: Option<Vec<String>>,
        before_keep_bytes: Option<u64>,
        after_conversations: Option<Vec<String>>,
        after_keep_bytes: Option<u64>,
        replica_reset: bool,
        /// The physical reset's directory sync was acknowledged.
        replica_reset_durable: bool,
        before: PeerState,
        after: PeerState,
        outcome: Result<(), &'static str>,
    },
    /// The poller changed what is held of `peer`, after the change was made.
    /// `outcome` is a refusal when the change did not fully land.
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

/// The bounded future an audit port answers with. It does not borrow the
/// audit: [`PeerAudit::record`] has already handed the record over.
pub type PeerAuditFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(), PeerAuditUnavailable>> + Send + 'a>>;

/// Keeps peer command evidence. `Ok` means the record is durable.
///
/// The record is handed over when `record` is called, not when the returned
/// future is polled: records are kept in the order of those calls, and one
/// whose future is dropped unpolled is still kept. The poller relies on that
/// to place its records in the order it held the turn
/// (`records_land_in_turn_order`, `an_unpolled_poller_record_is_still_written`).
/// The future does not borrow the audit, so a caller can keep waiting on it
/// after its own deadline
/// (`an_owner_place_stays_until_the_queued_record_leaves`).
pub trait PeerAudit: Send + Sync {
    fn record(&self, record: PeerAuditRecord) -> PeerAuditFuture<'static>;
}

/// The bounded future a connector answers with.
pub type PeerConnectFuture<'a> = Pin<Box<dyn Future<Output = io::Result<TcpStream>> + Send + 'a>>;

/// Opens the connections the peer commands run over: the network, behind
/// their own port so a test can stand in for it. `connect` dials a peer's
/// address; `relay` asks the relay at `relay` for the peer holding `key`
/// and answers the joined stream, with the peer's own bytes next on it, or
/// `ConnectionRefused` when the relay says the peer is offline or did not
/// answer.
///
/// A connector sets no deadline of its own. The peer commands bound the
/// returned future by their injected monotonic clock and drop it when that
/// deadline passes, so dropping it must abandon the attempt and leave nothing
/// running.
pub trait PeerConnector: Send + Sync {
    fn connect(&self, address: SocketAddr) -> PeerConnectFuture<'_>;
    fn relay<'a>(&'a self, relay: &'a RelayAddress, key: GatewayKey) -> PeerConnectFuture<'a>;
}
