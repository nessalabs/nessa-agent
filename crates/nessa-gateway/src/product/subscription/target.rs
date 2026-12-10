//! One subscription's task (`docs/design/record-subscriptions.md`).
//!
//! It registers every source a change can come from, then reads, sends what
//! changed, waits for the writer to write it, and reads again when a source
//! says something changed — or at once while the transcript is still being
//! replayed in bounded reads. Registration comes before the first read, so a
//! change that lands during or after any read leaves a source dirty, and the
//! next wait returns at once: no change is missed between replay and live
//! (row S7).
//!
//! Every batch is admitted by [`authorize_batch`] and nothing else.
//!
//! The agent catalog (`agents.subscribe`) is followed the same way, with one
//! wake source: the native hooks choice's count of commands. Its batch is the catalog `agents.list`
//! answers, read again; nothing of a conversation is read or watched for it.

use super::delivery::{Deadline, Outgoing, SubscriptionDeliveries};
use super::list_feed::ListFeed;
use super::visible_route::follow_visible_route;
use crate::conversation::application::WindowFocus;
use crate::conversation::application::{
    error_code, ArtifactIndexEntry, CatalogueChangeWatch, CatalogueWatchState, ConversationError,
    ConversationService, GrantedConversationRead, ReadOpening,
};
use crate::conversation::domain::artifact_removal_change;
use crate::product::{
    conversation::{caller, read_view, trace_conversation_index},
    passive_read::deadlines::{PASSIVE_READ_TIMEOUT, RECORD_SEND_TIMEOUT},
    read_access,
    socket::{admit_now, failure, success},
    state::{note_limit, ProductRouteState},
};
use crate::timer::clock;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::Owner;
use nessa_peer_gateways::infrastructure::PeerLiveRecordSelection;
use nessa_projection::CommittedCursor;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::generated::{
    product_event, product_method, ArtifactChangeKind, ArtifactChanged, ConversationListed,
    ConversationSubscribeResult, ConversationSubscriptionEndReason, ConversationSubscriptionEnded,
    ConversationSubscriptionErrorCode, ConversationView, ConversationViewCursor,
    ConversationViewed, MAX_PAYLOAD_BYTES, SUBSCRIPTION_DELIVERY_TIMEOUT_MS,
};
use nessa_protocol::product::passive_read::decimal_u64;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_protocol::protocol::{EventFrame, OutgoingMessage};
use nessa_sdk::application::agent_execution::sessions::{
    ChangeWatchError, ChangeWatchState, CommittedChangeWatch, StorageError,
};
use nessa_timer::clock::{timeout_at, Instant};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::sync::{watch, OwnedSemaphorePermit};

/// How long a frame may wait for the writer before its subscription is
/// ended as lagging (row S10).
pub(super) const DELIVERY_TIMEOUT: Duration =
    Duration::from_millis(SUBSCRIPTION_DELIVERY_TIMEOUT_MS);

/// Room an event's envelope takes beside its payload, measured on the
/// largest the writer frames: the longest of the frame names, and the
/// largest sequence and state version. The frame bound the writer checks
/// (`ordinary_text` in `socket.rs`) is on the whole text, so a payload
/// `fits` admits is never refused there (row S22).
pub(super) fn envelope_bytes() -> usize {
    static BYTES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *BYTES.get_or_init(|| {
        [
            product_event::CONVERSATION_VIEW,
            product_event::CONVERSATION_LISTED,
            product_event::AGENTS_LISTED,
        ]
        .into_iter()
        .map(|name| {
            let frame = EventFrame::push(name, &Value::Null, u64::MAX, u64::MAX)
                .expect("a JSON value serializes");
            OutgoingMessage::Event(frame)
                .to_wire_text()
                .expect("an event frame serializes")
                .len()
                - "null".len()
        })
        .max()
        .expect("three names")
    })
}

/// After a wake, a list waits this long before it reads, so a stream of
/// commits (a reply being saved every 100 ms) costs a few list reads a
/// second, not one per commit. Changes during the wait still collapse into
/// the next read. A view never waits (row L4).
pub const LIST_REREAD_FLOOR: Duration = Duration::from_millis(250);
const SHARED_RETRY: Duration = Duration::from_secs(5);

/// Reads refused for want of a storage read slot are tried again after a
/// short wait, this many times, before the subscription is refused: one
/// commit wakes every subscription at once, and the SDK runs a few reads at
/// a time.
const TRANSIENT_RETRIES: u32 = 6;
const TRANSIENT_BACKOFF: Duration = Duration::from_millis(50);
const TRANSIENT_BACKOFF_CAP: Duration = Duration::from_millis(1000);

/// A view's place in the committed history, as the wire names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::product) struct Cursor {
    pub incarnation: String,
    pub position: u64,
}

impl Cursor {
    pub fn decode(wire: &ConversationViewCursor) -> Option<Self> {
        Some(Self {
            incarnation: wire.incarnation.clone(),
            position: decimal_u64(&wire.position).ok()?,
        })
    }

    fn wire(&self) -> ConversationViewCursor {
        ConversationViewCursor {
            incarnation: self.incarnation.clone(),
            position: self.position.to_string(),
        }
    }

    /// Whether this is behind `floor` in the same history. Another
    /// incarnation is never behind: it replaces what the client holds.
    fn behind(&self, floor: &Self) -> bool {
        self.incarnation == floor.incarnation && self.position < floor.position
    }
}

/// What a subscription follows.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::product) enum Target {
    Events {
        conversation: ConversationId,
        after: Option<String>,
        replay: bool,
        kinds: Vec<String>,
    },
    View {
        conversation: ConversationId,
        after: Option<Cursor>,
    },
    List {
        archived: bool,
    },
    /// The agent catalog, read again each time a paired environment
    /// connects, disconnects or is revoked.
    Agents,
    /// This connection's paired receiver's grant log.
    Grants {
        after: Option<Cursor>,
        request_live_page: bool,
    },
    /// One project's issues (`issue.subscribe`), or every project's when
    /// `project` is `None`, resumed after `after`.
    Issues {
        project: Option<String>,
        after: Option<nessa_issues::application::IssueCursor>,
        /// Whose issues, as the request named them: kind and id. `None`
        /// is the caller's own.
        owner: Option<(String, String)>,
    },
}

