//! One bounded read of an owner's or granted peer's conversations, into its
//! retained cache: the catalogue, then each granted conversation's records.
//! A gateway reading what a peer granted it calls this; the device example
//! composes the same core through its own command line.
//!
//! ```text
//! RetainedCache::read --> Session (pinned TLS, openProduct, authenticate)
//!   --> catalogueHead: unchanged, and walked to the end there --> done
//!   --> run_catalogue (manifest pass, resolve) --> the cache
//!   --> per cached conversation: recordsHead
//!         wrong_owner --> withdraw it (entry and transcript)
//!         not in the follow rule (read_followed) --> withdraw it, locally
//!         otherwise   --> run_records --> the cache
//! ```
//! Arrows are calls, in order, on one connection. The pinned status that
//! admits a read is the caller's: this module never decides a reader is
//! revoked, it reports `Refused` and the caller asks.
//! `device` composes the same enrollment worker with purge-before-end; `owner`
//! stores one immutable original recovery separately from its settlement/purge
//! outcomes. Failed recovery has no settlement slot in that private sum type.
//! `phone` is the publication lease and catalogue presence. `artifact` fetches
//! one held file through the existing range owner. A missing catalogue row is
//! not a tombstone, and a part on disk is not gateway freshness.
//!
//! A read has a budget on the injected monotonic clock. Every physical read
//! and write waits no longer than it, and no conversation starts after it;
//! a read that reaches it having saved something ends incomplete, and the
//! next carries on. One that saved nothing is `Unreachable`: a peer that
//! answers too slowly to make headway is backed off, not read again soon.
//!
//! Whether the cache is settled is a fact about the cache, so the cache keeps
//! it: a walk of every cached conversation that finished, to the end, notes
//! the catalogue head and progress generation it walked at. Only a read that
//! finds the head unchanged and that note there skips the walk; a walk cut
//! short by a budget, a failure, a stop or a restart left no note, so the
//! next read walks again whatever happened in between.
//!
//! A peer's catalogue pass carries no row for a conversation it is no longer
//! granted: the gateway narrows rows to the reader's grants, so an unshared
//! row is absent rather than deleted. A read therefore asks each cached
//! conversation's record head, and the gateway's `wrong_owner` is what
//! withdraws one. A cache write that fails for space or storage does not stop
//! that: the rest of the conversations are still asked, only whether they
//! are granted, so a withdrawal always applies and frees what it held.
use crate::read_only_sync::application::device::asks_status;
pub use crate::read_only_sync::application::device::PinnedStatus;
#[cfg(feature = "test-support")]
use crate::read_only_sync::application::driver::RecordRun;
use crate::read_only_sync::application::driver::{
    run_catalogue, run_records, RecordDriverCause, RecordDriverError,
};
use crate::read_only_sync::application::{
    CacheError, CachePolicy, CachedProgress, Cancellation, GatewayConnector, GatewayError,
    GatewayPolicy, GatewayStream,
};
use crate::read_only_sync::domain::HELD_FILE_RANGE_BYTES;
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub use crate::read_only_sync::infrastructure::cache::RecordCommitIntent;
use crate::read_only_sync::infrastructure::cache::{last_present, ReadOnlyCache};
use crate::read_only_sync::infrastructure::gateway::{
    read_named, CatalogueReader, DeviceEvidence, GatewayConnection, Session,
};
use nessa_auth::adapters::pairing::{relay_key, NativeIdentity};
use nessa_auth::application::ports::Clock as WallClock;
use nessa_contract_sessions::limits::{MAX_RECORD_PAGE_PAYLOAD_BYTES, MAX_RECORD_PAGE_RECORDS};
use nessa_contract_sessions::shapes::RecordReadErrorCode;
use nessa_contract_work::shapes::ArtifactReadParams;
use nessa_product_values::limits::{
    MAX_PHYSICAL_RECORD_PAYLOAD_BYTES, PASSIVE_MIN_REQUEST_TIMEOUT_MS,
};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_protocol::clock::Clock as MonotonicClock;
use nessa_protocol::pairing::socket::NATIVE_CONNECTION_CAPACITY;
use nessa_protocol::product_contract::ConnectionOutcome;
use nessa_protocol::relay::{host_port, RelayAddress, RelayRefusal, DIRECT_HEAD_START};
use nessa_protocol::tunnel::{TunnelAddress, TunnelSecret};
use nessa_session_view::domain::ConversationId;
#[cfg(feature = "test-support")]
use nessa_sync::replication::application::{RecordSource, ScopeAuthorizer};
use nessa_sync::replication::infrastructure::session::SessionInterrupt;
use nessa_sync::replication::{
    application::{StoreError, SyncError},
    catalogue::{
        CatalogueError, CatalogueProgress, CatalogueStoreError, EntryKey, MAX_CATALOGUE_ENTRIES,
    },
    domain::{Id, Limits, Scope},
};
pub use relay::dial_pinned;
#[cfg(feature = "joined-record-pilot")]
pub(crate) use relay::TokioJoinedDial;
use relay::{connect_any, dial_with_relay};
pub(crate) use relay::{race, relay_leg, RelayRoute};
use std::cell::Cell;
use std::collections::HashMap;
use std::io::{self, ErrorKind, Read, Result as IoResult, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
#[cfg(test)]
use std::time::Instant;

mod active;
mod artifact;
mod chat_open;
mod device;
mod follow;
#[cfg(feature = "joined-record-pilot")]
pub(crate) mod joined_status;
mod owner;
pub use follow::{
    FollowRule, FollowRuleError, LiveChoice, LiveFollow, FOLLOW_CONVERSATIONS, FOLLOW_KEEP_MAX,
    FOLLOW_KEEP_MIN,
};
pub use owner::RetainedOwnerStatus;
mod phone;
mod relay;
mod saved;
mod subscribe;
pub use crate::read_only_sync::application::held_file::Pause;
pub use crate::read_only_sync::application::held_file::{
    FetchFiles, FileStep, KeepRefusal, OutputFound,
};
pub use crate::read_only_sync::infrastructure::cache::TranscriptAdvanced;
pub use active::RetainedDeviceReader;
pub use artifact::{
    artifact_name_accepted, local_held_file, local_held_outcome, ArtifactFault, ArtifactFaultKind,
    ArtifactFetch, ArtifactFileStep, ArtifactFiles, ArtifactFreshness, ArtifactOpenError,
    ArtifactPartCleanup, ArtifactRequest, DiskArtifactFiles, ThreadPause,
};
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub use device::JoinedRecordCommitFixture;
#[cfg(feature = "joined-record-pilot")]
pub use device::{
    JoinedRecordCompletion, JoinedRecordDisposition, JoinedRecordProgress, JoinedRecordRequest,
};
pub use device::{RetainedEnrollmentClient, RetainedEnrollmentStatus, RetainedPurge};
#[cfg(feature = "joined-record-pilot")]
pub use joined_status::RecordPilotEndpoint;

pub use phone::{CataloguePresence, PhoneFence, PhoneLease, PhoneStamp};
pub use saved::{
    EarlierMiss, RetainedCatalogueEntry, RetainedCataloguePage, RetainedProgress,
    RetainedTranscript, RetainedTranscriptSnapshot,
};
pub use subscribe::{ConversationFeed, FeedEvent, SubscribeError};

/// Weak-link and metered scheduling report.
///
/// Copies `records`, all of one saved session, into a private cache twice: unpaced, and
/// paced at 8,000 payload bytes per second. Both reopen at the same
/// downloaded and applied positions. Pace waits are the schedule's virtual
/// clock. `relayPreambleBytes` is the encoded reader `Connect` and `Joined`
/// frames, not payload and not TLS. The size table's p50 and p95 are order
/// statistics of that table. A phone radio, operating-system sleep, and a
/// sampled production percentile are listed under `notMeasured`.
///
/// Await this on the caller's runtime. It does not start a second one.
///
/// # Panics
/// Panics when `records` is empty, stops short of a finished save, or names another
/// scope, and when the private cache cannot be written.
pub async fn weak_link_report(
    records: (
        nessa_sync::replication::domain::Scope,
        Vec<nessa_sync::replication::domain::Record>,
    ),
) -> serde_json::Value {
    crate::read_only_sync::infrastructure::measure::report(records).await
}

/// The catalogue selector, not a grant of read authority. The authenticated
/// session and the existing source authorizer enforce the selected scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReaderRole {
    /// The paired device reads exactly its session principal's catalogue.
    DeviceOwner,
    /// A peer gateway reads the owner catalogue assigned to its receiver.
    GrantedPeer,
}
impl ReaderRole {
    fn catalogue_reader(self) -> CatalogueReader {
        match self {
            Self::DeviceOwner => CatalogueReader::Owner,
            Self::GrantedPeer => CatalogueReader::Granted,
        }
    }
}

/// Largest private cache one reader keeps.
const CACHE_BYTES: u64 = FOLLOW_KEEP_MAX;
/// Largest saved transcript checkpoint.
const CHECKPOINT_BYTES: usize = 16 * 1024 * 1024;
/// Catalogue pages one read applies before it reports itself incomplete.
const CATALOGUE_PAGES: usize = 64;
/// Record pages one read applies to one conversation before it moves on.
const RECORD_PAGES: usize = 16;
const GRANT_IDLE_WAIT_MS: u64 = 200;
const FOLLOW_GRANT_WAIT_MS: u64 = 20;
#[cfg(feature = "joined-record-pilot")]
const FOLLOW_LIVE_IDLE_MS: u64 = 80;
const VIEW_PROBE_MS: u64 = 1;
const CHAT_OPEN_BACKOFF_MS: u64 = 10_000;
/// How long connecting and authenticating may take, in milliseconds.
const HANDSHAKE_MS: u64 = 5_000;
/// Bytes of grant entries held while an incomplete snapshot is assembled.
/// A further page fails the follow and leaves the committed cursor where it was.
const STAGED_GRANT_BYTES: usize = 512 * 1024;
/// How long connecting and authenticating may take. The operating system's
/// connect inside it cannot be stopped: [`ReadStop::stop`] shuts the sockets a
/// read has open, not one still connecting, so a stop can wait up to this.
pub const HANDSHAKE: Duration = Duration::from_millis(HANDSHAKE_MS);
/// Unrelated events one operation tolerates.
const UNEXPECTED_EVENTS: usize = 16;

/// One range of a file a peer's conversation holds, named as the view names it.
pub struct PeerArtifact<'a> {
    /// The granted conversation.
    pub conversation: &'a ConversationId,
    /// The file's digest, as the view spells it.
    pub digest: &'a str,
    /// The file's media type, as the view spells it.
    pub media_type: &'a str,
    /// The file's size, together with the digest and media type.
    pub size: u64,
    /// Where the range starts.
    pub offset: u64,
    /// How many bytes this range asks for, at most one product range.
    pub max_bytes: usize,
}

/// What a reader presents and reads as: its key, the gateway key it pinned,
/// and the credential, receiver and access epoch its latest Active status
/// named.
#[derive(Clone, Copy)]
pub struct ReaderAccess<'a> {
    /// Which existing catalogue selector this authenticated reader uses.
    pub role: ReaderRole,
    /// The gateway's native address, or `None` for a gateway known only
    /// through its relay: then there is no direct leg and only the relay is
    /// dialed.
    pub address: Option<SocketAddr>,
    /// The relay to ask for the gateway, as `host:port`, when the direct
    /// dial has not connected within a short head start or was refused, or
    /// at once when there is no direct address. The relay is asked for the
    /// pinned key and joins nothing it cannot prove; what crosses it is the
    /// same pinned TLS. `None` dials directly only.
    pub relay: Option<&'a RelayAddress>,
    /// The reader's own key.
    pub identity: &'a NativeIdentity,
    /// The gateway key pinned at enrollment.
    pub pin: [u8; 44],
    /// The issued credential's identifier.
    pub credential: &'a str,
    /// The receiver the gateway paired with it.
    pub receiver: &'a str,
    /// The access epoch the latest Active status named.
    pub access_epoch: u64,
    /// How the reader names itself to the gateway.
    pub client_id: &'a str,
}

/// Local selection for a retained peer read.
pub struct FollowedRead<'a> {
    /// Which granted transcripts the peer keeps.
    pub rule: &'a FollowRule,
    /// The peer is returning from a lost connection.
    pub recovering: bool,
}

struct ReadSelection<'a> {
    follow: Option<&'a FollowRule>,
    #[cfg(feature = "joined-record-pilot")]
    focus: Option<&'a GrantLiveSelection>,
}

/// What one read did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadReport {
    /// The gateway's catalogue head had moved past what the cache held, or
    /// the cache had no finished walk at that head, so the cache was read
    /// into.
    pub moved: bool,
    /// Everything granted is in the cache. `false` when a page bound was
    /// reached or a conversation's records could not be read this time.
    pub complete: bool,
    /// Conversations the cache holds after the read.
    pub conversations: usize,
}

/// Why a read did not finish.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadFailure {
    /// The gateway refused this reader's authority: no product session for
    /// its key, or a read it was not admitted to. The pinned status tells a
    /// revoked credential from a full pool.
    Refused,
    /// The connection could not be made or did not last, the key that
    /// answered is not the pinned one, or the read's budget ran out before
    /// it saved anything.
    Unreachable,
    /// The direct dial did not connect and the reader's relay answered that
    /// the gateway is not registered with it: asleep, quit or offline, as
    /// far as the relay can tell. Nothing authenticates that answer, so it
    /// is no more than the relay's word; the cache is unchanged and
    /// readable, and the read is backed off as for `Unreachable`.
    Away,
    /// What the cache holds cannot continue against what the gateway now
    /// serves (another incarnation, epoch or scope, or a head behind the
    /// cache). Only emptying the cache helps.
    ResetRequired,
    /// The gateway answered something outside the protocol.
    Protocol,
    /// The private cache could not be opened or written; trying again may
    /// help. Conversations the gateway no longer grants were still withdrawn.
    Cache,
    /// A cache commit may have taken effect. Reload durable progress or purge
    /// evidence before treating the write as absent or retrying it.
    CacheUncertain,
    /// The private cache is damaged, or has a shape this build does not
    /// read. It is derived from the gateway, so only emptying it helps.
    CacheDamaged,
    /// The private cache reached its size limit. Conversations the gateway
    /// no longer grants were still withdrawn, which frees what they held.
    Quota,
    /// `ReadStop::stop` was called.
    Stopped,
    /// A `conversation.subscribe` `after` cursor is ahead of the gateway's
    /// head. Follow again with no cursor. A checkpoint read does not produce
    /// this, and it does not ask pinned status again.
    CursorAhead,
    /// This connection's subscription limit is full. Follow again once it
    /// stops following something. A checkpoint read does not produce this,
    /// and it does not ask pinned status again. It is not an ungranted
    /// conversation.
    SubscriptionCapacity,
    /// `artifact.read` answered a conversation product code this client
    /// recognizes. The code is the one the gateway sent, including a released
    /// file, an unreadable artifact, a missing conversation, and any other
    /// taught code. A catalogue or checkpoint read does not produce this, and
    /// it does not ask pinned status again. `temporarily_unavailable` is
    /// [`ReadFailure::Unreachable`]: the range was already retried. A response
    /// this client was not taught is [`ReadFailure::Protocol`].
    Product(ConversationErrorCode),
}

/// Stops a read in progress: the flag every physical read and write asks,
/// and the sockets it has open, shut so a blocked read returns at once where
/// the operating system wakes it for that. Not every one does: on Windows a
/// receive blocked in another thread is not woken by shutting its socket. So
/// no physical wait is longer than the module's `STOP_SLICE`; each slice asks the flag,
/// and a stop reaches a blocked read within one slice on every system.
#[derive(Default)]
pub struct ReadStop {
    stopped: AtomicBool,
    sockets: Mutex<Vec<Arc<StopSocket>>>,
    /// Held by `stop` while the flag is set, and by [`Self::admit`] while a
    /// hard link publishes a held file. The call that takes it first wins.
    publication: Mutex<()>,
}
/// A socket belongs to one read, even when several reads share cancellation.
struct StopSocket {
    owner: Arc<()>,
    socket: TcpStream,
    interrupted: AtomicBool,
}
impl SessionInterrupt for StopSocket {
    fn interrupt(&self) -> IoResult<()> {
        self.interrupted.store(true, Ordering::Release);
        // The local fence is not evidence that the OS accepted shutdown.
        match self.socket.shutdown(Shutdown::Both) {
            Err(error) if error.kind() == ErrorKind::NotConnected => Ok(()),
            result => result,
        }
    }
}
impl ReadStop {
    /// A stop not yet asked for.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
    /// Stop every read using this, now and later.
    ///
    /// The flag is set while this holds the publication gate. A hard link
    /// already inside that gate finishes and the output stays published. A
    /// link that has not entered the gate does not start. Socket shutdown
    /// follows the flag.
    pub fn stop(&self) {
        {
            let _gate = self.publication_lock();
            self.stopped.store(true, Ordering::SeqCst);
        }
        for socket in self.lock().drain(..) {
            let _ = socket.interrupt();
        }
    }
    /// Run `link` while this holds the publication gate. `Err` when `stop`
    /// already holds the gate, in which case `link` is not called. `link`
    /// must not call `stop` on this same value from the thread that is
    /// inside `link`: that waits on the gate `link` is holding.
    pub(crate) fn admit<T>(&self, link: impl FnOnce() -> T) -> Result<T, ()> {
        let _gate = self.publication_lock();
        if self.is_stopped() {
            return Err(());
        }
        Ok(link())
    }
    fn publication_lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.publication
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
    /// Whether `stop` was called.
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Arc<StopSocket>>> {
        self.sockets.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn register(&self, owner: &Arc<()>, socket: &TcpStream) -> IoResult<Arc<StopSocket>> {
        let handle = Arc::new(StopSocket {
            owner: owner.clone(),
            socket: socket.try_clone()?,
            interrupted: AtomicBool::new(false),
        });
        self.lock().push(handle.clone());
        // A stop between the check in `connect` and here still reaches it.
        if self.is_stopped() {
            self.stop();
        }
        Ok(handle)
    }
    /// One socket closed: drop its handle, so a read that reopens sessions
    /// for as long as it lives does not keep every closed one open.
    fn forget(&self, handle: &Arc<StopSocket>) {
        self.lock().retain(|socket| !Arc::ptr_eq(socket, handle));
    }
    fn release(&self, owner: &Arc<()>) {
        self.lock()
            .retain(|socket| !Arc::ptr_eq(&socket.owner, owner));
    }
}
/// The longest one blocking socket wait of a read lasts before it asks its
/// stop again. The wait as a whole is still the one the caller set.
const STOP_SLICE: Duration = Duration::from_millis(50);

/// Nothing has ended this fetch yet.
const END_OPEN: u8 = 0;
/// The caller stop was set when the fetch first ended.
const END_CALLER: u8 = 1;
/// The budget was spent, and the stop was clear, when the fetch first ended.
const END_BUDGET: u8 = 2;

/// A read's end: its stop, or its budget on the injected clock.
/// `cause` is the condition that ended it, recorded once, at that moment.
struct Stopping {
    stop: Arc<ReadStop>,
    /// Identity of this operation, not the shared cancellation handle.
    owner: Arc<()>,
    clock: Arc<dyn MonotonicClock>,
    /// When the budget is spent, by `clock`.
    until: std::sync::atomic::AtomicU64,
    /// [`END_OPEN`] until the first end, then [`END_CALLER`] or [`END_BUDGET`].
    cause: AtomicU8,
}
impl Stopping {
    fn new(stop: Arc<ReadStop>, clock: Arc<dyn MonotonicClock>, until: u64) -> Self {
        Self {
            stop,
            owner: Arc::new(()),
            clock,
            until: std::sync::atomic::AtomicU64::new(until),
            cause: AtomicU8::new(END_OPEN),
        }
    }
    /// A live subscription is not ended by the read budget that bounded
    /// its first snapshot.
    fn relax(&self) {
        self.until
            .store(u64::MAX, std::sync::atomic::Ordering::SeqCst);
    }
    fn register(&self, socket: &TcpStream) -> IoResult<Arc<StopSocket>> {
        let handle = self.stop.register(&self.owner, socket)?;
        if self.cause.load(Ordering::SeqCst) != END_OPEN {
            let _ = handle.interrupt();
        }
        Ok(handle)
    }
    fn interrupt_owner(&self) {
        if self
            .cause
            .compare_exchange(END_OPEN, END_CALLER, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            for handle in self
                .stop
                .lock()
                .iter()
                .filter(|handle| Arc::ptr_eq(&handle.owner, &self.owner))
            {
                let _ = handle.interrupt();
            }
        }
    }
    fn release(&self) {
        self.stop.release(&self.owner);
    }
    fn spent(&self) -> bool {
        self.clock.elapsed_ms() >= self.until.load(std::sync::atomic::Ordering::SeqCst)
    }
    /// Whether this fetch has ended, and the first condition that ended it.
    /// A caller stop observed now is kept ahead of a spent budget. A budget
    /// observed while the stop is clear stays that budget after a later stop.
    fn note_end(&self) -> bool {
        if self.cause.load(Ordering::SeqCst) != END_OPEN {
            return true;
        }
        let cause = if self.stop.is_stopped() {
            END_CALLER
        } else if self.spent() {
            END_BUDGET
        } else {
            return false;
        };
        let _ = self
            .cause
            .compare_exchange(END_OPEN, cause, Ordering::SeqCst, Ordering::SeqCst);
        true
    }
    /// The fetch observed the caller stop when it ended.
    fn ended_by_caller(&self) -> bool {
        self.cause.load(Ordering::SeqCst) == END_CALLER
    }
}
impl Drop for Stopping {
    fn drop(&mut self) {
        self.release();
    }
}
impl Cancellation for Stopping {
    fn cancelled(&self) -> bool {
        self.note_end()
    }
    fn until_ms(&self) -> Option<u64> {
        Some(self.until.load(std::sync::atomic::Ordering::SeqCst))
    }
}
/// Connect to a paired gateway's native listener at `address` within
/// `timeout`, and with a `tunnel`, through it once the direct dial has not
/// connected within the head start or was refused, the same race as
/// [`dial_gateway`]. With no tunnel this is the plain direct dial, unchanged.
/// A device's product connection dials this way.
///
/// # Errors
/// Neither route connected in time.
pub fn dial_native(
    address: SocketAddr,
    tunnel: Option<(&TunnelAddress, &TunnelSecret)>,
    timeout: Duration,
) -> IoResult<TcpStream> {
    let Some((tunnel, secret)) = tunnel else {
        return TcpStream::connect_timeout(&address, timeout);
    };
    let tunnel = tunnel.clone();
    let secret = *secret;
    // The direct leg keeps the typed address, so an IPv6 scope id survives;
    // a `host:port` string would lose it.
    race(
        move |left| TcpStream::connect_timeout(&address, left),
        move |left| crate::tunnel::dial(&tunnel, &secret, left),
        timeout,
        DIRECT_HEAD_START,
        &|| false,
    )
}
static INSTALLED_TUNNEL_SECRET: Mutex<Option<TunnelSecret>> = Mutex::new(None);

/// Remember `secret` for [`dial_gateway`]'s tunnel leg.
///
/// An environment process installs the secret it saved when its pairing
/// became active. The dial that carries the tunnel address cannot take the
/// secret as a parameter: that source is part of the lease-protocol
/// fingerprint the published worker is pinned to.
pub fn install_tunnel_secret(secret: Option<TunnelSecret>) {
    *INSTALLED_TUNNEL_SECRET
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = secret;
}

fn installed_tunnel_secret() -> Option<TunnelSecret> {
    *INSTALLED_TUNNEL_SECRET
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Connect to the gateway at `address` (`host:port`, each address it
/// resolves to tried in turn) within `timeout`, the same way a retained read
/// does: direct, then, with a `relay`, through that relay for the gateway
/// whose key is the pin beside it (`docs/design/auth/relay.md`, "Direct, then relay").
/// A `tunnel` is dialed when [`install_tunnel_secret`] has put this
/// process's paired secret in place: the web tunnel admits only a request
/// that carries it. A product session sends its own secret and does not use
/// this dial. What connects is a plain stream; the caller's pinned TLS
/// decides whether the gateway is the one it paired with. A paired
/// environment dials its gateway with it.
///
/// # Errors
/// `address` is not `host:port`, or the pin beside a relay is not a key
/// (`InvalidInput`, whatever the relay would say), or neither route connected in time: the relay's answer where it was asked
/// ([`RelayRefusal::carried`] tells its refusals apart), else the direct
/// dial's error.
pub fn dial_gateway(
    address: &str,
    relay: Option<(&RelayAddress, &[u8; 44])>,
    tunnel: Option<&TunnelAddress>,
    timeout: Duration,
) -> IoResult<TcpStream> {
    let deadline = nessa_timer::clock::os::now()
        .checked_add(timeout)
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    // An address that is not `host:port` fails on every dial: said as such,
    // never hidden behind the relay's answer.
    if host_port(address).is_none() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "the gateway's address is not host:port",
        ));
    }
    let route = match relay {
        Some((relay, pin)) => {
            // A pin that is no Ed25519 key fails TLS whatever the route, and
            // dialing again cannot change it: said now, not left to a direct
            // dial that may never connect.
            let key = relay_key(pin).ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "the gateway's pin is not a key",
                )
            })?;
            Some(RelayRoute {
                address: relay.clone(),
                key,
            })
        }
        None => None,
    };
    // The environment dial cannot grow a parameter: its source is part of
    // the lease-protocol fingerprint the published worker is pinned to.
    // `env dial` installs the secret it saved at approval, and this uses it.
    let tunnel = tunnel.cloned().zip(installed_tunnel_secret());
    let beyond: Box<dyn FnOnce(Duration) -> IoResult<TcpStream> + Send> = match (route, tunnel) {
        (None, None) => return connect_any(address, deadline),
        (Some(route), None) => Box::new(move |left| relay_leg(&route, left)),
        (None, Some((tunnel, secret))) => {
            Box::new(move |left| crate::tunnel::dial(&tunnel, &secret, left))
        }
        (Some(route), Some((tunnel, secret))) => Box::new(move |left| {
            race(
                move |left| relay_leg(&route, left),
                move |left| crate::tunnel::dial(&tunnel, &secret, left),
                left,
                Duration::ZERO,
                &|| false,
            )
        }),
    };
    let address = address.to_owned();
    race(
        move |left| connect_any(&address, nessa_timer::clock::os::now() + left),
        beyond,
        timeout,
        DIRECT_HEAD_START,
        &|| false,
    )
}

enum SocketRoute {
    PreferDirect,
    #[cfg(feature = "joined-record-pilot")]
    Selected,
}

struct StoppableConnector {
    /// The read's stop and its budget on the injected clock.
    ending: Arc<Stopping>,
    relay: Option<RelayRoute>,
    /// Set when the last connect failed and its relay leg had answered
    /// `Offline` by then, and cleared when a connect succeeds. A race that
    /// ends at its budget or its stop still keeps the relay's word.
    offline: Arc<AtomicBool>,
}
impl GatewayConnector for StoppableConnector {
    fn connect(
        &self,
        address: Option<SocketAddr>,
        timeout: Duration,
    ) -> IoResult<Box<dyn GatewayStream>> {
        self.connect_socket(address, timeout, SocketRoute::PreferDirect)
            .map(|socket| Box::new(socket) as Box<dyn GatewayStream>)
    }
}
impl StoppableConnector {
    fn connect_socket(
        &self,
        address: Option<SocketAddr>,
        timeout: Duration,
        selection: SocketRoute,
    ) -> IoResult<Socket> {
        // A dial itself cannot be stopped; it is bounded by `timeout`, at
        // most [`HANDSHAKE`]. With a relay the race between the two dials
        // asks the stop and the injected clock's budget as it waits.
        // This connect's own flag: a relay leg still running after the race
        // is decided writes only to it, never to a later connect's answer.
        let offline = Arc::new(AtomicBool::new(false));
        let connected = match (&self.relay, address) {
            (None, None) => Err(io::Error::from(ErrorKind::AddrNotAvailable)),
            (None, Some(address)) => TcpStream::connect_timeout(&address, timeout),
            (Some(route), address) => {
                let route = route.clone();
                let offline = offline.clone();
                let direct = address
                    .filter(|_| matches!(selection, SocketRoute::PreferDirect))
                    .map(|address| move |left| TcpStream::connect_timeout(&address, left));
                dial_with_relay(
                    direct,
                    move |left| {
                        let joined = relay_leg(&route, left);
                        if let Err(error) = &joined {
                            if RelayRefusal::carried(error) == Some(RelayRefusal::Offline) {
                                offline.store(true, Ordering::SeqCst);
                            }
                        }
                        joined
                    },
                    timeout,
                    DIRECT_HEAD_START,
                    &|| self.ending.cancelled(),
                )
            }
        };
        // Read once the race is decided: a failed connect keeps what its
        // relay said, a successful one clears it.
        self.offline.store(
            connected.is_err() && offline.load(Ordering::SeqCst),
            Ordering::SeqCst,
        );
        let socket = connected?;
        socket.set_nodelay(true)?;
        let handle = self.ending.register(&socket)?;
        Ok(Socket::new(socket, self.ending.stop.clone(), handle))
    }
}
/// A read's socket. Each wait the caller sets is taken in slices of at most
/// [`STOP_SLICE`], asking the stop before each, so a stop ends a blocked
/// read or write within one slice even where shutting the socket from
/// another thread does not wake it.
struct Socket {
    stream: TcpStream,
    stop: Arc<ReadStop>,
    /// Its one exact shutdown descriptor, shared with the run-wide stop.
    handle: Arc<StopSocket>,
    read_for: Cell<Duration>,
    write_for: Cell<Duration>,
}
impl Drop for Socket {
    fn drop(&mut self) {
        let _ = self.handle.interrupt();
        self.stop.forget(&self.handle);
    }
}
impl Socket {
    fn new(stream: TcpStream, stop: Arc<ReadStop>, handle: Arc<StopSocket>) -> Self {
        Self {
            stream,
            stop,
            handle,
            read_for: Cell::new(STOP_SLICE),
            write_for: Cell::new(STOP_SLICE),
        }
    }
    fn check_open(&self) -> IoResult<()> {
        if self.stop.is_stopped() || self.handle.interrupted.load(Ordering::Acquire) {
            return Err(io::Error::from(ErrorKind::ConnectionAborted));
        }
        Ok(())
    }