impl Target {
    /// Two subscriptions to the same thing on one connection are one too many
    /// (row S18).
    pub fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Events { conversation, .. },
                Self::Events {
                    conversation: other,
                    ..
                },
            ) => conversation == other,
            (
                Self::View { conversation, .. },
                Self::View {
                    conversation: other,
                    ..
                },
            ) => conversation == other,
            (Self::List { archived }, Self::List { archived: other }) => archived == other,
            // One catalog, so one subscription to it on a connection: this is
            // its per-connection bound (`a_second_agent_catalog_subscription_is_a_duplicate`).
            (Self::Agents, Self::Agents) => true,
            // One grant subscription is the connection's capacity, checked
            // before this, so a second is not reported as a duplicate.
            (Self::Grants { .. }, Self::Grants { .. }) => false,
            (
                Self::Issues { project, owner, .. },
                Self::Issues {
                    project: other,
                    owner: other_owner,
                    ..
                },
            ) => project == other && owner == other_owner,
            _ => false,
        }
    }

    fn method(&self) -> &'static str {
        match self {
            Self::Events { .. } => product_method::CONVERSATION_SUBSCRIBE_EVENTS,
            Self::View { .. } => product_method::CONVERSATION_SUBSCRIBE,
            Self::List { .. } => product_method::CONVERSATION_SUBSCRIBE_LIST,
            Self::Agents => product_method::AGENTS_SUBSCRIBE,
            Self::Grants { .. } => product_method::GRANTS_SUBSCRIBE,
            Self::Issues { .. } => product_method::ISSUE_SUBSCRIBE,
        }
    }

    /// The method that stops a subscription to this: the one beside the
    /// method that made it, which asks the same grant.
    pub fn stopped_by(&self) -> &'static str {
        match self {
            Self::View { .. } | Self::List { .. } | Self::Events { .. } => {
                product_method::CONVERSATION_UNSUBSCRIBE
            }
            Self::Agents => product_method::AGENTS_UNSUBSCRIBE,
            Self::Grants { .. } => product_method::GRANTS_UNSUBSCRIBE,
            Self::Issues { .. } => product_method::ISSUE_UNSUBSCRIBE,
        }
    }
}

/// Everything a change can come from, registered before the first read.
/// A source a target does not follow is `None`, and never wakes it.
pub(super) struct Sources {
    records: Option<CommittedChangeWatch>,
    /// The owner's catalogue and, for a person's own list, each catalogue
    /// of a group in their closure, read again after every wake.
    catalogue: Vec<CatalogueChangeWatch>,
    /// Whose catalogues `catalogue` watches, in the same order.
    catalogue_owners: Vec<Owner>,
    live: Option<watch::Receiver<u64>>,
    /// The agent catalog's stored choices (native hooks, launch sources):
    /// a wake after each change of either.
    hooks: Vec<watch::Receiver<u64>>,
    runtimes: Option<watch::Receiver<()>>,
    catalog: Option<watch::Receiver<nessa_types::agents::runtimes::SnapshotId>>,
    /// A granted chat was added or withdrawn from a peer cache.
    shared_chats: Option<watch::Receiver<u64>>,
}

pub(super) enum Wake {
    Changed,
    /// The owner's catalogue changed: a row the list frame left out may
    /// have changed too (row L5).
    Catalogue,
    /// A peer cache changed. An open view reads again. An incomplete list
    /// counts it even when the local catalogue head did not move: a granted
    /// chat is not a catalogue revision.
    Shared,
    Closed,
}

/// Which of the notices [`Sources::drain`] took change an incomplete list's key.
#[derive(Default)]
struct Drained {
    catalogue: bool,
    shared: bool,
}

impl Sources {
    /// A list's catalogue watches again, for the owners the person reaches
    /// now: a group they joined since is watched from here on, and one they
    /// left is not. Unchanged owners keep their watches.
    pub(super) fn rewatch(
        &mut self,
        state: &ProductRouteState,
        service: Option<&ConversationService>,
        session: &AuthenticatedSession,
        target: &Target,
        scope: Option<&read_access::CatalogueReader>,
    ) -> Result<(), String> {
        if !matches!(target, Target::List { .. }) {
            return Ok(());
        }
        let fresh = Self::register(state, service, session, target, scope)?;
        if fresh.catalogue_owners != self.catalogue_owners {
            self.catalogue = fresh.catalogue;
            self.catalogue_owners = fresh.catalogue_owners;
        }
        Ok(())
    }

    pub(super) fn register(
        state: &ProductRouteState,
        service: Option<&ConversationService>,
        session: &AuthenticatedSession,
        target: &Target,
        scope: Option<&read_access::CatalogueReader>,
    ) -> Result<Self, String> {
        let unavailable = || code_of(&ConversationError::Unavailable);
        let records = || state.reads.record_watches.as_ref().ok_or_else(unavailable);
        let closed = |ChangeWatchError::Closed| unavailable();
        Ok(match target {
            Target::Events { conversation, .. } => Self {
                records: Some(records()?.watch(conversation).map_err(closed)?),
                catalogue: Vec::new(),
                catalogue_owners: Vec::new(),
                live: None,
                hooks: Vec::new(),
                runtimes: None,
                catalog: None,
                shared_chats: None,
            },
            Target::View { conversation, .. } => Self {
                records: Some(records()?.watch(conversation).map_err(closed)?),
                catalogue: Vec::new(),
                catalogue_owners: Vec::new(),
                // A view also shows what is live and not a record.
                live: Some(
                    service
                        .ok_or_else(not_configured)?
                        .live_changes(conversation),
                ),
                hooks: Vec::new(),
                runtimes: None,
                catalog: None,
                // A retained transcript moves in the peer cache, not in the
                // local records this view also watches.
                shared_chats: state
                    .linking
                    .peers
                    .as_ref()
                    .map(|peers| peers.shared_chat_changes()),
            },
            Target::List { .. } => {
                let owner = caller(session, String::new());
                let watches = state
                    .reads
                    .catalogue_watches
                    .as_ref()
                    .ok_or_else(unavailable)?;
                let first = Owner::person(
                    owner.organization_id.clone(),
                    scope
                        .map_or(&owner.principal_id, |scope| &scope.owner)
                        .clone(),
                );
                let reaches_groups = scope.is_none_or(|scope| {
                    matches!(
                        scope.reader,
                        crate::conversation::application::Reader::Owner
                    )
                });
                let owners = match service {
                    Some(service) if reaches_groups => service
                        .reached_catalogues(&owner, first)
                        .map_err(|error| code_of(&error))?,
                    _ => vec![first],
                };
                let catalogue = owners.iter().map(|owner| watches.watch(owner)).collect();
                Self {
                    catalogue_owners: owners,
                    // A list row's `running` follows a turn's commits, which
                    // change no summary (row L2).
                    records: Some(records()?.watch_any().map_err(closed)?),
                    catalogue,
                    live: None,
                    hooks: Vec::new(),
                    runtimes: None,
                    catalog: None,
                    shared_chats: state
                        .linking
                        .peers
                        .as_ref()
                        .map(|peers| peers.shared_chat_changes()),
                }
            }
            Target::Agents => Self {
                records: None,
                catalogue: Vec::new(),
                catalogue_owners: Vec::new(),
                live: None,
                hooks: state.agent_choice_changes(),
                runtimes: Some(state.runtime_status_changes()),
                catalog: Some(state.agents.gateway_catalog.changes()),
                shared_chats: None,
            },
            Target::Grants { .. } | Target::Issues { .. } => Self {
                records: None,
                catalogue: Vec::new(),
                catalogue_owners: Vec::new(),
                live: None,
                hooks: Vec::new(),
                runtimes: None,
                catalog: None,
                shared_chats: None,
            },
        })
    }

    /// Takes every notice already waiting without waiting for another, and
    /// says whether one of them was the catalogue's or a peer cache's.
    /// Called right before a list reads, so a commit that dirtied both the
    /// records and the catalogue is one read, not two (row L5). A notice
    /// after this is still waiting for the next `changed`; a closed source
    /// is said by it.
    async fn drain(&mut self) -> Drained {
        let mut drained = Drained::default();
        while let Ok(wake) = nessa_timer::clock::timeout(Duration::ZERO, self.changed()).await {
            match wake {
                Wake::Changed => {}
                Wake::Catalogue => drained.catalogue = true,
                Wake::Shared => drained.shared = true,
                Wake::Closed => break,
            }
        }
        drained
    }

    pub(super) async fn changed(&mut self) -> Wake {
        let records = async {
            match self.records.as_mut() {
                Some(records) => records.changed().await,
                None => std::future::pending().await,
            }
        };
        let catalogue = async {
            if self.catalogue.is_empty() {
                return std::future::pending().await;
            }
            let waits = self
                .catalogue
                .iter_mut()
                .map(|catalogue| Box::pin(catalogue.changed()));
            futures_util::future::select_all(waits).await.0
        };
        let live = async {
            match self.live.as_mut() {
                Some(live) => live.changed().await,
                None => std::future::pending().await,
            }
        };
        let hooks = async {
            if self.hooks.is_empty() {
                return std::future::pending().await;
            }
            let waits = self.hooks.iter_mut().map(|hooks| Box::pin(hooks.changed()));
            futures_util::future::select_all(waits).await.0
        };
        let runtimes = async {
            match self.runtimes.as_mut() {
                Some(runtimes) => runtimes.changed().await,
                None => std::future::pending().await,
            }
        };
        let catalog = async {
            match self.catalog.as_mut() {
                Some(catalog) => catalog.changed().await,
                None => std::future::pending().await,
            }
        };
        let shared_chats = async {
            match self.shared_chats.as_mut() {
                Some(shared) => shared.changed().await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            state = records => match state {
                ChangeWatchState::Dirty => Wake::Changed,
                ChangeWatchState::Closed => Wake::Closed,
            },
            state = catalogue => match state {
                CatalogueWatchState::Dirty => Wake::Catalogue,
                CatalogueWatchState::Closed | CatalogueWatchState::NotificationFailed => Wake::Closed,
            },
            changed = live => match changed {
                Ok(()) => Wake::Changed,
                Err(_) => Wake::Closed,
            },
            changed = hooks => match changed {
                Ok(()) => Wake::Changed,
                Err(_) => Wake::Closed,
            },
            changed = runtimes => match changed {
                Ok(()) => Wake::Changed,
                Err(_) => Wake::Closed,
            },
            changed = catalog => match changed {
                Ok(()) => Wake::Changed,
                Err(_) => Wake::Closed,
            },
            changed = shared_chats => match changed {
                Ok(()) => Wake::Shared,
                Err(_) => Wake::Closed,
            },
        }
    }
}

/// The one admission of a subscription batch: the session is still current,
/// the method's grant still holds under current policy, and the browser
/// session is still present. Asked before every read, so access lost between
/// two batches ends the subscription before the next (row S14). A view also
/// asks the read grant for its conversation here, and a list asks the current
/// catalogue policy here (`read_access`, rows G12 and G13), so a device's
/// subscribe that may not read takes no watch and a revoke ends the
/// subscription before its next read. The agent catalog asks only what
/// `agents.list` asks, its method's grant (row AC6).
pub(super) struct BatchAdmission {
    pub(super) session: AuthenticatedSession,
    list: Option<read_access::CatalogueReader>,
    granted: Option<GrantedConversationRead>,
}

pub(super) async fn authorize_batch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    target: &Target,
) -> Result<BatchAdmission, &'static str> {
    let current = admit_now(state, session, target.method()).await?;
    let (list, granted) = match target {
        Target::View { conversation, .. } | Target::Events { conversation, .. } => {
            let admitted = read_access::admit_conversation(state, &current, conversation).await?;
            (None, admitted)
        }
        Target::List { .. } => (Some(read_access::admit_list(state, &current).await?), None),
        Target::Agents | Target::Grants { .. } | Target::Issues { .. } => (None, None),
    };
    Ok(BatchAdmission {
        session: current,
        list,
        granted,
    })
}

/// One read's result: a view and where it was folded through, or a list.
enum Batch {
    View {
        /// Boxed: a view is far larger than a list's result.
        view: Box<ConversationView>,
        cursor: Cursor,
        /// The history's head as that read observed it.
        head: u64,
        /// How far the read itself got, which a read behind the view moves
        /// though `cursor` stays (`CommittedCursor::read_through`).
        read: Cursor,
        live_route: Option<PeerLiveRecordSelection>,
        granted: Option<Box<GrantedConversationRead>>,
        artifacts: Option<Vec<ArtifactIndexEntry>>,
    },
    List(Vec<ConversationListed>),
    /// The catalog as `agents.list` answers it.
    Agents(Value),
}

fn code_of(error: &ConversationError) -> String {
    error_code(error).as_str().to_owned()
}

/// What a subscription is refused when what it follows is not composed on
/// this gateway, as the one-shot read is refused.
fn not_configured() -> String {
    ConversationErrorCode::ConversationsNotConfigured
        .as_str()
        .to_owned()
}

/// How long to wait before reading again after `error` on attempt `attempt`
/// (from 0), or `None` to refuse the batch. Only a read refused for want of
/// a storage read slot is tried again, `TRANSIENT_RETRIES` times, the wait
/// doubling from `TRANSIENT_BACKOFF` up to `TRANSIENT_BACKOFF_CAP` (row S23).
fn retry_after(error: &ConversationError, attempt: u32) -> Option<Duration> {
    let transient = matches!(
        error,
        ConversationError::Storage(StorageError::ReadCapacity | StorageError::Busy)
    );
    backoff(transient, attempt)
}

/// The wait before attempt `attempt + 1` of something `transient`, or `None`.
pub(super) fn backoff(transient: bool, attempt: u32) -> Option<Duration> {
    if !transient || attempt >= TRANSIENT_RETRIES {
        return None;
    }
    Some((TRANSIENT_BACKOFF * 2u32.saturating_pow(attempt)).min(TRANSIENT_BACKOFF_CAP))
}

/// The subscription's first read, refused `unavailable` when it has not
/// finished by `read_by`, the passive read deadline of the subscribe request
/// (row S25): the reply waits on it, and leaves the rest of the request's
/// delivery budget for the reply's own write (row S31), as a record read does.
async fn by_reply<T>(
    read_by: Instant,
    read: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    timeout_at(read_by, read)
        .await
        .unwrap_or_else(|_| Err(code_of(&ConversationError::Unavailable)))
}