    /// `operation` on the stream, its wait `total` taken a slice at a time.
    fn sliced<T>(
        &mut self,
        total: Duration,
        set: fn(&TcpStream, Option<Duration>) -> IoResult<()>,
        mut operation: impl FnMut(&mut TcpStream) -> IoResult<T>,
    ) -> IoResult<T> {
        let mut left = total;
        loop {
            self.check_open()?;
            let slice = left.min(STOP_SLICE);
            set(&self.stream, Some(slice))?;
            match operation(&mut self.stream) {
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    left = left.saturating_sub(slice);
                    if left.is_zero() {
                        return Err(error);
                    }
                }
                done => return done,
            }
        }
    }
}
impl Read for Socket {
    fn read(&mut self, bytes: &mut [u8]) -> IoResult<usize> {
        self.sliced(self.read_for.get(), TcpStream::set_read_timeout, |stream| {
            stream.read(bytes)
        })
    }
}
impl Write for Socket {
    fn write(&mut self, bytes: &[u8]) -> IoResult<usize> {
        self.sliced(
            self.write_for.get(),
            TcpStream::set_write_timeout,
            |stream| stream.write(bytes),
        )
    }
    fn flush(&mut self) -> IoResult<()> {
        self.check_open()?;
        self.stream.flush()
    }
}
impl GatewayStream for Socket {
    fn read_timeout(&self, timeout: Duration) -> IoResult<()> {
        self.read_for.set(timeout);
        Ok(())
    }
    fn write_timeout(&self, timeout: Duration) -> IoResult<()> {
        self.write_for.set(timeout);
        Ok(())
    }
    fn shutdown(&self) -> IoResult<()> {
        self.handle.interrupt()
    }
}

// Opt-in only in the process fixture; the normal catalogue and retained
// refresh still choose Product and have one cache owner.
#[cfg(feature = "joined-record-pilot")]
#[path = "retained/carrier.rs"]
mod carrier;
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub use carrier::grant_live::CapturedLiveGrant;
#[cfg(feature = "joined-record-pilot")]
pub use carrier::grant_live::GrantLiveSelection;
#[cfg(feature = "joined-record-pilot")]
type GrantLiveTarget = Arc<dyn Fn() -> Option<GrantLiveSelection> + Send + Sync>;

#[cfg(feature = "joined-record-pilot")]
pub use carrier::{LiveRecordDelivery, RetainedLiveRecords};

/// A complete frame continues the staged prefix only when it names the same
/// snapshot. A replacement that fits in one frame would otherwise put the
/// old prefix back, including a grant revoked between the two snapshots.
fn finish_staged(
    staged: &mut Vec<nessa_contract_people::shapes::GrantFrameEntry>,
    staged_snapshot: &mut Option<String>,
    changed: &nessa_contract_people::shapes::GrantsChanged,
) -> Vec<nessa_contract_people::shapes::GrantFrameEntry> {
    let continues = changed
        .snapshot_id
        .as_ref()
        .is_some_and(|id| staged_snapshot.as_ref() == Some(id));
    if !continues {
        staged.clear();
    }
    *staged_snapshot = None;
    let mut entries = std::mem::take(staged);
    entries.extend(changed.grants.iter().map(copy_grant_entry));
    entries
}

/// Append one incomplete page, or replace the buffer when a new snapshot
/// starts. Past [`STAGED_GRANT_BYTES`] the page is not kept.
fn stage_grant_page(
    staged: &mut Vec<nessa_contract_people::shapes::GrantFrameEntry>,
    staged_bytes: &mut usize,
    staged_snapshot: &mut Option<String>,
    changed: &nessa_contract_people::shapes::GrantsChanged,
) -> Result<(), ReadFailure> {
    let same_snapshot = changed
        .snapshot_id
        .as_ref()
        .is_some_and(|id| staged_snapshot.as_ref() == Some(id));
    let fresh = changed.replaces && !same_snapshot;
    let base = if fresh { 0 } else { *staged_bytes };
    let adding = grant_text_len(&changed.grants);
    if base.saturating_add(adding) > STAGED_GRANT_BYTES {
        return Err(ReadFailure::Protocol);
    }
    if fresh {
        staged.clear();
    }
    staged.extend(changed.grants.iter().map(copy_grant_entry));
    *staged_bytes = base.saturating_add(adding);
    *staged_snapshot = changed.snapshot_id.clone();
    Ok(())
}

fn grant_text_len(entries: &[nessa_contract_people::shapes::GrantFrameEntry]) -> usize {
    entries.iter().fold(0_usize, |sum, entry| {
        sum.saturating_add(
            serde_json::to_string(entry)
                .map(|text| text.len())
                .unwrap_or(usize::MAX),
        )
    })
}

fn copy_grant_entry(
    entry: &nessa_contract_people::shapes::GrantFrameEntry,
) -> nessa_contract_people::shapes::GrantFrameEntry {
    nessa_contract_people::shapes::GrantFrameEntry {
        conversation_id: entry.conversation_id.clone(),
        absent: entry.absent,
        capabilities: entry.capabilities.clone(),
        policy_revision: entry.policy_revision.clone(),
    }
}

/// Whether the gateway, not the local follow rule, dropped `id`. The last
/// record in the frame wins, the same rule the replica uses.
fn revoked_by_gateway(
    id: &str,
    replaces: bool,
    entries: &[nessa_contract_people::shapes::GrantFrameEntry],
) -> bool {
    match entries.iter().rfind(|entry| entry.conversation_id == id) {
        Some(entry) => entry.absent,
        None => replaces,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum CopyStop {
    More,
    Held,
    Gone,
}

struct PendingGrant {
    incarnation: String,
    position: u64,
    entries: Vec<(String, bool, Option<String>, i64)>,
    copies: Vec<PendingGrantCopy>,
}

struct PendingGrantCopy {
    grant: (String, String, i64),
    status: CopyStop,
    #[cfg(feature = "joined-record-pilot")]
    receipt: Arc<()>,
}

impl PendingGrant {
    fn stage(
        incarnation: String,
        position: u64,
        entries: Vec<(String, bool, Option<String>, i64)>,
        current: &[(String, String, i64)],
        same_incarnation: bool,
        previous: Option<Self>,
    ) -> Self {
        let mut previous = previous
            .filter(|frame| frame.incarnation == incarnation && frame.position <= position)
            .map(|frame| frame.copies)
            .unwrap_or_default();
        let copies = last_present(&entries)
            .into_iter()
            .filter(|entry| !same_incarnation || !current.contains(entry))
            .map(|grant| {
                if let Some(index) = previous.iter().position(|copy| {
                    grant.2 > 0 && copy.grant == grant && copy.status != CopyStop::Gone
                }) {
                    return previous.swap_remove(index);
                }
                PendingGrantCopy {
                    grant,
                    status: CopyStop::More,
                    #[cfg(feature = "joined-record-pilot")]
                    receipt: Arc::new(()),
                }
            })
            .collect();
        Self {
            incarnation,
            position,
            entries,
            copies,
        }
    }

    fn blocks(&self, conversation: &str) -> bool {
        self.copies.iter().any(|copy| copy.grant.0 == conversation)
    }

    fn next_copy(&self) -> Option<(usize, &PendingGrantCopy)> {
        self.copies
            .iter()
            .enumerate()
            .find(|(_, copy)| copy.status == CopyStop::More)
    }

    fn copied(&mut self, index: usize, outcome: CopyStop) {
        let copy = &mut self.copies[index];
        if outcome == CopyStop::Gone {
            self.entries.retain(|(id, ..)| id != &copy.grant.0);
        }
        copy.status = outcome;
    }
}

struct FollowedChat {
    connection: GatewayConnection,
    conversation: String,
    pending: bool,
}

#[derive(Default)]
struct FollowedChats {
    opening: Option<chat_open::PendingOpen>,
    views: Vec<FollowedChat>,
    retry_at_ms: HashMap<String, u64>,
}

#[cfg(feature = "joined-record-pilot")]
#[derive(Default)]
struct DeferredProductReads<'scope> {
    worker: Option<carrier::grant_backfill::ProductBackfill<'scope>>,
    retry_at_ms: u64,
    cursor: usize,
}

#[cfg(feature = "joined-record-pilot")]
impl DeferredProductReads<'_> {
    fn reserve_slot(&mut self, enabled: bool, views: &mut [FollowedChat]) -> bool {
        if !enabled {
            self.retire_worker(views);
        }
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.finished() && worker.stopped())
        {
            self.worker = None;
        }
        enabled || self.worker.is_some()
    }

    fn retire_worker(&mut self, views: &mut [FollowedChat]) {
        let pending = self.worker.as_mut().and_then(|worker| worker.stop());
        if let Some(view) = views
            .iter_mut()
            .find(|view| pending.as_ref() == Some(&view.conversation))
        {
            view.pending = true;
        }
    }
}

impl FollowedChats {
    fn trim_to_slots(&mut self, chat_slots: usize, focused: Option<&str>) {
        while self.views.len() + usize::from(self.opening.is_some()) > chat_slots {
            let index = self
                .views
                .iter()
                .rposition(|chat| !chat.pending && Some(chat.conversation.as_str()) != focused)
                .or_else(|| {
                    self.views
                        .iter()
                        .rposition(|chat| Some(chat.conversation.as_str()) != focused)
                })
                .unwrap_or(self.views.len() - 1);
            self.views.remove(index);
        }
    }
}

fn native_follow_chat_slots(live_reader: bool, product_backfill: bool) -> usize {
    NATIVE_CONNECTION_CAPACITY
        .saturating_sub(1 + usize::from(live_reader) + usize::from(product_backfill))
}

/// One reader's private retained cache.
pub struct RetainedCache {
    cache: ReadOnlyCache,
    policy: CachePolicy,
    wall: Arc<dyn WallClock>,
    clock: Arc<dyn MonotonicClock>,
    /// The read in progress has saved something: catalogue or transcript
    /// progress moved, or a conversation was withdrawn.
    progressed: bool,
    #[cfg(feature = "joined-record-pilot")]
    grant_live: Option<GrantLiveTarget>,
}
impl RetainedCache {
    /// Reports each newly committed semantic advance to the observer of this cache.
    pub fn on_transcript_advanced(&mut self, notify: TranscriptAdvanced) {
        self.cache.on_transcript_advanced(notify);
    }

    /// Supply the currently leased live grant when this cache follows grants.
    #[cfg(feature = "joined-record-pilot")]
    pub fn select_live_grants(
        &mut self,
        selected: impl Fn() -> Option<GrantLiveSelection> + Send + Sync + 'static,
    ) {
        self.grant_live = Some(Arc::new(selected));
    }