async fn read_batch(
    state: &ProductRouteState,
    service: Option<&ConversationService>,
    session: &AuthenticatedSession,
    target: &Target,
    request_id: &str,
    feed: &mut ListFeed,
) -> Result<Batch, String> {
    let mut attempt = 0;
    loop {
        // A batch is a request of the gateway's like any other: it holds its
        // capacity, then is admitted, then reads, as `dispatch` orders a
        // request. Admitted before waiting for capacity, a grant revoked
        // during the wait would let one read through (row S30).
        let permit = state.admission.requests().clone().acquire_owned().await;
        let admitted = match authorize_batch(state, session, target).await {
            Ok(current) => current,
            // A batch's admission that could not be verified now (the
            // receiver lookup, row G11) is retried as a read slot is, so one
            // transient miss does not end an owner's subscription.
            Err(code) => match backoff(
                code == ConversationErrorCode::TemporarilyUnavailable.as_str(),
                attempt,
            ) {
                Some(wait) => {
                    drop(permit);
                    attempt += 1;
                    clock::sleep(wait).await;
                    continue;
                }
                None => return Err(code.to_owned()),
            },
        };
        let read = match (target, service) {
            (Target::Events { .. } | Target::Grants { .. } | Target::Issues { .. }, _) => {
                return Err("invalid_request".to_owned())
            }
            (Target::Agents, _) => {
                // Read under the permit, as `agents.list` is: one change
                // wakes every follower at once.
                let catalog = state.agents_catalog_now();
                drop(permit);
                return catalog.map(Batch::Agents).ok_or_else(not_configured);
            }
            (_, None) => {
                drop(permit);
                return Err(not_configured());
            }
            (Target::View { conversation, .. }, Some(service)) => {
                tracing::debug!(%conversation, "subscription view projection requested");
                // A follower opens nothing (row S26).
                let read = read_view(
                    state,
                    service,
                    &admitted.session,
                    conversation,
                    request_id,
                    ReadOpening::LiveOnly,
                    admitted.granted.as_ref(),
                )
                .await;
                if let (true, Some(original)) = (read.is_ok(), admitted.granted.as_ref()) {
                    recheck_granted_view(state, session, target, original).await?;
                }
                let artifacts = match read {
                    Ok(_) => service.artifact_index(conversation).await.ok(),
                    Err(_) => None,
                };
                match read {
                    Ok(read) => read
                        .cursor
                        .map(|cursor| Batch::View {
                            view: Box::new(read.view),
                            head: cursor.observed_head,
                            read: Cursor {
                                incarnation: cursor.incarnation.clone(),
                                position: cursor.read_through,
                            },
                            cursor: cursor_of(cursor),
                            live_route: read.live_route,
                            granted: admitted.granted.map(Box::new),
                            artifacts,
                        })
                        .ok_or(ConversationError::Unavailable),
                    Err(error) => Err(error),
                }
            }
            (Target::List { archived }, Some(service)) => {
                let scope = admitted.list.as_ref().ok_or_else(not_configured)?;
                let pass = feed
                    .pass(
                        state,
                        service,
                        &admitted.session,
                        scope,
                        *archived,
                        request_id,
                    )
                    .await;
                trace_conversation_index(pass.as_ref().err());
                pass.map(Batch::List)
            }
        };
        drop(permit);
        match read {
            Ok(batch) => return Ok(batch),
            Err(error) => match retry_after(&error, attempt) {
                Some(wait) => {
                    attempt += 1;
                    clock::sleep(wait).await;
                }
                None => return Err(code_of(&error)),
            },
        }
    }
}

async fn recheck_granted_view(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    target: &Target,
    original: &GrantedConversationRead,
) -> Result<(), String> {
    let current = authorize_batch(state, session, target)
        .await
        .map_err(str::to_owned)?;
    if current
        .granted
        .as_ref()
        .is_some_and(|grant| original.same_grant(grant))
    {
        Ok(())
    } else {
        Err(code_of(&ConversationError::NotFound))
    }
}

fn cursor_of(cursor: CommittedCursor) -> Cursor {
    Cursor {
        incarnation: cursor.incarnation,
        position: cursor.position,
    }
}

/// Everything one subscription task needs, handed over when it is spawned.
pub(super) struct Run {
    pub state: ProductRouteState,
    /// `None` for the agent catalog, which reads no conversation.
    pub service: Option<Arc<ConversationService>>,
    pub session: AuthenticatedSession,
    pub id: String,
    pub request: String,
    pub target: Target,
    pub deliveries: Arc<SubscriptionDeliveries>,
    pub slot: Arc<OwnedSemaphorePermit>,
    /// The first read answers by here or the subscription is refused, so a
    /// first read that never returns cannot hold the request's slot past
    /// the passive read budget (row S25).
    pub read_by: Instant,
    /// The reply is written by here or the socket closes (row S31): within
    /// the passive delivery budget, which a client's call outlasts.
    pub reply_by: Instant,
    /// `grants.page` for a grant subscription. Other targets leave it `None`.
    pub pages: Option<tokio::sync::mpsc::Receiver<super::grants::GrantPage>>,
    /// `issue.page` for an issue feed. Other targets leave it `None`.
    pub issue_pages: Option<tokio::sync::mpsc::Receiver<super::issues::PageAsk>>,
    focus: Option<WindowFocus>,
}

impl Run {
    // One per thing a subscription task owns; a struct would only rename them.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        state: ProductRouteState,
        service: Option<Arc<ConversationService>>,
        session: AuthenticatedSession,
        id: String,
        request: String,
        target: Target,
        deliveries: Arc<SubscriptionDeliveries>,
        slot: Arc<OwnedSemaphorePermit>,
        received_at: Instant,
        pages: Option<tokio::sync::mpsc::Receiver<super::grants::GrantPage>>,
        issue_pages: Option<tokio::sync::mpsc::Receiver<super::issues::PageAsk>>,
        focus: Option<WindowFocus>,
    ) -> Self {
        Self {
            state,
            service,
            session,
            id,
            request,
            target,
            deliveries,
            slot,
            read_by: received_at + PASSIVE_READ_TIMEOUT,
            reply_by: received_at + RECORD_SEND_TIMEOUT,
            pages,
            issue_pages,
            focus,
        }
    }
}

/// What this subscription last had written, and the floor no frame goes behind.
struct Sent {
    deliveries: Arc<SubscriptionDeliveries>,
    id: String,
    floor: Option<Cursor>,
    last: Option<(Option<Cursor>, Value)>,
    /// How far the last read of a view got, sent or not: its own progress,
    /// not the view's cursor, which a read behind the view leaves where it
    /// was.
    read_through: Option<Cursor>,
    frames: u64,
    artifacts: Option<Vec<ArtifactIndexEntry>>,
}

impl Sent {
    /// Offer a frame and wait until it is written. False when it never will
    /// be: the subscription was ended as lagging (row S10), or the socket went.
    async fn offer(
        &mut self,
        name: &'static str,
        payload: Value,
        cursor: Option<Cursor>,
        key: Value,
    ) -> bool {
        let delivered = self.write(name, payload).await;
        if delivered {
            if let Some(cursor) = &cursor {
                self.floor = Some(cursor.clone());
            }
            self.last = Some((cursor, key));
        }
        delivered
    }

    async fn write(&mut self, name: &'static str, payload: Value) -> bool {
        let written = self.deliveries.offer(
            &self.id,
            Outgoing::Event { name, payload },
            Deadline::None,
            None,
        );
        tokio::pin!(written);
        let delivered = tokio::select! {
            result = &mut written => result.is_ok(),
            () = clock::sleep(DELIVERY_TIMEOUT) => {
                if self.deliveries.withdraw(&self.id) {
                    note_limit("socket.subscription_delivery_deadline");
                    self.end(ConversationSubscriptionEndReason::Lagging, None);
                    return false;
                }
                // Taken just now: the socket's write timeout bounds it.
                (&mut written).await.is_ok()
            }
        };
        delivered
    }

    async fn announce(
        &mut self,
        conversation: &str,
        artifacts: Option<Vec<ArtifactIndexEntry>>,
    ) -> bool {
        let Some(now) = artifacts else {
            return true;
        };
        let before = self.artifacts.replace(now.clone());
        let Some(before) = before else {
            return true;
        };
        for changed in artifact_changes(conversation, &before, &now) {
            let payload = serde_json::to_value(changed).expect("generated payload serializes");
            if !self.write(product_event::ARTIFACT_CHANGED, payload).await {
                return false;
            }
        }
        true
    }

    /// The subscription's one terminal frame. Written by its deadline or the
    /// socket closes.
    fn end(&self, reason: ConversationSubscriptionEndReason, code: Option<String>) {
        let payload = serde_json::to_value(ConversationSubscriptionEnded {
            subscription_id: self.id.clone(),
            reason,
            code,
            last_delivered: self.floor.as_ref().map(Cursor::wire),
            last_event_cursor: None,
        })
        .expect("generated payload serializes");
        drop(self.deliveries.offer(
            &self.id,
            Outgoing::Event {
                name: product_event::CONVERSATION_SUBSCRIPTION_ENDED,
                payload,
            },
            Deadline::Last(clock::now() + DELIVERY_TIMEOUT),
            None,
        ));
    }

    /// Send `batch` if the client would see something new. Returns whether
    /// the subscription goes on, and whether the transcript is still being
    /// replayed.
    async fn deliver(&mut self, batch: Batch) -> Option<bool> {
        if let Batch::List(frames) = batch {
            for frame in frames {
                self.frames += 1;
                let payload = serde_json::to_value(frame).expect("generated payload serializes");
                self.deliver_frame(Frame {
                    name: product_event::CONVERSATION_LISTED,
                    payload,
                    cursor: None,
                    key: Value::from(self.frames),
                    more: false,
                })
                .await?;
            }
            return Some(false);
        }
        let announced = match &batch {
            Batch::View {
                view, artifacts, ..
            } => Some((view.conversation_id.clone(), artifacts.clone())),
            Batch::List(_) | Batch::Agents(_) => None,
        };
        let more = match self.frame(batch) {
            Framed::Behind { more } => return Some(more),
            Framed::Frame(frame) => self.deliver_frame(frame).await,
        }?;
        if let Some((conversation, artifacts)) = announced {
            if !self.announce(&conversation, artifacts).await {
                return None;
            }
        }
        Some(more)
    }

    fn frame(&mut self, batch: Batch) -> Framed {
        match batch {
            Batch::View {
                view, cursor, read, ..
            } => {
                let more = self.reads_on(view.transcript_state == "stale", read);
                // Never a frame behind what the client has (row S5).
                if self
                    .floor
                    .as_ref()
                    .is_some_and(|floor| cursor.behind(floor))
                {
                    return Framed::Behind { more };
                }
                tracing::debug!(
                    conversation = view.conversation_id,
                    subscription = self.id,
                    position = cursor.position,
                    "subscription view payload encoded"
                );
                let payload = serde_json::to_value(ConversationViewed {
                    subscription_id: self.id.clone(),
                    cursor: cursor.wire(),
                    view: *view,
                })
                .expect("generated payload serializes");
                let key = view_key(&payload["view"]);
                if tracing::enabled!(
                    target: "nessa_gateway::product::subscription::fingerprint",
                    tracing::Level::TRACE
                ) {
                    let exact = Sha256::digest(
                        serde_json::to_vec(&payload["view"]).expect("view payload serializes"),
                    );
                    let stable =
                        Sha256::digest(serde_json::to_vec(&key).expect("view key serializes"));
                    tracing::trace!(
                        target: "nessa_gateway::product::subscription::fingerprint",
                        conversation = payload["view"]["conversationId"].as_str().unwrap_or_default(),
                        incarnation = %cursor.incarnation,
                        position = cursor.position,
                        subscription = self.id,
                        exact = %format_args!("{exact:x}"),
                        stable = %format_args!("{stable:x}"),
                        "subscription view payload fingerprint"
                    );
                }
                Framed::Frame(Frame {
                    name: product_event::CONVERSATION_VIEW,
                    payload,
                    cursor: Some(cursor),
                    key,
                    more,
                })
            }
            Batch::List(_) => unreachable!("a list is delivered frame by frame"),
            Batch::Agents(catalog) => {
                // `AgentsListed`, whose catalog is the value `agents.list`
                // answers; built from that value rather than parsed back
                // into the generated type, and held to the schema by
                // `an_agent_catalog_frame_is_the_generated_shape`.
                let payload = serde_json::json!({
                    "subscriptionId": self.id,
                    "catalog": catalog,
                });
                Framed::Frame(Frame {
                    name: product_event::AGENTS_LISTED,
                    payload,
                    cursor: None,
                    // The same catalog read again sends nothing (row AC2).
                    key: catalog,
                    more: false,
                })
            }
        }
    }

    /// Whether to read again at once. A bounded read stopped short of the
    /// head it saw, and a read behind the view (its receiver started over)
    /// left it stale: read on while each read gets further. One that got
    /// nowhere waits for a wake, so a head that cannot be reached now is not
    /// read in a loop. Progress is the read's own: a read behind the view
    /// moves it though the view's cursor does not.
    fn reads_on(&mut self, stale: bool, read: Cursor) -> bool {
        let further = self.read_through.as_ref() != Some(&read);
        self.read_through = Some(read);
        stale && further
    }

    async fn deliver_frame(&mut self, frame: Frame) -> Option<bool> {
        let Frame {
            name,
            payload,
            cursor,
            key,
            more,
        } = frame;
        if self
            .last
            .as_ref()
            .is_some_and(|(last_cursor, last_key)| *last_cursor == cursor && *last_key == key)
        {
            // Nothing the client would see changed (row S9).
            return Some(more);
        }
        if !fits(&payload) {
            self.end(ConversationSubscriptionEndReason::TooLarge, None);
            return None;
        }
        self.offer(name, payload, cursor, key).await.then_some(more)
    }
}

fn artifact_changes(
    conversation: &str,
    before: &[ArtifactIndexEntry],
    now: &[ArtifactIndexEntry],
) -> Vec<ArtifactChanged> {
    let earlier: HashMap<_, _> = before.iter().map(|entry| (entry.artifact, entry)).collect();
    let current: HashMap<_, _> = now.iter().map(|entry| (entry.artifact, entry)).collect();
    let changed = now.iter().filter_map(|entry| {
        let kind = match earlier.get(&entry.artifact) {
            None => ArtifactChangeKind::Version,
            Some(was) if entry.version > was.version => ArtifactChangeKind::Version,
            Some(was) if entry.change > was.change => ArtifactChangeKind::Comments,
            Some(_) => return None,
        };
        Some(ArtifactChanged {
            conversation_id: conversation.to_owned(),
            artifact_id: entry.artifact.to_string(),
            kind,
            version: Some(u64::from(entry.version)),
            change: entry.change,
        })
    });
    let gone = before
        .iter()
        .filter(|entry| !current.contains_key(&entry.artifact))
        .map(|entry| ArtifactChanged {
            conversation_id: conversation.to_owned(),
            artifact_id: entry.artifact.to_string(),
            kind: ArtifactChangeKind::Unpublished,
            version: None,
            change: artifact_removal_change(entry.change),
        });
    changed.chain(gone).collect()
}