    /// Drive one local-fixture record page through the existing retained pass
    /// and private SQLite owner.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn one_record_page_for_test<A, S>(
        &mut self,
        scope: &Scope,
        authorizer: &mut A,
        source: &mut S,
    ) -> Result<(u64, usize), ReadFailure>
    where
        A: ScopeAuthorizer,
        S: RecordSource,
    {
        let policy = self.policy.suffix_page();
        let limits = Limits::new(1, policy.max_payload_bytes(), policy.max_record_bytes())
            .map_err(|_| ReadFailure::Protocol)?;
        let result = run_records(
            scope,
            authorizer,
            source,
            &mut self.cache,
            limits,
            1,
            self.wall.as_ref(),
        );
        self.record_fixture_result(result)
    }

    #[cfg(feature = "test-support")]
    fn record_fixture_result(
        &mut self,
        result: Result<RecordRun, RecordDriverError>,
    ) -> Result<(u64, usize), ReadFailure> {
        result
            .map(|run| (run.downloaded, run.pages))
            .map_err(|error| match error.cause {
                RecordDriverCause::Cache(error) => cache_failure(&error),
                RecordDriverCause::Core(SyncError::Store(_)) => self
                    .cache
                    .take_refusal()
                    .as_ref()
                    .map_or(ReadFailure::Cache, cache_failure),
                RecordDriverCause::Core(_) => ReadFailure::Protocol,
            })
    }

    /// Open, or create, the cache at `path`, in a private directory that is
    /// already there. `wall` stamps what the cache records; `clock` measures
    /// the gateway deadlines.
    pub fn open(
        path: &Path,
        wall: Arc<dyn WallClock>,
        clock: Arc<dyn MonotonicClock>,
    ) -> Result<Self, ReadFailure> {
        Self::open_keeping(path, CACHE_BYTES, wall, clock)
    }

    /// Open the cache with `keep_bytes` as its database ceiling. A follow
    /// rule's keep is that ceiling. A file already larger than it is `Quota`.
    pub fn open_keeping(
        path: &Path,
        keep_bytes: u64,
        wall: Arc<dyn WallClock>,
        clock: Arc<dyn MonotonicClock>,
    ) -> Result<Self, ReadFailure> {
        Self::open_retained_with(path, keep_bytes, wall, clock, ReadOnlyCache::open)
    }

    #[cfg(feature = "joined-record-pilot")]
    fn open_current(
        path: &Path,
        wall: Arc<dyn WallClock>,
        clock: Arc<dyn MonotonicClock>,
    ) -> Result<Self, ReadFailure> {
        Self::open_retained_with(path, CACHE_BYTES, wall, clock, ReadOnlyCache::open_current)
    }

    fn open_retained_with(
        path: &Path,
        keep_bytes: u64,
        wall: Arc<dyn WallClock>,
        clock: Arc<dyn MonotonicClock>,
        open: impl FnOnce(&Path, CachePolicy, Arc<dyn WallClock>) -> Result<ReadOnlyCache, CacheError>,
    ) -> Result<Self, ReadFailure> {
        let policy = retained_policy_bytes(keep_bytes).map_err(|error| cache_failure(&error))?;
        let cache = open(path, policy, wall.clone()).map_err(|error| cache_failure(&error))?;
        Ok(Self {
            cache,
            policy,
            wall,
            clock,
            progressed: false,
            #[cfg(feature = "joined-record-pilot")]
            grant_live: None,
        })
    }

    /// The wall time the cache stamps records with, in Unix milliseconds.
    pub fn unix_milliseconds(&self) -> u64 {
        self.wall.unix_milliseconds()
    }

    /// The conversations the cache holds for `receiver`, by id, read from
    /// the cache alone.
    pub fn conversation_ids(&mut self, receiver: &str) -> Result<Vec<String>, ReadFailure> {
        let mut ids = Vec::new();
        if let Ok(parsed) = Id::new(receiver) {
            if let Some(scope) = self.catalogue_scope(&parsed)? {
                ids.extend(
                    self.live(&scope)?
                        .into_iter()
                        .map(|id| id.as_str().to_owned()),
                );
            }
        }
        ids.extend(
            self.cache
                .grant_ids(receiver)
                .map_err(|error| cache_failure(&error))?,
        );
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    /// Grants saved for `receiver`, once a complete grant frame has been
    /// stored. `None` before that frame: the catalogue snapshot is still the
    /// membership the last catalogue read narrowed to the grants it saw.
    /// After the frame, this is the membership, including when it is empty
    /// because the last grant was revoked. The catalogue snapshot is not
    /// read again while the follow stays up.
    pub fn saved_grants(&mut self, receiver: &str) -> Result<Option<Vec<String>>, ReadFailure> {
        let cursor = self
            .cache
            .grant_cursor(receiver)
            .map_err(|error| cache_failure(&error))?;
        if cursor.is_none() {
            return Ok(None);
        }
        self.cache
            .grant_ids(receiver)
            .map(Some)
            .map_err(|error| cache_failure(&error))
    }

    /// Read what the gateway grants `access` into this cache, within
    /// `budget` on the injected clock. An unchanged catalogue head ends the
    /// read after one call only when the cache notes a finished walk at that
    /// head (the module's `settled` rule); otherwise every cached conversation is walked, and
    /// only a walk that finished notes it (the module's `walked` rule). At most
    /// `max_withdrawn` conversations are withdrawn in one read; one that
    /// reaches that many ends incomplete and the next read carries on, so a
    /// caller that keeps evidence of each withdrawal can bound it. Each
    /// conversation removed
    /// because the gateway no longer grants it is pushed to `withdrawn` as it
    /// goes, so the caller learns of it however the read ends.
    ///
    /// A read that reaches its budget having saved something ends `Ok` and
    /// incomplete, with what it saved kept; one that saved nothing ends
    /// `Unreachable`, or `Away` when it never connected and its relay said
    /// the gateway is not registered with it. One stopped by `stop` ends `Stopped`. A full cache
    /// (`Quota`) or one that could not be written (`Cache`) still withdraws
    /// every conversation the gateway no longer grants before it ends so.
    pub fn read(
        &mut self,
        access: ReaderAccess<'_>,
        stop: &Arc<ReadStop>,
        budget: Duration,
        max_withdrawn: usize,
        withdrawn: &mut Vec<String>,
    ) -> Result<ReadReport, ReadFailure> {
        self.read_in(
            access,
            stop,
            budget,
            max_withdrawn,
            withdrawn,
            ReadSelection {
                follow: None,
                #[cfg(feature = "joined-record-pilot")]
                focus: None,
            },
        )
        .0
    }

    /// Read like [`Self::read`], and keep a transcript only for a conversation
    /// `follow` names. A granted chat the rule does not name is withdrawn
    /// from this cache and is not read. The withdrawal is the follower's
    /// choice, so it is not reported in `withdrawn` (that list is chats the
    /// gateway no longer grants). A rule cannot add a chat the gateway did
    /// not grant: the catalogue is still what the gateway serves.
    ///
    /// On recovery, the held transcript for the selected grant can read
    /// a bounded prefix after the catalogue's scope and head are checked.
    ///
    /// The boolean is true when a page was kept and the read then failed
    /// because the cache is full, could not be written, or the connection
    /// was lost. The error still stands. The caller tells subscribers the
    /// cache moved; a withdrawal is already in `withdrawn`.
    pub fn read_followed(
        &mut self,
        access: ReaderAccess<'_>,
        follow: FollowedRead<'_>,
        stop: &Arc<ReadStop>,
        budget: Duration,
        max_withdrawn: usize,
        withdrawn: &mut Vec<String>,
    ) -> (Result<ReadReport, ReadFailure>, bool) {
        #[cfg(feature = "joined-record-pilot")]
        let focus = self
            .grant_live
            .as_ref()
            .filter(|_| follow.recovering)
            .and_then(|select| select());
        let (result, progressed) = self.read_in(
            access,
            stop,
            budget,
            max_withdrawn,
            withdrawn,
            ReadSelection {
                follow: Some(follow.rule),
                #[cfg(feature = "joined-record-pilot")]
                focus: focus.as_ref(),
            },
        );
        let retained = retained_page(&result, progressed);
        (result, retained)
    }

    /// Follow this receiver's grants on `grants.subscribe`, and each chat
    /// `follow` names on `conversation.subscribe`. The catalogue is not read.
    /// `on_withdrawn` runs as each revoke is stored, so the audit does not
    /// wait for this call to return. `on_synced` runs after each complete
    /// frame, with how many conversations the replica holds. The call stays
    /// until `stop` or the subscription ends.
    ///
    /// The boolean is true when a page was kept and the follow then failed
    /// because the cache is full, could not be written, or the connection
    /// was lost. The error still stands. `on_synced` has already run for a
    /// snapshot that was stored.
    #[allow(clippy::too_many_arguments)]
    pub fn follow_grants(
        &mut self,
        access: ReaderAccess<'_>,
        follow: &FollowRule,
        stop: &Arc<ReadStop>,
        budget: Duration,
        max_withdrawn: usize,
        withdrawn: &mut Vec<String>,
        on_withdrawn: impl FnMut(&[String]),
        on_synced: impl FnMut(u64),
    ) -> (Result<ReadReport, ReadFailure>, bool) {
        let receiver = access.receiver.to_owned();
        let before = withdrawn.len();
        self.progressed = false;
        let ending = Arc::new(Stopping::new(
            stop.clone(),
            self.clock.clone(),
            self.clock
                .elapsed_ms()
                .saturating_add(u64::try_from(budget.as_millis()).unwrap_or(u64::MAX)),
        ));
        let result = std::thread::scope(|workers| {
            self.follow_until(
                access,
                follow,
                stop,
                &ending,
                max_withdrawn,
                withdrawn,
                on_withdrawn,
                on_synced,
                workers,
                #[cfg(feature = "joined-record-pilot")]
                budget,
            )
        });
        // A budget that cancels the socket is `Stopped` at the stream. The
        // same end as a catalogue read: a caller stop stays stopped, and a
        // spent budget that saved nothing is unreachable.
        let progressed = self.progressed || withdrawn.len() > before;
        let end = read_end(result, stop.is_stopped(), ending.spent(), progressed);
        let result = match end {
            ReadEnd::Read(report) => Ok(report),
            ReadEnd::Incomplete => self
                .cache
                .grant_ids(&receiver)
                .map_err(|error| cache_failure(&error))
                .map(|ids| ReadReport {
                    moved: true,
                    complete: false,
                    conversations: ids.len(),
                }),
            ReadEnd::Failed(failure) => Err(failure),
        };
        let retained = retained_page(&result, progressed);
        (result, retained)
    }

    #[allow(clippy::too_many_arguments)]
    fn follow_until<'scope, 'env: 'scope>(
        &mut self,
        access: ReaderAccess<'env>,
        follow: &FollowRule,
        stop: &Arc<ReadStop>,
        ending: &Arc<Stopping>,
        max_withdrawn: usize,
        withdrawn: &mut Vec<String>,
        mut on_withdrawn: impl FnMut(&[String]),
        mut on_synced: impl FnMut(u64),
        workers: &'scope std::thread::Scope<'scope, 'env>,
        #[cfg(feature = "joined-record-pilot")] budget: Duration,
    ) -> Result<ReadReport, ReadFailure> {
        #[cfg(feature = "joined-record-pilot")]
        let selector = self.grant_live.clone();
        #[cfg(feature = "joined-record-pilot")]
        let mut scheduled: Option<carrier::grant_live::GrantLiveSchedule> = None;
        let receiver = access.receiver.to_owned();
        let offline = Arc::new(AtomicBool::new(false));
        let session = self.open_session(&access, ending, &offline)?;
        let connection = GatewayConnection::new(session);
        let stored = self
            .cache
            .grant_cursor(&receiver)
            .map_err(|error| cache_failure(&error))?;
        let cursor_of = |stored: &Option<(String, u64)>| {
            stored.as_ref().map(|(incarnation, position)| {
                nessa_contract_people::shapes::GrantStreamCursor {
                    incarnation: incarnation.clone(),
                    position: position.to_string(),
                }
            })
        };
        #[cfg(feature = "joined-record-pilot")]
        let request_live_page = selector.is_some();
        #[cfg(not(feature = "joined-record-pilot"))]
        let request_live_page = false;
        let resume = cursor_of(&stored);
        let (resume, live_page) =
            match connection.subscribe_grants(resume.as_ref(), request_live_page) {
                Ok(live_page) => (resume, live_page),
                Err(error) if stored.is_some() && grant_cursor_refused(&error) => {
                    self.cache
                        .clear_grant_cursor(&receiver)
                        .map_err(|cause| cache_failure(&cause))?;
                    let live_page = connection.subscribe_grants(None, false).map_err(failure)?;
                    (None, live_page)
                }
                Err(error) => return Err(failure(error)),
            };
        #[cfg(feature = "joined-record-pilot")]
        let selector = selector.filter(|_| live_page);
        #[cfg(not(feature = "joined-record-pilot"))]
        let _ = live_page;
        let mut staged: Vec<nessa_contract_people::shapes::GrantFrameEntry> = Vec::new();
        let mut staged_bytes = 0_usize;
        let mut staged_snapshot: Option<String> = None;
        let mut chats = FollowedChats::default();
        let mut synced = false;
        let mut catch_up = 0_usize;
        let mut pending: Option<PendingGrant> = None;
        let id = Id::new(&receiver).map_err(|_| ReadFailure::Protocol)?;
        #[cfg(feature = "joined-record-pilot")]
        let mut backfill = DeferredProductReads::default();
        loop {
            if ending.cancelled() || stop.is_stopped() {
                break;
            }
            #[cfg(feature = "joined-record-pilot")]
            let selected = selector
                .as_ref()
                .filter(|_| synced)
                .and_then(|select| select())
                .filter(|selected| follow.contains(selected.scope.stream().as_str()));
            #[cfg(not(feature = "joined-record-pilot"))]
            let focused: Option<String> = None;
            #[cfg(feature = "joined-record-pilot")]
            let focused = selected
                .as_ref()
                .map(|selected| selected.scope.stream().as_str().to_owned());
            #[cfg(not(feature = "joined-record-pilot"))]
            let uses_backfill = false;
            #[cfg(feature = "joined-record-pilot")]
            let uses_backfill = focused.is_some() && follow.conversations().len() > 1;
            let ready_lane = !chats.views.is_empty()
                || chats.opening.is_some()
                || focused.is_some()
                || pending.is_some();
            let grant_wait = if ready_lane {
                FOLLOW_GRANT_WAIT_MS
            } else {
                GRANT_IDLE_WAIT_MS
            };
            #[cfg(not(feature = "joined-record-pilot"))]
            let polled = connection.poll_grant(grant_wait);
            #[cfg(feature = "joined-record-pilot")]
            let polled = match scheduled.as_mut().filter(|running| {
                pending.is_none()
                    && follow.conversations().len() == 1
                    && chats.views.is_empty()
                    && selected
                        .as_ref()
                        .is_some_and(|selected| running.can_park(selected))
            }) {
                Some(running) => {
                    let first = connection.poll_grant(VIEW_PROBE_MS);
                    if matches!(first, Ok(None)) {
                        running.park_reply(Duration::from_millis(FOLLOW_LIVE_IDLE_MS));
                        connection.poll_grant(VIEW_PROBE_MS)
                    } else {
                        first
                    }
                }
                None => connection.poll_grant(grant_wait),
            };
            if let Some(delivery) = polled.map_err(failure)? {
                let changed = match delivery {
                    crate::read_only_sync::infrastructure::gateway::GrantDelivery::Changed(
                        changed,
                    ) => changed,
                    crate::read_only_sync::infrastructure::gateway::GrantDelivery::Ended(ended) => {
                        tracing::info!(reason = ended.reason.as_str(), "grant subscription ended");
                        return Err(ReadFailure::Unreachable);
                    }
                };
                if !changed.complete {
                    stage_grant_page(
                        &mut staged,
                        &mut staged_bytes,
                        &mut staged_snapshot,
                        &changed,
                    )?;
                    if let Some(snapshot_id) = staged_snapshot.clone() {
                        let _ = connection.grant_page(&snapshot_id, resume.as_ref());
                    }
                    continue;
                }
                let entries = finish_staged(&mut staged, &mut staged_snapshot, &changed);
                staged_bytes = 0;
                let ordered: Vec<(String, bool, Option<String>, i64)> = entries
                    .iter()
                    .map(|entry| {
                        let revision = entry
                            .policy_revision
                            .as_deref()
                            .and_then(|text| text.parse::<i64>().ok())
                            .unwrap_or(0);
                        let absent = entry.absent || !follow.contains(&entry.conversation_id);
                        (
                            entry.conversation_id.clone(),
                            absent,
                            entry.capabilities.clone(),
                            revision,
                        )
                    })
                    .collect();
                let position = changed
                    .cursor
                    .position
                    .parse()
                    .map_err(|_| ReadFailure::Protocol)?;
                let removed = self
                    .cache
                    .withdraw_grant_entries(&receiver, changed.replaces, &ordered)
                    .map_err(|error| cache_failure(&error))?;
                #[cfg(feature = "joined-record-pilot")]
                if let Some(selected) = &mut scheduled {
                    if removed.iter().any(|id| selected.selects(id)) {
                        selected.retire();
                    }
                }
                chats
                    .views
                    .retain(|chat| !removed.contains(&chat.conversation));
                for id in &removed {
                    if let Some(opening) = chats.opening.as_ref().filter(|job| &job.target.0 == id)
                    {
                        opening.retire();
                    }
                    chats.retry_at_ms.remove(id);
                }
                let mut fresh = Vec::new();
                for id in removed {
                    if revoked_by_gateway(&id, changed.replaces, &entries) {
                        fresh.push(id);
                    }
                }
                if !fresh.is_empty() {
                    withdrawn.extend(fresh.iter().cloned());
                    on_withdrawn(&fresh);
                }
                if withdrawn.len() >= max_withdrawn {
                    return Ok(ReadReport {
                        moved: true,
                        complete: false,
                        conversations: self
                            .cache
                            .grant_ids(&receiver)
                            .map_err(|error| cache_failure(&error))?
                            .len(),
                    });
                }
                if synced {
                    let current = self.followed_present(&receiver, follow)?;
                    let same_incarnation = self
                        .cache
                        .grant_cursor(&receiver)
                        .map_err(|error| cache_failure(&error))?
                        .is_some_and(|(incarnation, _)| incarnation == changed.cursor.incarnation);
                    #[cfg(feature = "joined-record-pilot")]
                    let was_copying = pending
                        .as_ref()
                        .is_some_and(|frame| frame.next_copy().is_some());
                    let frame = PendingGrant::stage(
                        changed.cursor.incarnation,
                        position,
                        ordered,
                        &current,
                        same_incarnation,
                        pending.take(),
                    );
                    #[cfg(feature = "joined-record-pilot")]
                    if !was_copying && frame.next_copy().is_some() {
                        backfill.retire_worker(&mut chats.views);
                    }
                    pending = Some(frame);
                } else {
                    self.copy_granted(
                        &connection,
                        &id,
                        access.access_epoch,
                        stop,
                        &ordered,
                        withdrawn,
                        &mut on_withdrawn,
                    )?;
                    self.cache
                        .commit_grant_entries(
                            &receiver,
                            &changed.cursor.incarnation,
                            position,
                            &ordered,
                        )
                        .map_err(|error| cache_failure(&error))?;
                    let present = self.followed_present(&receiver, follow)?;
                    let copied = last_present(&ordered);
                    for (conversation, _, _) in &present {
                        if copied.iter().any(|(copied, ..)| copied == conversation) {
                            continue;
                        }
                        let conversation =
                            ConversationId::new(conversation).map_err(|_| ReadFailure::Protocol)?;
                        self.copy_one(
                            &connection,
                            &id,
                            access.access_epoch,
                            conversation,
                            withdrawn,
                            &mut on_withdrawn,
                        )?;
                    }
                    self.open_chats(
                        None,
                        &access,
                        ending,
                        &offline,
                        &present,
                        &mut chats,
                        None,
                        native_follow_chat_slots(false, false),
                    );
                    self.drain_chats(
                        &connection,
                        &id,
                        access.access_epoch,
                        &mut chats.views,
                        withdrawn,
                        &mut on_withdrawn,
                    )?;
                    self.report_grant_count(&receiver, &mut on_synced)?;
                    synced = true;
                    ending.relax();
                    continue;
                }
            }
            if let Some(snapshot) = &staged_snapshot {
                let _ = connection.grant_page(snapshot, resume.as_ref());
            }
            if !synced {
                continue;
            }

            let blocks = |id: &str| pending.as_ref().is_some_and(|frame| frame.blocks(id));
            chats.views.retain(|chat| !blocks(&chat.conversation));
            if let Some(opening) = chats.opening.as_ref().filter(|job| blocks(&job.target.0)) {
                opening.retire();
            }
            let copying = pending
                .as_ref()
                .is_some_and(|frame| frame.next_copy().is_some());
            #[cfg(not(feature = "joined-record-pilot"))]
            let reserves_backfill = false;
            #[cfg(feature = "joined-record-pilot")]
            let reserves_backfill =
                backfill.reserve_slot(uses_backfill || copying, &mut chats.views);
            let chat_slots = native_follow_chat_slots(focused.is_some(), reserves_backfill);
            chats.trim_to_slots(chat_slots, focused.as_deref());
            #[cfg(feature = "joined-record-pilot")]
            if selector.is_some() {
                let selected =
                    selected.filter(|selected| !blocks(selected.scope.stream().as_str()));
                self.service_live_grant(workers, access, selected, &mut scheduled, budget)?;
                if let Some(selected) = &scheduled {
                    chats
                        .views
                        .retain(|chat| !selected.owns(&chat.conversation));
                }
            }
            let present = self.followed_present(&receiver, follow)?;
            let present: Vec<_> = present
                .into_iter()
                .filter(|(id, _, _)| !blocks(id))
                .collect();
            #[cfg(feature = "joined-record-pilot")]
            let mut present = present;
            #[cfg(feature = "joined-record-pilot")]
            if let Some(selected) = &scheduled {
                present.retain(|(id, _, _)| !selected.owns(id));
            }
            #[cfg(feature = "joined-record-pilot")]
            let waiting_on_selected_product = copying
                && focused
                    .as_deref()
                    .is_some_and(|id| !scheduled.as_ref().is_some_and(|running| running.owns(id)));
            #[cfg(not(feature = "joined-record-pilot"))]
            let waiting_on_selected_product = false;
            Self::poll_chats(&mut chats.views)?;
            let mut changed = if !uses_backfill || waiting_on_selected_product {
                self.drain_ready_chat(
                    &connection,
                    &id,
                    access.access_epoch,
                    &mut chats.views,
                    withdrawn,
                    &mut on_withdrawn,
                    if uses_backfill {
                        focused.as_deref()
                    } else {
                        None
                    },
                )?
            } else {
                false
            };
            self.open_chats(
                Some(workers),
                &access,
                ending,
                &offline,
                &present,
                &mut chats,
                focused.as_deref(),
                chat_slots,
            );

            if let Some(frame) = pending.as_mut().filter(|_| staged_snapshot.is_none()) {
                #[cfg(feature = "joined-record-pilot")]
                if copying {
                    self.service_grant_copy(
                        workers,
                        access,
                        stop,
                        frame,
                        &mut backfill,
                        withdrawn,
                        &mut on_withdrawn,
                    )?;
                }
                #[cfg(not(feature = "joined-record-pilot"))]
                if let Some((index, copy)) = frame.next_copy() {
                    let conversation =
                        ConversationId::new(&copy.grant.0).map_err(|_| ReadFailure::Protocol)?;
                    frame.copied(
                        index,
                        self.copy_batch(
                            &connection,
                            &id,
                            access.access_epoch,
                            conversation,
                            withdrawn,
                            &mut on_withdrawn,
                        )?,
                    );
                }
                if frame.next_copy().is_none() {
                    let _permit = stop.publication_lock();
                    if stop.is_stopped() {
                        return Err(ReadFailure::Stopped);
                    }
                    self.cache
                        .commit_grant_entries(
                            &receiver,
                            &frame.incarnation,
                            frame.position,
                            &frame.entries,
                        )
                        .map_err(|error| cache_failure(&error))?;
                    pending = None;
                    changed = true;
                }
            }
            if !copying {
                if !uses_backfill {
                    changed |= self.catch_up_one(
                        &connection,
                        &id,
                        access.access_epoch,
                        &present,
                        &chats.views,
                        &mut catch_up,
                        withdrawn,
                        &mut on_withdrawn,
                    )?;
                }
                #[cfg(feature = "joined-record-pilot")]
                if uses_backfill {
                    let live_scope = focused
                        .as_deref()
                        .filter(|id| scheduled.as_ref().is_some_and(|running| running.owns(id)));
                    if let Some(conversation) = self.service_product_backfill(
                        workers,
                        access,
                        stop,
                        &present,
                        &mut chats.views,
                        live_scope,
                        &mut backfill,
                    )? {
                        changed |= self.copied(
                            Conversation::Withdrawn,
                            &receiver,
                            &conversation,
                            withdrawn,
                            &mut on_withdrawn,
                        )? == CopyStop::Gone;
                    }
                }
            }
            if changed {
                self.report_grant_count(&receiver, &mut on_synced)?;
            }
        }
        let conversations = self
            .cache
            .grant_ids(&receiver)
            .map_err(|error| cache_failure(&error))?
            .len();
        if stop.is_stopped() || ending.ended_by_caller() {
            return Err(ReadFailure::Stopped);
        }
        Ok(ReadReport {
            moved: synced,
            complete: synced,
            conversations,
        })
    }

    fn report_grant_count(
        &self,
        receiver: &str,
        on_synced: &mut impl FnMut(u64),
    ) -> Result<(), ReadFailure> {
        let count = self
            .cache
            .grant_ids(receiver)
            .map_err(|error| cache_failure(&error))?;
        on_synced(u64::try_from(count.len()).unwrap_or(0));
        Ok(())
    }

    /// The grants `follow` still names, from the replica.
    fn followed_present(
        &mut self,
        receiver: &str,
        follow: &FollowRule,
    ) -> Result<Vec<(String, String, i64)>, ReadFailure> {
        Ok(self
            .cache
            .grant_present(receiver)
            .map_err(|error| cache_failure(&error))?
            .into_iter()
            .filter(|(conversation, _, _)| follow.contains(conversation))
            .collect())
    }

    #[cfg(feature = "joined-record-pilot")]
    #[allow(clippy::too_many_arguments)]
    fn service_grant_copy<'scope, 'env: 'scope>(
        &mut self,
        workers: &'scope std::thread::Scope<'scope, 'env>,
        access: ReaderAccess<'env>,
        stop: &ReadStop,
        frame: &mut PendingGrant,
        backfill: &mut DeferredProductReads<'scope>,
        withdrawn: &mut Vec<String>,
        on_withdrawn: &mut impl FnMut(&[String]),
    ) -> Result<(), ReadFailure> {
        use crate::read_only_sync::infrastructure::cache::CheckpointAccess;
        use carrier::grant_backfill::{Fetched, GrantCopy, ProductBackfill};
        use nessa_sync::replication::domain::validate_page;

        if stop.is_stopped() {
            return Err(ReadFailure::Stopped);
        }
        if let Some(worker) = backfill.worker.as_mut() {
            if let Some((request, outcome)) = worker.receive_grant()? {
                if let Some(index) = frame.copies.iter().position(|copy| {
                    copy.status == CopyStop::More && Arc::ptr_eq(&request.grant, &copy.receipt)
                }) {
                    let copied = match outcome? {
                        Fetched::Withdrawn => self.copied(
                            Conversation::Withdrawn,
                            access.receiver,
                            &request.conversation.to_string(),
                            withdrawn,
                            on_withdrawn,
                        )?,
                        fetched => {
                            let (scope, head, page) = match fetched {
                                Fetched::AtHead { scope, head } => (scope, head, None),
                                Fetched::Page(page) => {
                                    (page.request.scope.clone(), page.request.target, Some(page))
                                }
                                Fetched::Withdrawn => unreachable!(),
                            };
                            let saved = self
                                .cache
                                .retained_transcript_progress(
                                    scope.receiver(),
                                    scope.origin(),
                                    scope.stream(),
                                )
                                .map_err(|error| cache_failure(&error))?;
                            if saved != request.saved {
                                return Ok(());
                            }
                            let after = saved.as_ref().map_or(0, |progress| progress.downloaded);
                            let position = self.publish_record_plan(
                                &scope,
                                after,
                                CheckpointAccess::Normal,
                                stop,
                                |expected| {
                                    let plan = page
                                        .map(|page| {
                                            let read = page.request.clone();
                                            validate_page(expected, &read, page, request.limits)
                                                .map_err(SyncError::Validation)
                                        })
                                        .transpose()?;
                                    Ok((head, plan))
                                },
                            )?;
                            self.progressed |= position.is_some();
                            if position.unwrap_or(after) < head {
                                CopyStop::More
                            } else {
                                CopyStop::Held
                            }
                        }
                    };
                    frame.copied(index, copied);
                }
            }
            if !worker.idle() {
                return Ok(());
            }
        }
        let Some((_, copy)) = frame.next_copy() else {
            return Ok(());
        };
        let conversation = &copy.grant.0;
        let receiver = Id::new(access.receiver).map_err(|_| ReadFailure::Protocol)?;
        let stream = Id::new(conversation).map_err(|_| ReadFailure::Protocol)?;
        let saved = match self.transcript_origin(access.receiver, conversation)? {
            Some(origin) => self
                .cache
                .retained_transcript_progress(
                    &receiver,
                    &Id::new(origin).map_err(|_| ReadFailure::Protocol)?,
                    &stream,
                )
                .map_err(|error| cache_failure(&error))?,
            None => None,
        };
        let saved = match saved {
            Some(saved) => self
                .cache
                .cached_progress(&saved.scope)
                .map_err(|error| cache_failure(&error))?,
            None => None,
        };
        let request = GrantCopy {
            receiver,
            conversation: ConversationId::new(conversation).map_err(|_| ReadFailure::Protocol)?,
            saved,
            grant: copy.receipt.clone(),
            limits: self.policy.suffix_page(),
        };
        let worker = match backfill.worker.as_mut() {
            Some(worker) => worker,
            None => backfill
                .worker
                .insert(ProductBackfill::start(workers, self, access)?),
        };
        worker.request_grant(request)
    }

    #[cfg(feature = "joined-record-pilot")]
    #[allow(clippy::too_many_arguments)]
    fn service_product_backfill<'scope, 'env: 'scope>(
        &mut self,
        workers: &'scope std::thread::Scope<'scope, 'env>,
        access: ReaderAccess<'env>,
        stop: &ReadStop,
        present: &[(String, String, i64)],
        views: &mut Vec<FollowedChat>,
        live_scope: Option<&str>,
        backfill: &mut DeferredProductReads<'scope>,
    ) -> Result<Option<String>, ReadFailure> {
        if let Some(worker) = backfill.worker.as_mut() {
            match worker.receive(self, stop, live_scope) {
                Ok(Some((conversation, CopyStop::Gone))) => {
                    views.retain(|view| view.conversation != conversation);
                    return Ok(Some(conversation));
                }
                Ok(Some((conversation, CopyStop::More))) => {
                    if let Some(view) = views
                        .iter_mut()
                        .find(|view| view.conversation == conversation)
                    {
                        view.pending = true;
                    }
                }
                Ok(_) => {}
                Err(ReadFailure::Unreachable | ReadFailure::Away) => {
                    backfill.retire_worker(views);
                    backfill.retry_at_ms = self.clock.elapsed_ms().saturating_add(500);
                }
                Err(error) => return Err(error),
            }
        }
        let can_request = backfill.worker.as_ref().map_or_else(
            || self.clock.elapsed_ms() >= backfill.retry_at_ms,
            carrier::grant_backfill::ProductBackfill::idle,
        );
        if !can_request {
            return Ok(None);
        }
        let Some((index, pending)) =
            self.next_backfill(access.receiver, present, views, backfill.cursor)?
        else {
            return Ok(None);
        };
        let stream = pending.request.scope.stream().as_str().to_owned();
        let worker = match backfill.worker.as_mut() {
            Some(worker) => worker,
            None => backfill
                .worker
                .insert(carrier::grant_backfill::ProductBackfill::start(
                    workers, self, access,
                )?),
        };
        match worker.request(pending) {
            Ok(()) => {}
            Err(ReadFailure::Unreachable | ReadFailure::Away) => {
                backfill.retire_worker(views);
                backfill.retry_at_ms = self.clock.elapsed_ms().saturating_add(500);
                return Ok(None);
            }
            Err(error) => return Err(error),
        }
        if let Some(view) = views.iter_mut().find(|view| view.conversation == stream) {
            view.pending = false;
        }
        backfill.cursor = index.saturating_add(1);
        Ok(None)
    }

    #[cfg(feature = "joined-record-pilot")]
    fn next_backfill(
        &mut self,
        receiver: &str,
        present: &[(String, String, i64)],
        chats: &[FollowedChat],
        cursor: usize,
    ) -> Result<Option<(usize, carrier::grant_live::PendingPage)>, ReadFailure> {
        let waiting: Vec<&str> = present
            .iter()
            .map(|entry| entry.0.as_str())
            .filter(|conversation| {
                chats
                    .iter()
                    .find(|chat| chat.conversation == *conversation)
                    .is_none_or(|chat| chat.pending)
            })
            .collect();
        if waiting.is_empty() {
            return Ok(None);
        }
        for offset in 0..waiting.len() {
            let index = (cursor + offset) % waiting.len();
            let conversation =
                ConversationId::new(waiting[index]).map_err(|_| ReadFailure::Protocol)?;
            let Some(scope) = self.held_joined_record_scope(receiver, &conversation)? else {
                continue;
            };
            if let Some(pending) = self.prepare_grant_page(&scope)? {
                return Ok(Some((index, pending)));
            }
        }
        Ok(None)
    }

    /// One retained chat with no live socket, in turn. The grant connection
    /// and the selected native reader share the same pool as chat sockets.
    /// One bounded page keeps a chat current without a dedicated socket.
    #[allow(clippy::too_many_arguments)]
    fn catch_up_one(
        &mut self,
        connection: &GatewayConnection,
        receiver: &Id,
        epoch: u64,
        present: &[(String, String, i64)],
        chats: &[FollowedChat],
        cursor: &mut usize,
        withdrawn: &mut Vec<String>,
        on_withdrawn: &mut impl FnMut(&[String]),
    ) -> Result<bool, ReadFailure> {
        let waiting: Vec<&str> = present
            .iter()
            .map(|(conversation, _, _)| conversation.as_str())
            .filter(|conversation| !chats.iter().any(|chat| &chat.conversation == conversation))
            .collect();
        if waiting.is_empty() {
            return Ok(false);
        }
        let index = *cursor % waiting.len();
        *cursor = index.saturating_add(1);
        let conversation_id =
            ConversationId::new(waiting[index]).map_err(|_| ReadFailure::Protocol)?;
        Ok(self.copy_batch(
            connection,
            receiver,
            epoch,
            conversation_id,
            withdrawn,
            on_withdrawn,
        )? == CopyStop::Gone)
    }

    /// Subscribe the chats `present` names, up to the connection cap. A chat
    /// whose subscription ends is taken out of `live` so the next pass opens
    /// it again. The first view marks that chat ready for the next batch.
    #[allow(clippy::too_many_arguments)]
    fn open_chats<'scope, 'env: 'scope>(
        &mut self,
        workers: Option<&'scope std::thread::Scope<'scope, 'env>>,
        access: &ReaderAccess<'env>,
        ending: &Arc<Stopping>,
        offline: &Arc<AtomicBool>,
        present: &[(String, String, i64)],
        chats: &mut FollowedChats,
        focused: Option<&str>,
        chat_slots: usize,
    ) {
        let now = self.clock.elapsed_ms();
        chats.retry_at_ms.retain(|_, retry| *retry > now);
        chats.take_opened(present, chat_slots, now);
        if chats.opening.is_some() || chats.views.len() >= chat_slots {
            return;
        }
        let is_focused = |conversation: &str| Some(conversation) == focused;
        let ordered = present
            .iter()
            .filter(|(id, _, _)| is_focused(id))
            .chain(present.iter().filter(|(id, _, _)| !is_focused(id)));
        let Some(target) = ordered
            .filter(|(id, _, _)| !chats.views.iter().any(|chat| &chat.conversation == id))
            .find(|(id, _, _)| !chats.retry_at_ms.contains_key(id))
        else {
            return;
        };
        let conversation = &target.0;
        let Ok(id) = ConversationId::new(conversation) else {
            return;
        };
        if let Some(workers) = workers {
            match chat_open::PendingOpen::start(
                workers,
                *access,
                ending,
                offline.clone(),
                target.clone(),
                id,
            ) {
                Ok(opening) => {
                    chats.opening = Some(opening);
                    return;
                }
                Err(error) => tracing::debug!(
                    conversation,
                    ?error,
                    "retained Product worker creation failed"
                ),
            }
        } else if let Some(session) =
            chat_open::open_view(access, &self.clock, ending, offline, &id)
        {
            chats.adopt_view(conversation, session);
            return;
        }
        chats.retry_at_ms.insert(
            conversation.clone(),
            self.clock.elapsed_ms().saturating_add(CHAT_OPEN_BACKOFF_MS),
        );
    }

    /// Read each followed conversation through to its record head. A failure
    /// is returned before the grant cursor moves.
    #[allow(clippy::too_many_arguments)]
    fn copy_granted(
        &mut self,
        connection: &GatewayConnection,
        receiver: &Id,
        epoch: u64,
        stop: &ReadStop,
        entries: &[(String, bool, Option<String>, i64)],
        withdrawn: &mut Vec<String>,
        on_withdrawn: &mut impl FnMut(&[String]),
    ) -> Result<(), ReadFailure> {
        for (conversation, ..) in last_present(entries) {
            let conversation_id =
                ConversationId::new(&conversation).map_err(|_| ReadFailure::Protocol)?;
            loop {
                if stop.is_stopped() {
                    return Err(ReadFailure::Stopped);
                }
                let outcome =
                    self.records(connection, receiver, epoch, conversation_id.clone(), false)?;
                if self.copied(
                    outcome,
                    receiver.as_str(),
                    &conversation,
                    withdrawn,
                    on_withdrawn,
                )? != CopyStop::More
                {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Take chat views that have arrived and copy the records they name.
    #[allow(clippy::too_many_arguments)]
    fn drain_chats(
        &mut self,
        records: &GatewayConnection,
        receiver: &Id,
        epoch: u64,
        chats: &mut Vec<FollowedChat>,
        withdrawn: &mut Vec<String>,
        on_withdrawn: &mut impl FnMut(&[String]),
    ) -> Result<bool, ReadFailure> {
        Self::poll_chats(chats)?;
        self.drain_ready_chat(
            records,
            receiver,
            epoch,
            chats,
            withdrawn,
            on_withdrawn,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn drain_ready_chat(
        &mut self,
        records: &GatewayConnection,
        receiver: &Id,
        epoch: u64,
        chats: &mut Vec<FollowedChat>,
        withdrawn: &mut Vec<String>,
        on_withdrawn: &mut impl FnMut(&[String]),
        focused: Option<&str>,
    ) -> Result<bool, ReadFailure> {
        let Some(index) = chats
            .iter()
            .position(|chat| chat.pending && focused.is_none_or(|id| chat.conversation == id))
        else {
            return Ok(false);
        };
        let conversation =
            ConversationId::new(&chats[index].conversation).map_err(|_| ReadFailure::Protocol)?;
        tracing::debug!(conversation = %conversation, "retained Product chat servicing");
        let copied = self.copy_batch(
            records,
            receiver,
            epoch,
            conversation,
            withdrawn,
            on_withdrawn,
        )?;
        if copied == CopyStop::Gone {
            chats.remove(index);
            return Ok(true);
        }
        chats[index].pending = copied == CopyStop::More;
        let next = (index + 1) % chats.len();
        chats.rotate_left(next);
        Ok(false)
    }

    fn poll_chats(chats: &mut Vec<FollowedChat>) -> Result<(), ReadFailure> {
        let mut index = 0;
        while index < chats.len() {
            match chats[index].connection.poll_view(VIEW_PROBE_MS) {
                Ok(Some(crate::read_only_sync::application::follow::Wait::View { .. })) => {
                    tracing::debug!(
                        conversation = chats[index].conversation,
                        "retained Product chat ready"
                    );
                    chats[index].pending = true;
                }
                Ok(Some(crate::read_only_sync::application::follow::Wait::Ended(_))) => {
                    chats.remove(index);
                    continue;
                }
                Ok(None) => {}
                Err(error) => return Err(failure(error)),
            }
            index += 1;
        }
        Ok(())
    }

    fn copy_batch(
        &mut self,
        connection: &GatewayConnection,
        receiver: &Id,
        epoch: u64,
        conversation: ConversationId,
        withdrawn: &mut Vec<String>,
        on_withdrawn: &mut impl FnMut(&[String]),
    ) -> Result<CopyStop, ReadFailure> {
        let outcome =
            self.records_bounded(connection, receiver, epoch, conversation.clone(), false, 1)?;
        self.copied(
            outcome,
            receiver.as_str(),
            &conversation.to_string(),
            withdrawn,
            on_withdrawn,
        )
    }

    fn copy_one(
        &mut self,
        connection: &GatewayConnection,
        receiver: &Id,
        epoch: u64,
        conversation: ConversationId,
        withdrawn: &mut Vec<String>,
        on_withdrawn: &mut impl FnMut(&[String]),
    ) -> Result<bool, ReadFailure> {
        loop {
            let outcome = self.records(connection, receiver, epoch, conversation.clone(), false)?;
            match self.copied(
                outcome,
                receiver.as_str(),
                &conversation.to_string(),
                withdrawn,
                on_withdrawn,
            )? {
                CopyStop::More => continue,
                CopyStop::Held => return Ok(false),
                CopyStop::Gone => return Ok(true),
            }
        }
    }

    /// How far one conversation's copy got. `Gone` means the owner deleted it
    /// without a grant tombstone: the local grant and transcript are removed
    /// and the audit is told.
    fn copied(
        &mut self,
        outcome: Conversation,
        receiver: &str,
        conversation: &str,
        withdrawn: &mut Vec<String>,
        on_withdrawn: &mut impl FnMut(&[String]),
    ) -> Result<CopyStop, ReadFailure> {
        match outcome {
            Conversation::Read { complete: false } => Ok(CopyStop::More),
            Conversation::Read { complete: true } => Ok(CopyStop::Held),
            Conversation::Unread { .. } => Err(ReadFailure::Unreachable),
            Conversation::Withdrawn => {
                let removed = self
                    .cache
                    .withdraw_grant_entries(
                        receiver,
                        false,
                        &[(conversation.to_owned(), true, None, 0_i64)],
                    )
                    .map_err(|error| cache_failure(&error))?;
                if !removed.is_empty() {
                    withdrawn.extend(removed.iter().cloned());
                    on_withdrawn(&removed);
                }
                Ok(CopyStop::Gone)
            }
        }
    }

    fn read_in(
        &mut self,
        access: ReaderAccess<'_>,
        stop: &Arc<ReadStop>,
        budget: Duration,
        max_withdrawn: usize,
        withdrawn: &mut Vec<String>,
        selection: ReadSelection<'_>,
    ) -> (Result<ReadReport, ReadFailure>, bool) {
        let receiver = access.receiver.to_owned();
        let ending = Arc::new(Stopping::new(
            stop.clone(),
            self.clock.clone(),
            self.clock
                .elapsed_ms()
                .saturating_add(u64::try_from(budget.as_millis()).unwrap_or(u64::MAX)),
        ));
        let before = withdrawn.len();
        self.progressed = false;
        let offline = Arc::new(AtomicBool::new(false));
        let result = self.read_inner(
            access,
            &ending,
            &offline,
            max_withdrawn,
            withdrawn,
            selection,
        );
        let progressed = self.progressed || withdrawn.len() > before;
        let end = read_end(result, stop.is_stopped(), ending.spent(), progressed);
        let result = match away(end, offline.load(Ordering::SeqCst)) {
            ReadEnd::Read(report) => Ok(report),
            ReadEnd::Incomplete => match self.conversation_ids(&receiver) {
                Ok(ids) => Ok(ReadReport {
                    moved: true,
                    complete: false,
                    conversations: ids.len(),
                }),
                Err(failure) => Err(failure),
            },
            ReadEnd::Failed(failure) => Err(failure),
        };
        (result, progressed)
    }

    fn read_inner(
        &mut self,
        access: ReaderAccess<'_>,
        ending: &Arc<Stopping>,
        offline: &Arc<AtomicBool>,
        max_withdrawn: usize,
        withdrawn: &mut Vec<String>,
        selection: ReadSelection<'_>,
    ) -> Result<ReadReport, ReadFailure> {
        let follow = selection.follow;
        let receiver = Id::new(access.receiver).map_err(|_| ReadFailure::Protocol)?;
        // Local retention choice is independent of remote availability.
        if let (Some(rule), Some(scope)) = (follow, self.catalogue_scope(&receiver)?) {
            self.cache
                .retain_catalogue(&scope, &|id| rule.contains(id))
                .map_err(|error| cache_failure(&error))?;
        }
        let session = self.open_session(&access, ending, offline)?;
        let connection = GatewayConnection::new(session);
        let epoch = access.access_epoch;

        let mut catalogue =
            connection.catalogue(receiver.clone(), epoch, access.role.catalogue_reader());
        let discovery = connection.run(|| catalogue.discover()).map_err(failure)?;
        let (scope, head) = match (discovery.result, discovery.outcome.failure) {
            (_, Some(error)) => return Err(failure(error)),
            (Some(Ok(found)), None) => found,
            (Some(Err(error)), None) => return Err(failure(error)),
            (None, None) => return Err(ReadFailure::Protocol),
        };
        // The cache holds one catalogue per receiver: the scope it first
        // read. A peer cannot name the owner whose catalogue it is answered,
        // so an answer naming another stream or origin does not continue it.
        if self
            .catalogue_scope(&receiver)?
            .is_some_and(|kept| kept != scope)
        {
            return Err(ReadFailure::ResetRequired);
        }
        let saved = self
            .cache
            .retained_catalogue_progress(&receiver, scope.origin(), scope.stream())
            .map_err(|error| cache_failure(&error))?;
        if saved
            .as_ref()
            .is_some_and(|saved| saved.scope != scope || saved.completed > head)
        {
            return Err(ReadFailure::ResetRequired);
        }
        #[cfg(feature = "joined-record-pilot")]
        let focused_failure = match (saved.as_ref(), follow, selection.focus) {
            (Some(_), Some(rule), Some(focus))
                if focus.scope.receiver() == &receiver
                    && focus.scope.origin() == scope.origin()
                    && focus.scope.access_epoch() == scope.access_epoch()
                    && rule.contains(focus.scope.stream().as_str()) =>
            {
                match carrier::grant_backfill::recover_focused(
                    self,
                    &connection,
                    epoch,
                    focus,
                    ending,
                ) {
                    Ok(()) => None,
                    Err(error) if holds_back(error) => Some(error),
                    Err(error) => return Err(error),
                }
            }
            _ => None,
        };
        #[cfg(not(feature = "joined-record-pilot"))]
        let focused_failure = None;
        let walk = self
            .cache
            .retained_walk(&receiver, scope.origin(), scope.stream())
            .map_err(|error| cache_failure(&error))?;
        if settled(saved.as_ref(), walk, head) {
            let live = self.live(&scope)?;
            let covered = match follow {
                None => true,
                Some(rule) => rule.covers(live.iter().map(|id| id.as_str())),
            };
            if covered {
                if let Some(error) = focused_failure {
                    return Err(error);
                }
                return Ok(ReadReport {
                    moved: self.progressed,
                    complete: true,
                    conversations: live.len(),
                });
            }
        }

        let mut authorizer = catalogue.authorizer();
        let selection = |id: &str| follow.is_none_or(|rule| rule.contains(id));
        let mut cache = self
            .cache
            .selected_catalogue(follow.map(|_| &selection as &dyn Fn(&str) -> bool));
        let attempt = connection.run(|| {
            run_catalogue(
                &scope,
                &mut authorizer,
                &mut catalogue,
                &mut cache,
                CATALOGUE_PAGES,
            )
        });
        // Pages it applied stand however the pass then ended.
        let applied = self
            .cache
            .retained_catalogue_progress(&receiver, scope.origin(), scope.stream())
            .ok()
            .flatten();
        self.progressed |= applied != saved;
        let catalogue_failure =
            |error| read_failure_with_held_storage(failure(error), focused_failure);
        let attempt = attempt.map_err(catalogue_failure)?;
        let (catalogue_complete, held_back) = match (attempt.result, attempt.outcome.failure) {
            (_, Some(error)) => return Err(catalogue_failure(error)),
            (Some(Ok(run)), None) => (run.complete, None),
            (Some(Err(CatalogueError::Store(CatalogueStoreError::ResetRequired))), None) => {
                return Err(ReadFailure::ResetRequired)
            }
            (Some(Err(CatalogueError::Store(_))), None) => {
                let refused = self
                    .cache
                    .take_refusal()
                    .map_or(ReadFailure::Cache, |error| cache_failure(&error));
                if !holds_back(refused) {
                    return Err(refused);
                }
                (false, Some(refused))
            }
            (Some(Err(_)), None) | (None, None) => return Err(ReadFailure::Protocol),
        };

        let ids = self.live(&scope)?;
        let each = read_each(
            ids,
            held_read_failure(focused_failure, held_back),
            max_withdrawn,
            &mut Each {
                reader: self,
                connection: &connection,
                receiver: &receiver,
                epoch,
                scope: &scope,
                ending,
            },
            withdrawn,
        )?;
        let complete = walked(catalogue_complete && each, || {
            let progress = self
                .cache
                .retained_catalogue_progress(&receiver, scope.origin(), scope.stream())?
                .ok_or(CacheError::Stale)?;
            self.cache
                .note_walk(&scope, progress.completed, progress.generation)
        })?;
        Ok(ReadReport {
            moved: true,
            complete,
            conversations: self.live(&scope)?.len(),
        })
    }

    /// Read `conversation` into a bounded in-memory cache, leaving the retained
    /// replica unchanged. No catalogue must have been polled first. A conversation
    /// the gateway does not grant is `Refused`.
    pub fn open_without_replicating(
        access: ReaderAccess<'_>,
        conversation: &ConversationId,
        stop: &Arc<ReadStop>,
        budget: Duration,
        keep_bytes: u64,
        clocks: &(Arc<dyn WallClock>, Arc<dyn MonotonicClock>),
    ) -> Result<(), ReadFailure> {
        let receiver = Id::new(access.receiver).map_err(|_| ReadFailure::Protocol)?;
        let policy = retained_policy_bytes(keep_bytes).map_err(|error| cache_failure(&error))?;
        let cache = ReadOnlyCache::ephemeral(policy, clocks.0.clone())
            .map_err(|error| cache_failure(&error))?;
        let mut transient = Self {
            cache,
            policy,
            wall: clocks.0.clone(),
            clock: clocks.1.clone(),
            progressed: false,
            #[cfg(feature = "joined-record-pilot")]
            grant_live: None,
        };
        let ending = Arc::new(Stopping::new(
            stop.clone(),
            clocks.1.clone(),
            clocks
                .1
                .elapsed_ms()
                .saturating_add(u64::try_from(budget.as_millis()).unwrap_or(u64::MAX)),
        ));
        let offline = Arc::new(AtomicBool::new(false));
        let session = transient.open_session(&access, &ending, &offline)?;
        let connection = GatewayConnection::new(session);
        // Each driver pass is bounded to RECORD_PAGES, not the whole explicit
        // read. Resume that same transient checkpoint while the connection's
        // original stop/deadline still permits progress.
        loop {
            if ending.cancelled() {
                return Err(ReadFailure::Unreachable);
            }
            match transient.records(
                &connection,
                &receiver,
                access.access_epoch,
                conversation.clone(),
                false,
            )? {
                Conversation::Withdrawn => return Err(ReadFailure::Refused),
                Conversation::Unread { .. } => return Err(ReadFailure::Unreachable),
                Conversation::Read { complete: false } => continue,
                Conversation::Read { complete: true } => return Ok(()),
            }
        }
    }

    /// A new pinned connection for this call. It uses the same key, pin,
    /// credential, relay and stop as a checkpoint read, and not that read's
    /// socket. A subscription does not write the cache.
    fn open_session(
        &self,
        access: &ReaderAccess<'_>,
        ending: &Arc<Stopping>,
        offline: &Arc<AtomicBool>,
    ) -> Result<Session, ReadFailure> {
        connect_reader(access, &self.clock, ending, offline)
    }

    /// One conversation's records, from what the cache holds to the head;
    /// with `withdraw_only`, only whether the gateway still grants it.
    fn records(
        &mut self,
        connection: &GatewayConnection,
        receiver: &Id,
        epoch: u64,
        conversation: ConversationId,
        withdraw_only: bool,
    ) -> Result<Conversation, ReadFailure> {
        self.records_bounded(
            connection,
            receiver,
            epoch,
            conversation,
            withdraw_only,
            RECORD_PAGES,
        )
    }

    fn records_bounded(
        &mut self,
        connection: &GatewayConnection,
        receiver: &Id,
        epoch: u64,
        conversation: ConversationId,
        withdraw_only: bool,
        pages: usize,
    ) -> Result<Conversation, ReadFailure> {
        let mut source = connection.records(receiver.clone(), epoch, conversation);
        let discovery = connection.run(|| source.discover()).map_err(failure)?;
        let scope = match (discovery.result, discovery.outcome.failure) {
            (_, Some(GatewayError::Record(RecordReadErrorCode::WrongOwner))) => {
                return Ok(Conversation::Withdrawn)
            }
            (_, Some(error)) => return unread(error),
            (Some(Ok((scope, _))), None) => scope,
            (Some(Err(error)), None) => return unread(error),
            (None, None) => return Err(ReadFailure::Protocol),
        };
        if withdraw_only {
            return Ok(Conversation::Unread {
                connection_kept: true,
            });
        }
        let saved = self.transcript_progress(&scope);
        let mut authorizer = source.authorizer();
        let (cache, limits, wall) = (&mut self.cache, self.policy.suffix_page(), &self.wall);
        let attempt = connection.run(|| {
            run_records(
                &scope,
                &mut authorizer,
                &mut source,
                cache,
                limits,
                pages,
                wall.as_ref(),
            )
        });
        // Pages it applied stand however the run then ended.
        self.progressed |= self.transcript_progress(&scope) != saved;
        let attempt = attempt.map_err(failure)?;
        let refusal = self.cache.take_refusal();
        match (attempt.result, attempt.outcome.failure) {
            (_, Some(error)) => unread(error),
            (Some(Ok(run)), None) => Ok(Conversation::Read {
                complete: run.complete,
            }),
            (Some(Err(RecordDriverError { cause, .. })), None) => match cause {
                cause if record_requires_reset(&cause) => Err(ReadFailure::ResetRequired),
                RecordDriverCause::Cache(error) => Err(cache_failure(&error)),
                RecordDriverCause::Core(SyncError::Store(_)) => {
                    Err(refusal.as_ref().map_or(ReadFailure::Cache, cache_failure))
                }
                RecordDriverCause::Core(_) => Ok(Conversation::Unread {
                    connection_kept: false,
                }),
            },
            (None, None) => Err(ReadFailure::Protocol),
        }
    }

    /// How far the cache holds `scope`'s transcript; `None` when it holds
    /// none or cannot say.
    fn transcript_progress(&mut self, scope: &Scope) -> Option<CachedProgress> {
        self.cache
            .retained_transcript_progress(scope.receiver(), scope.origin(), scope.stream())
            .ok()
            .flatten()
    }

    /// The catalogue scope the cache holds for `receiver`, if any.
    fn catalogue_scope(&mut self, receiver: &Id) -> Result<Option<Scope>, ReadFailure> {
        self.cache
            .catalogue_scope_of(receiver)
            .map_err(|error| cache_failure(&error))
    }

    /// Every conversation the cache holds under `scope` that is not deleted.
    fn live(&mut self, scope: &Scope) -> Result<Vec<Id>, ReadFailure> {
        let mut live = Vec::new();
        let mut after: Option<EntryKey> = None;
        loop {
            let Some(page) = self
                .cache
                .retained_catalogue_page(
                    scope.receiver(),
                    scope.origin(),
                    scope.stream(),
                    after.as_ref(),
                    MAX_CATALOGUE_ENTRIES,
                )
                .map_err(|error| cache_failure(&error))?
            else {
                return Ok(live);
            };
            live.extend(
                page.entries()
                    .iter()
                    .filter(|entry| !entry.manifest().deleted)
                    .map(|entry| entry.manifest().key.id.clone()),
            );
            match page.next() {
                Some(next) => after = Some(next.clone()),
                None => return Ok(live),
            }
        }
    }
}

/// Whether the cache is settled at the gateway's catalogue `head`: its
/// progress completed there with no pass under way, and a walk of every
/// cached conversation finished at that same head and progress generation.
/// Progress alone is not enough: a walk cut short after the catalogue pass
/// leaves conversations the gateway no longer grants, and only walking them
/// withdraws them.
fn settled(saved: Option<&CatalogueProgress>, walk: Option<(u64, u64)>, head: u64) -> bool {
    saved.is_some_and(|saved| {
        saved.completed == head
            && saved.active.is_none()
            && walk == Some((saved.completed, saved.generation))
    })
}

/// Whether a read that walked everything it holds is complete: only when the
/// walk was, and then `note` keeps that in the cache. The note is the
/// evidence a later read settles on, so a note that cannot be written fails
/// the read as the cache's own failure (`Quota`, `Cache`, ...): it is backed
/// off like any cache failure rather than walked again at once.
fn walked(
    complete: bool,
    note: impl FnOnce() -> Result<(), CacheError>,
) -> Result<bool, ReadFailure> {
    if !complete {
        return Ok(false);
    }
    note().map_err(|error| cache_failure(&error))?;
    Ok(true)
}

/// How a read that has returned ends, from what it returned, whether it was
/// stopped, whether its budget is spent, and whether it saved anything.
#[derive(Clone, Debug, Eq, PartialEq)]
enum ReadEnd {
    Read(ReadReport),
    /// Cut short by the budget after saving something: what it saved stands
    /// and the next read carries on from it.
    Incomplete,
    Failed(ReadFailure),
}
/// `end`, reported as `Away` when the read never reached its gateway and
/// the relay said the gateway is not registered with it (`offline`). A
/// read that connected clears `offline`, so a session that fails later is
/// `Unreachable` as before.
fn away(end: ReadEnd, offline: bool) -> ReadEnd {
    match end {
        ReadEnd::Failed(ReadFailure::Unreachable) if offline => ReadEnd::Failed(ReadFailure::Away),
        end => end,
    }
}
fn read_end(
    result: Result<ReadReport, ReadFailure>,
    stopped: bool,
    spent: bool,
    progressed: bool,
) -> ReadEnd {
    match result {
        // A stop shuts the read's sockets, which the read may see first as a
        // closed connection: stopped all the same.
        Err(_) if stopped => ReadEnd::Failed(ReadFailure::Stopped),
        // The budget cut it short, or no conversation started after it. One
        // that saved nothing made no headway: the peer did not answer in
        // time, and it is backed off rather than read again soon.
        Err(ReadFailure::Stopped | ReadFailure::Unreachable) if spent => {
            if progressed {
                ReadEnd::Incomplete
            } else {
                ReadEnd::Failed(ReadFailure::Unreachable)
            }
        }
        Ok(report) if spent && !report.complete && !progressed => {
            ReadEnd::Failed(ReadFailure::Unreachable)
        }
        Ok(report) => ReadEnd::Read(report),
        Err(failure) => ReadEnd::Failed(failure),
    }
}

/// One cached conversation at a time, as [`read_each`] walks them.
trait EachConversation {
    /// Whether the read's budget is spent.
    fn spent(&self) -> bool;
    /// Its record head, and with it its records unless `withdraw_only`.
    fn read(&mut self, id: &Id, withdraw_only: bool) -> Result<Conversation, ReadFailure>;
    /// Remove it from the cache, entry and transcript together.
    fn withdraw(&mut self, id: &Id) -> Result<(), ReadFailure>;
}

/// Every cached conversation `ids`, in order, until the budget is spent,
/// `max_withdrawn` have been withdrawn, or the connection is lost: each one the gateway no longer grants is withdrawn
/// and pushed to `withdrawn`, the rest are read. Whether all were read to the
/// end. A cache write that fails for space or storage (`Quota`, `Cache`; or
/// `held_back`, the catalogue's) does not end the walk: from then on each
/// remaining conversation is asked only whether it is still granted, so a
/// withdrawal always applies, and the walk then ends with that failure,
/// `Quota` first. Any other failure ends it at once: a damaged cache or one
/// that cannot continue is emptied whole, and a lost connection asks nothing
/// more. A walk cut short by a stop or a lost connection after a failure was
/// held back still ends with the held failure: the cache is still full, and
/// the caller lists it so.
fn read_each(
    ids: Vec<Id>,
    held_back: Option<ReadFailure>,
    max_withdrawn: usize,
    each: &mut impl EachConversation,
    withdrawn: &mut Vec<String>,
) -> Result<bool, ReadFailure> {
    let mut held = held_back;
    let mut complete = true;
    let before = withdrawn.len();
    for id in ids {
        // No conversation starts once the budget is spent, or once this
        // read has withdrawn as many as it may.
        if each.spent() || withdrawn.len() - before >= max_withdrawn {
            complete = false;
            break;
        }
        let failed = match each.read(&id, held.is_some()) {
            Ok(Conversation::Read { complete: done }) => {
                complete &= done;
                None
            }
            Ok(Conversation::Withdrawn) => match each.withdraw(&id) {
                Ok(()) => {
                    withdrawn.push(id.as_str().to_owned());
                    None
                }
                Err(failure) => Some(failure),
            },
            Ok(Conversation::Unread { connection_kept }) => {
                complete = false;
                if !connection_kept {
                    break;
                }
                None
            }
            Err(failure) => Some(failure),
        };
        match failed {
            None => {}
            Some(failure) if holds_back(failure) => {
                complete = false;
                held = held_read_failure(held, Some(failure));
            }
            Some(failure) => return Err(read_failure_with_held_storage(failure, held)),
        }
    }
    held.map_or(Ok(complete), Err)
}

/// A failed read kept a page the caller has not announced. The poller wakes
/// subscribers from this answer and does not decide the failures again.
fn retained_page(result: &Result<ReadReport, ReadFailure>, progressed: bool) -> bool {
    progressed
        && matches!(
            result,
            Err(ReadFailure::Quota
                | ReadFailure::Cache
                | ReadFailure::Unreachable
                | ReadFailure::Away)
        )
}

/// A cache failure the rest of a read's withdrawals still go ahead past.
fn holds_back(failure: ReadFailure) -> bool {
    matches!(failure, ReadFailure::Quota | ReadFailure::Cache)
}

fn read_failure_with_held_storage(failure: ReadFailure, held: Option<ReadFailure>) -> ReadFailure {
    match failure {
        ReadFailure::Stopped | ReadFailure::Unreachable => held.unwrap_or(failure),
        _ => failure,
    }
}

fn held_read_failure(
    earlier: Option<ReadFailure>,
    later: Option<ReadFailure>,
) -> Option<ReadFailure> {
    if earlier == Some(ReadFailure::Quota) {
        earlier
    } else {
        later.or(earlier)
    }
}

/// The cache, over one read's connection.
struct Each<'a> {
    reader: &'a mut RetainedCache,
    connection: &'a GatewayConnection,
    receiver: &'a Id,
    epoch: u64,
    scope: &'a Scope,
    ending: &'a Stopping,
}
impl EachConversation for Each<'_> {
    fn spent(&self) -> bool {
        self.ending.spent()
    }
    fn read(&mut self, id: &Id, withdraw_only: bool) -> Result<Conversation, ReadFailure> {
        let Ok(conversation) = ConversationId::new(id.as_str()) else {
            return Err(ReadFailure::CacheDamaged);
        };
        self.reader.records(
            self.connection,
            self.receiver,
            self.epoch,
            conversation,
            withdraw_only,
        )
    }
    fn withdraw(&mut self, id: &Id) -> Result<(), ReadFailure> {
        self.reader
            .cache
            .withdraw(self.scope, id)
            .map_err(|error| cache_failure(&error))
    }
}

/// What one conversation's read came to.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Conversation {
    Read {
        complete: bool,
    },
    /// The gateway no longer grants it.
    Withdrawn,
    /// Not read this time; the next read tries again.
    Unread {
        connection_kept: bool,
    },
}

/// A conversation that could not be read: the reader's authority, the
/// connection or a stop end the whole read; anything else leaves that one
/// conversation for next time.
fn unread(error: GatewayError) -> Result<Conversation, ReadFailure> {
    // Preserve connection evidence before the per-conversation Protocol bucket
    // loses the distinction between a close and a source/shape failure.
    if error.connection_outcome().is_some() {
        return Err(failure(error));
    }
    match failure(error) {
        ReadFailure::Protocol => Ok(Conversation::Unread {
            connection_kept: error == GatewayError::Record(RecordReadErrorCode::SourcePreparing),
        }),
        other => Err(other),
    }
}

/// One policy publication for both retained reads and enrollment purges.
fn retained_policy() -> Result<CachePolicy, CacheError> {
    retained_policy_bytes(CACHE_BYTES)
}

fn retained_policy_bytes(database_bytes: u64) -> Result<CachePolicy, CacheError> {
    if !(FOLLOW_KEEP_MIN..=FOLLOW_KEEP_MAX).contains(&database_bytes) {
        return Err(CacheError::InvalidPolicy);
    }
    let limits = Limits::new(
        MAX_RECORD_PAGE_RECORDS,
        MAX_RECORD_PAGE_PAYLOAD_BYTES,
        MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
    )
    .map_err(|_| CacheError::InvalidPolicy)?;
    CachePolicy::new(database_bytes, CHECKPOINT_BYTES, limits)
}

// The stored cursor cannot continue under this source. Both the ordinary
// product read and an explicit joined record pull require an explicit reset.
fn record_requires_reset(cause: &RecordDriverCause) -> bool {
    matches!(
        cause,
        RecordDriverCause::Core(
            SyncError::Store(StoreError::ScopeMismatch { .. }) | SyncError::SourceBehindCheckpoint
        )
    )
}

/// A cache failure as the caller acts on it: a cache that cannot be read as
/// one is emptied, a full one is reported as such, and anything else may pass.
fn cache_failure(error: &CacheError) -> ReadFailure {
    match error {
        CacheError::Corrupt | CacheError::OutdatedSchema | CacheError::CatalogueMetadata => {
            ReadFailure::CacheDamaged
        }
        CacheError::Uncertain => ReadFailure::CacheUncertain,
        CacheError::Quota => ReadFailure::Quota,
        CacheError::Scope { .. } => ReadFailure::ResetRequired,
        _ => ReadFailure::Cache,
    }
}

/// One `artifact.read` range from the peer `access` names. The range is the
/// caller's. Nothing is written to a cache. A file the peer does not hold, or
/// a conversation it does not grant, is [`ReadFailure::Product`].
pub fn read_peer_artifact(
    access: ReaderAccess<'_>,
    file: PeerArtifact<'_>,
    clock: &Arc<dyn MonotonicClock>,
    budget: Duration,
) -> Result<Vec<u8>, ReadFailure> {
    if file.max_bytes == 0
        || file.max_bytes as u64 > HELD_FILE_RANGE_BYTES
        || file.size == 0
        || file.offset >= file.size
    {
        return Err(ReadFailure::Protocol);
    }
    let stop = ReadStop::new();
    let until = clock
        .elapsed_ms()
        .saturating_add(u64::try_from(budget.as_millis()).unwrap_or(u64::MAX));
    let ending = Arc::new(Stopping::new(stop, Arc::clone(clock), until));
    let offline = Arc::new(AtomicBool::new(false));
    let session = connect_reader(&access, clock, &ending, &offline)?;
    let connection = GatewayConnection::new(session);
    let params = ArtifactReadParams {
        conversation_id: Some(file.conversation.to_string()),
        artifact_id: None,
        digest: file.digest.to_owned(),
        mime_type: file.media_type.to_owned(),
        size: file.size,
        offset: file.offset,
        max_bytes: file.max_bytes as u64,
    };
    match read_named(&connection, params) {
        Ok(bytes) => {
            let room = file.size - file.offset;
            let limit = room.min(file.max_bytes as u64);
            if bytes.is_empty() || bytes.len() as u64 > limit {
                Err(ReadFailure::Protocol)
            } else {
                Ok(bytes)
            }
        }
        Err(error) => Err(artifact::held_file_failure(error)),
    }
}

fn connect_reader(
    access: &ReaderAccess<'_>,
    clock: &Arc<dyn MonotonicClock>,
    ending: &Arc<Stopping>,
    offline: &Arc<AtomicBool>,
) -> Result<Session, ReadFailure> {
    let policy = GatewayPolicy::new(
        HANDSHAKE_MS,
        PASSIVE_MIN_REQUEST_TIMEOUT_MS,
        UNEXPECTED_EVENTS,
    )
    .map_err(|_| ReadFailure::Protocol)?;
    Session::connect(
        access.address,
        DeviceEvidence {
            identity: access.identity,
            pin: access.pin,
            credential: access.credential,
        },
        access.client_id,
        &StoppableConnector {
            ending: ending.clone(),
            // A pin that is no Ed25519 key fails TLS whatever the route.
            relay: access.relay.and_then(|address| {
                Some(RelayRoute {
                    address: address.clone(),
                    key: relay_key(&access.pin)?,
                })
            }),
            offline: offline.clone(),
        },
        Arc::clone(clock),
        ending.clone(),
        policy,
    )
    .map_err(failure)
}

/// A gateway failure as the caller acts on it.
fn grant_cursor_refused(error: &GatewayError) -> bool {
    matches!(
        error,
        GatewayError::Subscription(
            crate::read_only_sync::application::SubscriptionRefusal::Subscription(
                crate::read_only_sync::application::SubscriptionCode::CursorAhead,
            )
        )
    )
}

fn failure(error: GatewayError) -> ReadFailure {
    if let Some(outcome) = error.connection_outcome() {
        return match outcome {
            ConnectionOutcome::Retryable | ConnectionOutcome::TerminalShutdown => {
                ReadFailure::Unreachable
            }
            ConnectionOutcome::TerminalRevoke => ReadFailure::Refused,
            ConnectionOutcome::TerminalProtocol => ReadFailure::Protocol,
        };
    }
    if asks_status(error) {
        return ReadFailure::Refused;
    }
    match error {
        GatewayError::Cancelled => ReadFailure::Stopped,
        GatewayError::TimedOut | GatewayError::Transport | GatewayError::NativeHandshake => {
            ReadFailure::Unreachable
        }
        _ => ReadFailure::Protocol,
    }
}

#[cfg(test)]
#[path = "../tests/retained/read.rs"]
mod tests;

#[cfg(test)]
mod grant_frames {
    use super::{
        finish_staged, revoked_by_gateway, stage_grant_page, ReadFailure, STAGED_GRANT_BYTES,
    };
    use nessa_contract_people::shapes::{GrantFrameEntry, GrantStreamCursor, GrantsChanged};

    fn entry(id: &str, absent: bool) -> GrantFrameEntry {
        GrantFrameEntry {
            conversation_id: id.to_owned(),
            absent,
            capabilities: (!absent).then(|| "read".to_owned()),
            policy_revision: Some("1".to_owned()),
        }
    }

    fn frame(snapshot: Option<&str>, grants: Vec<GrantFrameEntry>) -> GrantsChanged {
        changed(true, snapshot, grants)
    }

    fn changed(
        complete: bool,
        snapshot: Option<&str>,
        grants: Vec<GrantFrameEntry>,
    ) -> GrantsChanged {
        GrantsChanged {
            subscription_id: "sub".to_owned(),
            cursor: GrantStreamCursor {
                incarnation: "inc".to_owned(),
                position: "2".to_owned(),
            },
            complete,
            replaces: true,
            snapshot_id: snapshot.map(str::to_owned),
            grants,
        }
    }

    #[test]
    fn a_replacement_snapshot_drops_the_staged_prefix() {
        let mut staged = vec![entry("old", false)];
        let mut snapshot = Some("1".to_owned());
        let done = finish_staged(
            &mut staged,
            &mut snapshot,
            &frame(Some("2"), vec![entry("new", false)]),
        );
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].conversation_id, "new");
        assert!(staged.is_empty());
    }

    #[test]
    fn the_last_page_of_a_snapshot_keeps_the_prefix() {
        let mut staged = vec![entry("first", false)];
        let mut snapshot = Some("4".to_owned());
        let done = finish_staged(
            &mut staged,
            &mut snapshot,
            &frame(Some("4"), vec![entry("second", false)]),
        );
        assert_eq!(
            done.iter()
                .map(|entry| entry.conversation_id.as_str())
                .collect::<Vec<_>>(),
            vec!["first", "second"]
        );
    }

    #[test]
    fn a_replacement_counts_a_missing_grant_as_revoked() {
        let entries = vec![entry("kept", false)];
        assert!(revoked_by_gateway("gone", true, &entries));
        assert!(!revoked_by_gateway("kept", true, &entries));
        assert!(!revoked_by_gateway("gone", false, &entries));
        assert!(revoked_by_gateway("gone", false, &[entry("gone", true)]));
        assert!(revoked_by_gateway(
            "gone",
            false,
            &[entry("gone", false), entry("gone", true)]
        ));
        assert!(!revoked_by_gateway(
            "gone",
            false,
            &[entry("gone", true), entry("gone", false)]
        ));
    }

    #[test]
    fn a_later_page_past_the_staging_budget_is_not_kept() {
        let mut staged = vec![entry("kept", false)];
        let mut bytes = STAGED_GRANT_BYTES;
        let mut snapshot = Some("7".to_owned());
        let refused = stage_grant_page(
            &mut staged,
            &mut bytes,
            &mut snapshot,
            &changed(false, Some("7"), vec![entry("more", false)]),
        );
        assert_eq!(refused, Err(ReadFailure::Protocol));
        assert_eq!(staged.len(), 1);
        assert_eq!(staged[0].conversation_id, "kept");
        assert_eq!(bytes, STAGED_GRANT_BYTES);
        assert_eq!(snapshot.as_deref(), Some("7"));
    }
}