/// One read made into a frame, or a read behind what the client has.
enum Framed {
    Behind { more: bool },
    Frame(Frame),
}

struct Frame {
    /// The event it is sent as.
    name: &'static str,
    payload: Value,
    cursor: Option<Cursor>,
    // What the client would see: the view or the list, without the
    // subscription id, compared with the last frame written.
    key: Value,
    more: bool,
}

/// What a client would see of a view: all of it but its revision, which a
/// fresh projection numbers anew though nothing in it changed (a
/// conversation read with no agent, row S26), and the gateway's time it was
/// stamped with, which moves on every read; so an equal view is not sent
/// again (row S9).
fn view_key(view: &Value) -> Value {
    let mut key = view.clone();
    if let Some(fields) = key.as_object_mut() {
        fields.remove("revision");
        fields.remove("serverNowMs");
    }
    key
}

/// Whether an event with `payload` fits the socket's frame bound.
fn fits(payload: &Value) -> bool {
    serde_json::to_string(payload)
        .map(|text| text.len() + envelope_bytes() <= MAX_PAYLOAD_BYTES as usize)
        .unwrap_or(false)
}

/// Run one subscription until it ends or its connection lets it go.
pub(super) async fn run(mut run: Run) {
    if matches!(run.target, Target::Events { .. }) {
        return super::events::run(run).await;
    }
    if matches!(run.target, Target::Grants { .. }) {
        return super::grants::run(run).await;
    }
    if matches!(run.target, Target::Issues { .. }) {
        let Some(pages) = run.issue_pages.take() else {
            return;
        };
        return super::issues::run(run, pages).await;
    }
    let live = match (&run.target, run.focus.take(), &run.state.linking.peers) {
        (Target::View { conversation, .. }, Some(focus), Some(peers))
            if peers.live_records_enabled() =>
        {
            Some((conversation.clone(), focus, peers.clone()))
        }
        _ => None,
    };
    let Some((conversation, focus, peers)) = live else {
        return stream(run, None).await;
    };
    let (routes, mut route) = watch::channel(None);
    tokio::join!(stream(run, Some(routes)), async {
        if route.wait_for(Option::is_some).await.is_err() {
            return;
        }
        follow_visible_route(
            conversation,
            focus,
            route,
            peers.live_record_changes(),
            |selection| peers.hold_live_record(selection),
        )
        .await;
    });
}