#[cfg(test)]
mod stop_sockets {
    use super::{ReadStop, SessionInterrupt, Socket};
    use std::io::{ErrorKind, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn interrupting_one_retained_connection_leaves_the_other_open() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let stop = ReadStop::new();
        let run = Arc::new(());
        let connect = || {
            let stream = TcpStream::connect(address).unwrap();
            let (peer, _) = listener.accept().unwrap();
            peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let handle = stop.register(&run, &stream).unwrap();
            (
                Socket::new(stream, stop.clone(), handle.clone()),
                peer,
                handle,
            )
        };
        let (mut records, mut records_peer, interrupt) = connect();
        let (mut product, mut product_peer, _) = connect();
        interrupt.interrupt().unwrap();
        interrupt.interrupt().unwrap();
        assert!(!stop.is_stopped());
        assert_eq!(
            records.write(b"x").unwrap_err().kind(),
            ErrorKind::ConnectionAborted
        );
        assert_eq!(
            records.flush().unwrap_err().kind(),
            ErrorKind::ConnectionAborted
        );
        assert_eq!(records_peer.read(&mut [0]).unwrap(), 0);

        drop(records);
        assert_eq!(stop.lock().len(), 1);
        product.write_all(b"p").unwrap();
        let mut byte = [0];
        product_peer.read_exact(&mut byte).unwrap();
        assert_eq!(byte, *b"p");

        stop.stop();
        assert_eq!(product_peer.read(&mut byte).unwrap(), 0);
        assert_eq!(
            product.write(b"x").unwrap_err().kind(),
            ErrorKind::ConnectionAborted
        );
    }