async fn stream(run: Run, routes: Option<watch::Sender<Option<PeerLiveRecordSelection>>>) {
    let Run {
        state,
        service,
        session,
        id,
        request,
        target,
        deliveries,
        slot,
        read_by,
        reply_by,
        pages: _,
        issue_pages: _,
        focus: _,
    } = run;
    let refuse = |code: &str, slot: Arc<OwnedSemaphorePermit>| {
        drop(deliveries.offer(
            &id,
            Outgoing::Reply(failure(&request, code)),
            Deadline::Last(clock::now() + DELIVERY_TIMEOUT),
            Some(slot),
        ));
    };
    // Admitted before anything is registered: a session that may not follow
    // registers no watch (row S29).
    let initial_scope = match authorize_batch(&state, &session, &target).await {
        Ok(admitted) => admitted.list,
        Err(code) => return refuse(code, slot),
    };
    let mut sources = match Sources::register(
        &state,
        service.as_deref(),
        &session,
        &target,
        initial_scope.as_ref(),
    ) {
        Ok(sources) => sources,
        Err(code) => return refuse(&code, slot),
    };
    drop(initial_scope);
    let after = match &target {
        Target::View { after, .. } => after.clone(),
        Target::List { .. }
        | Target::Agents
        | Target::Events { .. }
        | Target::Grants { .. }
        | Target::Issues { .. } => None,
    };
    let mut sent = Sent {
        deliveries: deliveries.clone(),
        id: id.clone(),
        floor: after.clone(),
        last: None,
        read_through: None,
        frames: 0,
        artifacts: None,
    };
    let mut feed = ListFeed::new(id.clone());
    let mut reply = Some(slot);
    loop {
        let batch = if reply.is_some() {
            by_reply(
                read_by,
                read_batch(
                    &state,
                    service.as_deref(),
                    &session,
                    &target,
                    &request,
                    &mut feed,
                ),
            )
            .await
        } else {
            read_batch(
                &state,
                service.as_deref(),
                &session,
                &target,
                &request,
                &mut feed,
            )
            .await
        };
        let batch = match (batch, reply.take()) {
            (Ok(batch), None) => batch,
            (Ok(batch), Some(slot)) => {
                // A client ahead of the history the store holds (row S3).
                if let (Batch::View { cursor, head, .. }, Some(after)) = (&batch, &after) {
                    if after.incarnation == cursor.incarnation && after.position > *head {
                        return refuse(
                            ConversationSubscriptionErrorCode::CursorAhead.as_str(),
                            slot,
                        );
                    }
                }
                let answer = success(
                    &request,
                    &ConversationSubscribeResult {
                        subscription_id: id.clone(),
                    },
                );
                // The reply is this subscription's first frame, so it is
                // written before any event of it (row S1). It is owed by
                // the request's reply deadline: one written later than the
                // client waits would leave it a live subscription it cannot
                // name, so missing it closes the socket (row S31).
                if deliveries
                    .offer(
                        &id,
                        Outgoing::Reply(answer),
                        Deadline::Reply(reply_by),
                        Some(slot),
                    )
                    .await
                    .is_err()
                {
                    return;
                }
                if let Batch::View {
                    granted: Some(original),
                    ..
                } = &batch
                {
                    let _permit = state.admission.requests().clone().acquire_owned().await;
                    if let Err(code) =
                        recheck_granted_view(&state, &session, &target, original).await
                    {
                        sent.end(ConversationSubscriptionEndReason::Refused, Some(code));
                        return;
                    }
                }
                batch
            }
            (Err(code), Some(slot)) => return refuse(&code, slot),
            (Err(code), None) => {
                sent.end(ConversationSubscriptionEndReason::Refused, Some(code));
                return;
            }
        };
        let route = routes.as_ref().and_then(|_| match &batch {
            Batch::View { live_route, .. } => live_route.clone(),
            _ => None,
        });
        let Some(more) = sent.deliver(batch).await else {
            return;
        };
        if let Some(routes) = &routes {
            routes.send_if_modified(|current| {
                if *current == route {
                    return false;
                }
                *current = route;
                true
            });
        }
        if more {
            // Still replaying a long history: the next bounded read now.
            continue;
        }
        let wake = if feed.shared_owed() {
            tokio::select! {
                wake = sources.changed() => wake,
                () = clock::sleep(SHARED_RETRY) => Wake::Shared,
            }
        } else {
            sources.changed().await
        };
        if let Target::View { conversation, .. } = &target {
            let cause = match &wake {
                Wake::Changed => "conversation",
                Wake::Catalogue => "catalogue",
                Wake::Shared => "membership",
                Wake::Closed => "closed",
            };
            tracing::debug!(%conversation, subscription = id, cause, "subscription view woke");
        }
        match wake {
            Wake::Changed => {}
            Wake::Catalogue => {}
            Wake::Shared => feed.shared_moved(),
            Wake::Closed => {
                sent.end(ConversationSubscriptionEndReason::SourceClosed, None);
                return;
            }
        }
        if matches!(target, Target::List { .. }) {
            clock::sleep(LIST_REREAD_FLOOR).await;
            let drained = sources.drain().await;
            if drained.shared {
                feed.shared_moved();
            }
            if let Ok(admitted) = authorize_batch(&state, &session, &target).await {
                if let Err(code) = sources.rewatch(
                    &state,
                    service.as_deref(),
                    &session,
                    &target,
                    admitted.list.as_ref(),
                ) {
                    sent.end(ConversationSubscriptionEndReason::Refused, Some(code));
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::event_sequence::EventSequence;

    #[test]
    fn two_boards_with_one_project_filter_are_two_subscriptions() {
        let board = |owner: Option<(&str, &str)>| Target::Issues {
            project: None,
            after: None,
            owner: owner.map(|(kind, id)| (kind.to_owned(), id.to_owned())),
        };
        assert!(!board(None).same(&board(Some(("group", "g1")))));
        assert!(!board(Some(("group", "g1"))).same(&board(Some(("group", "g2")))));
        assert!(board(Some(("group", "g1"))).same(&board(Some(("group", "g1")))));
    }

    /// Row L3.
    fn sent(deliveries: &Arc<SubscriptionDeliveries>) -> Sent {
        Sent {
            deliveries: deliveries.clone(),
            id: "1".into(),
            floor: None,
            last: None,
            read_through: None,
            frames: 0,
            artifacts: None,
        }
    }

    fn entry(byte: u8, version: u32, change: u64) -> ArtifactIndexEntry {
        ArtifactIndexEntry {
            artifact: nessa_sdk::application::agent_execution::sessions::ArtifactId::from_bytes(
                [byte; 16],
            ),
            version,
            change,
        }
    }

    fn announced(changes: Vec<ArtifactChanged>) -> Vec<(String, &'static str, Option<u64>, u64)> {
        changes
            .into_iter()
            .map(|changed| {
                (
                    changed.artifact_id,
                    changed.kind.as_str(),
                    changed.version,
                    changed.change,
                )
            })
            .collect()
    }

    #[test]
    fn a_new_version_a_comment_change_and_a_removal_are_each_announced_once() {
        let id = |byte: u8| entry(byte, 1, 1).artifact.to_string();
        let before = [
            entry(1, 1, 1),
            entry(2, 2, 2),
            entry(3, 1, 1),
            entry(4, 3, 5),
        ];
        let now = [
            entry(1, 2, 2),
            entry(2, 2, 4),
            entry(3, 1, 1),
            entry(5, 1, 1),
        ];
        assert_eq!(
            announced(artifact_changes("chat", &before, &now)),
            [
                (id(1), "version", Some(2), 2),
                (id(2), "comments", Some(2), 4),
                (id(5), "version", Some(1), 1),
                (id(4), "unpublished", None, 6),
            ]
        );
        assert!(artifact_changes("chat", &now, &now).is_empty());
    }

    #[tokio::test]
    async fn the_first_index_is_the_baseline_and_only_later_ones_announce() {
        let deliveries = Arc::new(SubscriptionDeliveries::new(Arc::new(
            EventSequence::default(),
        )));
        let mut sent = sent(&deliveries);
        assert!(sent.announce("chat", Some(vec![entry(1, 1, 1)])).await);
        assert!(sent.announce("chat", None).await);
        assert_eq!(sent.artifacts, Some(vec![entry(1, 1, 1)]));
    }

    /// A view read while its committed reader starts over from the
    /// beginning stays where it was, stale, while each read gets further:
    /// it is read on until a read reaches it, and not past a read that got
    /// nowhere (`a_read_behind_the_view_that_saw_a_newer_head_marks_it_stale`).
    #[test]
    fn a_stale_view_is_read_on_while_its_reads_get_further() {
        let deliveries = Arc::new(SubscriptionDeliveries::new(Arc::new(
            EventSequence::default(),
        )));
        let mut sent = sent(&deliveries);
        let at = |position| Cursor {
            incarnation: "i".into(),
            position,
        };
        assert!(!sent.reads_on(false, at(1100)), "a complete view waits");
        // The view's cursor stays at 1100 through each of these.
        assert!(
            sent.reads_on(true, at(256)),
            "behind the view, and got further"
        );
        assert!(sent.reads_on(true, at(512)));
        assert!(
            !sent.reads_on(true, at(512)),
            "a read that got nowhere waits"
        );
        assert!(!sent.reads_on(false, at(1108)), "caught up");
    }

    fn ended(deliveries: &SubscriptionDeliveries) -> Value {
        let frame = deliveries.take().expect("a terminal frame");
        assert!(frame.deadline.last());
        let OutgoingMessage::Event(event) = frame.message else {
            panic!("an event")
        };
        assert_eq!(event.event, product_event::CONVERSATION_SUBSCRIPTION_ENDED);
        event.payload
    }

    /// Row S22.
    #[tokio::test]
    async fn an_oversized_view_ends_the_subscription_as_too_large() {
        let deliveries = Arc::new(SubscriptionDeliveries::new(Arc::new(
            EventSequence::default(),
        )));
        assert!(deliveries.reserve("1"));
        let mut sent = sent(&deliveries);
        let view = Value::from("x".repeat(MAX_PAYLOAD_BYTES as usize));
        let frame = Frame {
            name: product_event::CONVERSATION_VIEW,
            payload: serde_json::json!({ "subscriptionId": "1", "view": view.clone() }),
            cursor: Some(Cursor {
                incarnation: "i".into(),
                position: 1,
            }),
            key: view,
            more: false,
        };
        assert_eq!(sent.deliver_frame(frame).await, None);
        assert_eq!(ended(&deliveries)["reason"], "too_large");
    }

    /// Row S22 at the boundary: the largest payload `fits` admits, framed
    /// with the largest sequence, is within the bound the writer checks.
    #[test]
    fn the_largest_payload_that_fits_is_within_the_writers_frame_bound() {
        let room = MAX_PAYLOAD_BYTES as usize - envelope_bytes() - "\"\"".len();
        let largest = Value::from("x".repeat(room));
        assert!(fits(&largest));
        assert!(!fits(&Value::from("x".repeat(room + 1))));
        for name in [
            product_event::CONVERSATION_VIEW,
            product_event::CONVERSATION_LISTED,
            product_event::AGENTS_LISTED,
        ] {
            let frame = EventFrame::push(name, &largest, u64::MAX, u64::MAX).unwrap();
            let text = OutgoingMessage::Event(frame).to_wire_text().unwrap();
            assert!(text.len() <= MAX_PAYLOAD_BYTES as usize, "{name}");
        }
    }

    /// Row S10 at the delivery level: an offer nobody takes is withdrawn
    /// and the subscription ends lagging with its last written cursor.
    #[tokio::test(start_paused = true)]
    async fn an_untaken_frame_ends_lagging_with_the_last_written_cursor() {
        let deliveries = Arc::new(SubscriptionDeliveries::new(Arc::new(
            EventSequence::default(),
        )));
        assert!(deliveries.reserve("1"));
        let mut sent = sent(&deliveries);
        sent.floor = Some(Cursor {
            incarnation: "i".into(),
            position: 7,
        });
        let offered = sent.offer(
            product_event::CONVERSATION_VIEW,
            Value::from(1),
            Some(Cursor {
                incarnation: "i".into(),
                position: 9,
            }),
            Value::from(1),
        );
        assert!(!offered.await, "nobody took it");
        let payload = ended(&deliveries);
        assert_eq!(payload["reason"], "lagging");
        assert_eq!(payload["lastDelivered"]["position"], "7");
    }

    /// Row S24: the writer took the frame and is still writing it when its
    /// delivery deadline passes. It is written, and nothing ends.
    #[tokio::test(start_paused = true)]
    async fn a_frame_taken_as_its_deadline_passes_is_written_and_ends_nothing() {
        let deliveries = Arc::new(SubscriptionDeliveries::new(Arc::new(
            EventSequence::default(),
        )));
        assert!(deliveries.reserve("1"));
        let mut sent = sent(&deliveries);
        {
            let offered = sent.offer(
                product_event::CONVERSATION_VIEW,
                Value::from(1),
                Some(Cursor {
                    incarnation: "i".into(),
                    position: 9,
                }),
                Value::from(1),
            );
            tokio::pin!(offered);
            assert!(nessa_timer::clock::timeout(Duration::ZERO, &mut offered)
                .await
                .is_err());
            let frame = deliveries.take().expect("the offer");
            tokio::time::advance(DELIVERY_TIMEOUT * 2).await;
            assert!(
                nessa_timer::clock::timeout(Duration::ZERO, &mut offered)
                    .await
                    .is_err(),
                "still waiting on the write it cannot withdraw"
            );
            frame.written.told();
            deliveries.sent("1", false);
            assert!(offered.await, "written");
        }
        assert!(deliveries.take().is_none(), "no lagging end offered");
        assert_eq!(sent.floor.map(|cursor| cursor.position), Some(9));
    }

    /// Row S25.
    #[tokio::test(start_paused = true)]
    async fn a_first_read_past_the_reply_deadline_is_refused_unavailable() {
        let reply_by = Instant::now() + Duration::from_secs(1);
        let read = by_reply::<()>(reply_by, std::future::pending());
        assert_eq!(read.await, Err(code_of(&ConversationError::Unavailable)),);
        let quick = by_reply(reply_by + Duration::from_secs(1), async { Ok(1) });
        assert_eq!(quick.await, Ok(1));
    }

    /// Row S9: two reads that differ only in their revision, or in the
    /// gateway's time each was stamped with, are the same view to the client.
    #[test]
    fn views_that_differ_only_in_revision_have_one_key() {
        let first = serde_json::json!({"revision": "a:1", "serverNowMs": 1_000, "messages": [1]});
        let renumbered =
            serde_json::json!({"revision": "b:1", "serverNowMs": 1_000, "messages": [1]});
        let later = serde_json::json!({"revision": "a:1", "serverNowMs": 9_000, "messages": [1]});
        let changed = serde_json::json!({"revision": "a:1", "serverNowMs": 1_000, "messages": [2]});
        assert_eq!(view_key(&first), view_key(&renumbered));
        assert_eq!(view_key(&first), view_key(&later));
        assert_ne!(view_key(&first), view_key(&changed));
    }

    /// Row S23.
    #[test]
    fn a_read_without_a_storage_slot_is_tried_again_then_refused() {
        let busy = ConversationError::Storage(StorageError::Busy);
        let full = ConversationError::Storage(StorageError::ReadCapacity);
        assert_eq!(retry_after(&busy, 0), Some(TRANSIENT_BACKOFF));
        assert_eq!(retry_after(&full, 1), Some(TRANSIENT_BACKOFF * 2));
        assert_eq!(
            retry_after(&busy, TRANSIENT_RETRIES - 1),
            Some(TRANSIENT_BACKOFF_CAP)
        );
        assert_eq!(retry_after(&busy, TRANSIENT_RETRIES), None);
        assert_eq!(retry_after(&ConversationError::Unavailable, 0), None);
    }

    async fn waits(sources: &mut Sources) -> bool {
        nessa_timer::clock::timeout(Duration::ZERO, sources.changed())
            .await
            .is_err()
    }

    /// Row L5: notices that wait together are taken before a list reads, so
    /// a commit that dirtied two sources is one read; whether the catalogue
    /// was among them is said, and nothing taken is left to wake it again.
    #[tokio::test]
    async fn a_list_takes_every_waiting_notice_before_it_reads() {
        use crate::conversation::application::catalogue_watch::{
            CatalogueChangeSignal, CatalogueWatchRegistration,
        };
        struct Unregistered;
        impl CatalogueWatchRegistration for Unregistered {}
        let directory = tempfile::tempdir().unwrap();
        let changes = nessa_sdk::infrastructure::session_storage::RecordStorage::new(
            directory.path().join("records.sqlite"),
        )
        .unwrap();
        let signal = Arc::new(CatalogueChangeSignal::default());
        let (live, receiver) = watch::channel(0u64);
        let mut sources = Sources {
            records: Some(changes.watch_any_committed().unwrap()),
            catalogue_owners: Vec::new(),
            catalogue: vec![CatalogueChangeWatch::new(
                signal.clone(),
                Box::new(Unregistered),
            )],
            live: Some(receiver),
            hooks: Vec::new(),
            runtimes: None,
            catalog: None,
            shared_chats: None,
        };
        assert!(!sources.drain().await.catalogue, "nothing waiting");
        live.send(1).unwrap();
        signal.publish();
        let drained = sources.drain().await;
        assert!(drained.catalogue, "the catalogue's notice is said");
        assert!(!drained.shared, "a catalogue notice is not a peer cache");
        assert!(waits(&mut sources).await, "both taken");
        live.send(2).unwrap();
        assert!(
            !sources.drain().await.catalogue,
            "another source's alone is not the catalogue's"
        );
        assert!(waits(&mut sources).await);
        let (peer, shared) = watch::channel(0u64);
        sources.shared_chats = Some(shared);
        peer.send(1).unwrap();
        let drained = sources.drain().await;
        assert!(drained.shared, "a peer-cache notice is said");
        assert!(!drained.catalogue);
        assert!(waits(&mut sources).await);
        drop(changes);
    }

    /// Row S19 at the source level.
    #[tokio::test]
    async fn a_closed_source_ends_the_subscription() {
        let directory = tempfile::tempdir().unwrap();
        let changes = nessa_sdk::infrastructure::session_storage::RecordStorage::new(
            directory.path().join("records.sqlite"),
        )
        .unwrap();
        let records = changes.watch_any_committed().unwrap();
        let mut sources = Sources {
            catalogue_owners: Vec::new(),
            records: Some(records),
            catalogue: Vec::new(),
            live: None,
            hooks: Vec::new(),
            runtimes: None,
            catalog: None,
            shared_chats: None,
        };
        drop(changes);
        assert!(matches!(sources.changed().await, Wake::Closed));
    }
}