    #[test]
    fn retiring_an_opener_closes_its_present_and_late_sockets_only() {
        struct Clock;
        impl super::MonotonicClock for Clock {
            fn elapsed_ms(&self) -> u64 {
                0
            }
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let stop = ReadStop::new();
        let owner = || super::Stopping::new(stop.clone(), Arc::new(Clock), u64::MAX);
        let opener = owner();
        let grant = owner();
        let connect = |owner: &super::Stopping| {
            let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (peer, _) = listener.accept().unwrap();
            peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let handle = owner.register(&stream).unwrap();
            (Socket::new(stream, stop.clone(), handle), peer)
        };
        let (_existing, mut existing_peer) = connect(&opener);
        let (mut sibling, mut sibling_peer) = connect(&grant);

        opener.interrupt_owner();
        let (_late, mut late_peer) = connect(&opener);
        let mut byte = [0];
        assert_eq!(existing_peer.read(&mut byte).unwrap(), 0);
        assert_eq!(late_peer.read(&mut byte).unwrap(), 0);
        assert!(!grant.note_end());
        sibling.write_all(b"g").unwrap();
        sibling_peer.read_exact(&mut byte).unwrap();
        assert_eq!(byte, *b"g");
        stop.stop();
        assert_eq!(sibling_peer.read(&mut byte).unwrap(), 0);
    }

    #[test]
    fn a_closed_socket_leaves_the_stop_and_the_others_stay() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let stop = ReadStop::new();
        let read = Arc::new(());
        let first = TcpStream::connect(address).unwrap();
        let second = TcpStream::connect(address).unwrap();
        let first_id = stop.register(&read, &first).unwrap();
        let _second_id = stop.register(&read, &second).unwrap();
        stop.forget(&first_id);
        assert_eq!(stop.lock().len(), 1);
        stop.release(&read);
        assert!(stop.lock().is_empty());
    }
}
