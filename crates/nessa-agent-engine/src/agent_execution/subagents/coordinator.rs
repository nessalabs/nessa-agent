//! Supervises spawn, tree close, and recovery around [`OwnershipGraph`](nessa_agent_domain::agent_execution::subagents::OwnershipGraph).
//!
//! Snapshot publication projects audit-eligible graph state under the admission lock, then writes
//! that copy. A copy that lost the race to a newer acknowledged copy is not
//! written. The store still replaces one body; this fence is the coordinator's.
#![deny(missing_docs)]

use crate::agent_execution::agents::OwnedCleanupScope;
use std::{
    collections::{HashMap, HashSet},
    ops::Deref,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, Weak,
    },
    time::Duration,
};

use async_trait::async_trait;
use data_encoding::HEXLOWER;
use sha2::{Digest, Sha256};
use tokio::sync::{watch, Mutex as AsyncMutex, Notify};
use uuid::Uuid;

use super::{
    publication::{OwnershipPublication, PublicationTarget, PublicationToken, PublishedState},
    supervision::{effect, synchronous},
    BindResourcesFailure, BindResourcesRefusal, ChildFactory, ChildResources, LiveRoom,
    OwnershipAudit, OwnershipFailure, OwnershipStore, PortFailure, PrepareFailure, PrepareRequest,
};
use crate::agent_execution::{
    agents::{AgentError, OwnedLifetime},
    caller_wake::contain_caller_wake,
    permissions::ActionContext,
};
use nessa_agent_domain::agent_execution::{
    sessions::SessionId,
    subagents::{
        select_inherited_policy, AbsenceProof, AgentLifetimeId, ApprovalPolicy, CloseOperationId,
        DeliveryState, Dispatch, EvidenceFact, HostActor, Initiator, KnownMilestone, LifetimeCause,
        LifetimeState, OwnershipError, OwnershipEvidence, OwnershipGraph, PhysicalFact, PolicyRead,
        ReportId, SpawnAdmission, SpawnBinding, SpawnOrigin, SpawnProgress, SpawnRequestId,
        TaskDigest, MAX_READ_PAGE,
    },
};

/// Injected effects for one coordinator. The graph stays inside the coordinator.
pub struct OwnershipDependencies {
    /// Acknowledged ownership rows.
    pub store: Arc<dyn OwnershipStore>,
    /// Mandatory audit of ownership evidence.
    pub audit: Arc<dyn OwnershipAudit>,
    /// Prepare-only child factory. It must not dispatch work.
    pub factory: Arc<dyn ChildFactory>,
    /// Live child capacity. The domain enforces tree bounds separately.
    pub room: Arc<dyn LiveRoom>,
}

/// One spawn attempt. The request id is the retry key.
#[derive(Clone)]
pub struct SpawnCommand {
    /// Parent lifetime that must be open.
    pub parent: AgentLifetimeId,
    /// Stable request id. An identical binding returns the original child.
    pub request_id: SpawnRequestId,
    /// Delegated task. The store keeps its digest, not this text.
    pub task: String,
    /// Policy read taken by the host before this call.
    pub policy: PolicyRead,
    /// Whether the child binding can honor the selected policy.
    pub child_supports_policy: bool,
    /// Optional catalog model. A retry that changes it conflicts.
    pub model: Option<nessa_agent_domain::agent_execution::subagents::ModelChoice>,
    /// Verified origin. A retry that changes it conflicts.
    pub origin: SpawnOrigin,
}

/// Internal operation identity: preparation and task submission cannot share a retry.
#[derive(Clone)]
struct ChildCommand {
    command: SpawnCommand,
    session: Option<SessionId>,
}
impl Deref for ChildCommand {
    type Target = SpawnCommand;
    fn deref(&self) -> &Self::Target {
        &self.command
    }
}
impl ChildCommand {
    fn digest(&self) -> Result<TaskDigest, OwnershipError> {
        match &self.session {
            None => task_digest(&self.task),
            Some(session) => {
                let mut digest = Sha256::new();
                // Ordinary task preimages are UTF-8. This tag makes preparation
                // preimages disjoint without changing stored ordinary task digests.
                // `preparation_and_spawn_have_disjoint_bindings_for_crafted_utf8_tasks`.
                digest.update([0xff]);
                digest.update(b"nessa.child.preparation\0");
                digest.update((session.as_str().len() as u64).to_be_bytes());
                digest.update(session.as_str().as_bytes());
                digest.update(self.task.as_bytes());
                TaskDigest::new(HEXLOWER.encode(&digest.finalize()))
            }
        }
    }
}

/// Child identity and how far its spawn chart has moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnReceipt {
    /// Child lifetime.
    pub child: AgentLifetimeId,
    /// Child session.
    pub session: SessionId,
    /// Chart position after this call.
    pub progress: SpawnProgress,
    /// Policy copied at admission.
    pub policy: ApprovalPolicy,
}

/// Close one lifetime and the descendants sealed with it.
pub struct CloseCommand {
    /// Lifetime to seal. A repeat joins the first cause.
    pub lifetime: AgentLifetimeId,
    /// Cause recorded when this call is the first seal.
    pub cause: LifetimeCause,
    /// Initiator recorded when this call is the first seal.
    pub initiator: Initiator,
    /// When set, this lifetime's attachment is reported through [`OwnedLifetime::note_attachment`].
    pub external_attachment: bool,
    /// When set, return [`OwnershipFailure::Incomplete`] if the drain is still running.
    /// The drain keeps running.
    pub timeout: Option<Duration>,
}

/// Coordinates parent and child lifetimes for one ownership store.
#[derive(Clone)]
pub struct OwnershipCoordinator {
    inner: Arc<Shared>,
}

pub(super) struct Shared {
    pub(super) publication: Mutex<OwnershipPublication>,
    /// IDs with a physical owner or a handed-out gate permitting possible transfer.
    pub(super) bound: Mutex<HashSet<AgentLifetimeId>>,
    pub(super) absence_claimed: Mutex<HashSet<AgentLifetimeId>>,
    scope: Arc<Mutex<()>>,
    graph: Mutex<OwnershipGraph>,
    store: Arc<dyn OwnershipStore>,
    pub(super) audit: Arc<dyn OwnershipAudit>,
    factory: Arc<dyn ChildFactory>,
    room: Arc<dyn LiveRoom>,
    resources: Mutex<HashMap<AgentLifetimeId, Arc<dyn ChildResources>>>,
    seals: Mutex<HashMap<AgentLifetimeId, Arc<AtomicBool>>>,
    gates: Mutex<HashMap<AgentLifetimeId, Arc<LifetimeGate>>>,
    inflight: Mutex<HashSet<AgentLifetimeId>>,
    held: Mutex<HashSet<AgentLifetimeId>>,
    claimed: Mutex<HashSet<AgentLifetimeId>>,
    flights: Mutex<HashMap<SpawnRequestId, SpawnFlight>>,
    drains: Mutex<HashMap<AgentLifetimeId, DrainSlot>>,
    notify: Notify,
    /// Assigned when a snapshot is copied. A later assignment is a later graph.
    publication_revision: AtomicU64,
    /// Highest revision the store has acknowledged.
    published_revision: AtomicU64,
    /// One store write at a time, so a revision check and its write stay paired.
    write_order: AsyncMutex<()>,
    #[cfg(test)]
    publish_pause: Mutex<Option<Arc<PublishPause>>>,
    #[cfg(test)]
    drain_exclusion: AtomicBool,
    #[cfg(test)]
    absence_pause: Mutex<Option<Arc<PublishPause>>>,
}

type SpawnFlight = watch::Sender<Option<Result<SpawnReceipt, OwnershipFailure>>>;

struct DrainSlot {
    external: Arc<AtomicBool>,
    receiver: watch::Receiver<Option<Result<(), OwnershipFailure>>>,
}

#[cfg(test)]
struct PublishPause {
    entered: Notify,
    release: Notify,
}

/// Which capability owns whole-lifetime physical cleanup. Binding a resource
/// owner only relinquishes attachment authority; restored absence cannot grant it.
#[derive(Clone, Copy)]
pub(super) enum CleanupOwner {
    Attachment,
    Resources,
}

struct LifetimeGate {
    inner: Weak<Shared>,
    lifetime: AgentLifetimeId,
    scope: Arc<Mutex<()>>,
    sealed: Arc<AtomicBool>,
    attachment_only: AtomicBool,
}

struct InflightGuard {
    shared: Arc<Shared>,
    id: AgentLifetimeId,
}

impl Drop for InflightGuard {
    fn drop(&mut self) {
        self.shared
            .inflight
            .lock()
            .expect("inflight spawns")
            .remove(&self.id);
        self.shared.notify.notify_waiters();
    }
}

impl OwnershipCoordinator {
    /// Build a coordinator. It does not read the store until [`Self::resume`].
    pub fn new(dependencies: OwnershipDependencies) -> Self {
        Self {
            inner: Arc::new(Shared {
                scope: Arc::new(Mutex::new(())),
                graph: Mutex::new(OwnershipGraph::new()),
                publication: Mutex::new(OwnershipPublication::default()),
                bound: Mutex::new(HashSet::new()),
                absence_claimed: Mutex::new(HashSet::new()),
                store: dependencies.store,
                audit: dependencies.audit,
                factory: dependencies.factory,
                room: dependencies.room,
                resources: Mutex::new(HashMap::new()),
                seals: Mutex::new(HashMap::new()),
                gates: Mutex::new(HashMap::new()),
                inflight: Mutex::new(HashSet::new()),
                held: Mutex::new(HashSet::new()),
                claimed: Mutex::new(HashSet::new()),
                flights: Mutex::new(HashMap::new()),
                drains: Mutex::new(HashMap::new()),
                notify: Notify::new(),
                publication_revision: AtomicU64::new(0),
                published_revision: AtomicU64::new(0),
                write_order: AsyncMutex::new(()),
                #[cfg(test)]
                publish_pause: Mutex::new(None),
                #[cfg(test)]
                drain_exclusion: AtomicBool::new(false),
                #[cfg(test)]
                absence_pause: Mutex::new(None),
            }),
        }
    }

    #[cfg(test)]
    fn pause_next_snapshot_write(&self, pause: Arc<PublishPause>) {
        *self.inner.publish_pause.lock().expect("publish pause") = Some(pause);
    }

    #[cfg(test)]
    fn require_drain_exclusion(&self) {
        self.inner.drain_exclusion.store(true, Ordering::SeqCst);
    }

    /// Open a root lifetime. A session that already has an open or closing root is refused.
    /// Closing the previous root and calling this again mints a new lifetime.
    /// The owned admission task survives caller cancellation. Ownership transfers
    /// when this future returns `Ready(Ok(id))`; an unclaimed queued success seals
    /// and reconciles its root. Audit uncertainty or failed eligible publication
    /// retains the identity in a nonrunnable shape; definite preeligible audit
    /// rejection removes only that private root.
    ///
    /// # Errors
    /// Returns a domain refusal, audit rejection/uncertainty, or store failure.
    /// Use [`Self::active_root_for_session`] to find a retained active identity.
    pub async fn open_root(
        &self,
        session: SessionId,
        initiator: Initiator,
    ) -> Result<AgentLifetimeId, OwnershipFailure> {
        super::root::open(Arc::clone(&self.inner), session, initiator).await
    }

    /// Read an audit-eligible Open or Closing root for a session.
    /// Private admissions and Closed history are excluded. This supports explicit
    /// reconciliation after a failed opening; calling `open_root` still refuses
    /// an existing active root.
    pub fn active_root_for_session(&self, session: &SessionId) -> Option<AgentLifetimeId> {
        self.inner.with_graph(|graph| {
            let id = graph.root_lifetime_for_session(session)?;
            self.inner
                .publication
                .lock()
                .expect("ownership publication")
                .root_eligible(id)
                .then(|| id.clone())
        })
    }

    /// Read the active ownership lifetime for a session, including child sessions.
    /// Private admissions and Closed history are excluded. This read grants no
    /// attachment or submission authority; use [`Self::participation`] for a gate.
    pub fn active_lifetime_for_session(&self, session: &SessionId) -> Option<AgentLifetimeId> {
        self.inner.with_graph(|graph| {
            graph.snapshot().lifetimes.into_iter().find_map(|row| {
                (row.session_id == *session
                    && row.state != LifetimeState::Closed
                    && self
                        .inner
                        .publication
                        .lock()
                        .expect("ownership publication")
                        .lifetime_eligible(graph, &row.lifetime_id))
                .then_some(row.lifetime_id)
            })
        })
    }

    /// Read a retained child session identity, including closed history.
    /// This grants no admission authority. Hosts can distinguish an ordinary
    /// root opening from a session whose existing child ancestry is sealed.
    /// A closed reservation with validated absence never acquired that session.
    pub fn child_lifetime_for_session(&self, session: &SessionId) -> Option<AgentLifetimeId> {
        self.inner.with_graph(|graph| {
            graph
                .snapshot()
                .spawns
                .into_iter()
                .find(|row| {
                    row.child_session == *session
                        && !(graph.lifetime_state(&row.child_lifetime)
                            == Some(LifetimeState::Closed)
                            && graph.has_absence(&row.child_lifetime))
                })
                .map(|row| row.child_lifetime)
        })
    }

    /// Read the session at the top of `session`'s ownership tree: `session`
    /// itself when nothing owns it. A child keeps its ancestry after it closes,
    /// so the answer for a prepared child never changes. A closed reservation
    /// with validated absence has no ancestry. This grants no authority.
    /// `O(lifetimes + spawns)` for each level of the tree.
    pub fn root_session(&self, session: &SessionId) -> SessionId {
        let Some(mut lifetime) = self.child_lifetime_for_session(session) else {
            return session.clone();
        };
        let snapshot = self.inner.with_graph(|graph| graph.snapshot());
        for _ in 0..snapshot.spawns.len() {
            let Some(spawn) = snapshot
                .spawns
                .iter()
                .find(|row| row.child_lifetime == lifetime)
            else {
                break;
            };
            lifetime = spawn.binding.parent_lifetime.clone();
        }
        snapshot
            .lifetimes
            .into_iter()
            .find(|row| row.lifetime_id == lifetime)
            .map_or_else(|| session.clone(), |row| row.session_id)
    }

    /// Read the original spawn binding for a child lifetime, including retained
    /// history. Roots return `None`. This immutable correlation grants no
    /// preparation, attachment, cancellation or resource-cleanup authority.
    pub fn spawn_binding_for_lifetime(&self, lifetime: &AgentLifetimeId) -> Option<SpawnBinding> {
        self.inner.with_graph(|graph| {
            graph
                .snapshot()
                .spawns
                .into_iter()
                .find(|row| &row.child_lifetime == lifetime)
                .map(|row| row.binding)
        })
    }

    /// Whether this coordinator retains a cleanup adapter for the lifetime.
    /// This observes an existing transfer; it grants no attachment or cleanup
    /// authority and does not imply physical release.
    pub fn has_bound_resources(&self, lifetime: &AgentLifetimeId) -> bool {
        self.inner.with_graph(|_| {
            self.inner
                .resources
                .lock()
                .expect("child resources")
                .contains_key(lifetime)
        })
    }

    /// Reserve, prepare, and admit one child. Identical retries do not call the factory again.
    /// A caller that arrives while the attempt is running joins it. Dropping one waiter
    /// leaves the attempt running.
    ///
    /// The coordinator owns the admitted attempt, its retained cleanup resources,
    /// and its publication evidence. The installed Agent's shared lifetime gate
    /// owns attachment and submission admission.
    ///
    /// Stage-specific failure, capacity, and sealing semantics and their named
    /// enforcers are defined by the [ADR329 ordering table](https://github.com/nessalabs/nessa-agent/blob/main/docs/adr/todo/329-subagents.md#sdk-audit-eligibility-and-owned-root-delivery-628).
    pub async fn spawn(&self, command: SpawnCommand) -> Result<SpawnReceipt, OwnershipFailure> {
        self.start_child(ChildCommand {
            command,
            session: None,
        })
        .await
    }

    /// Prepare an owned child on the supplied session without submitting a turn.
    ///
    /// `command.task` is retained as a configuration/task-description fingerprint
    /// and passed to the factory; it is not sent to `InitialSubmit`. The session,
    /// preparation operation and description are part of retry identity. A Ready
    /// receipt records acknowledged preparation, not a fabricated task receipt.
    /// Caller cancellation leaves the admitted preparation supervised. Lifetime
    /// close still drains this child. The host owns later ordinary submissions.
    ///
    /// ```no_run
    /// # use nessa_agent_engine::agent_execution::subagents::{OwnershipCoordinator, OwnershipFailure, SpawnCommand};
    /// # use nessa_agent_domain::agent_execution::sessions::SessionId;
    /// # async fn prepare(coordinator: OwnershipCoordinator, command: SpawnCommand, session: SessionId) -> Result<(), OwnershipFailure> {
    /// let prepared = coordinator.prepare_child(command, session).await?;
    /// let child_session = prepared.session; // Use ordinary Agent APIs for later work.
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    /// Returns the same admission, audit, store, capacity and preparation failures
    /// as [`Self::spawn`]. A retry changing session or operation conflicts.
    pub async fn prepare_child(
        &self,
        command: SpawnCommand,
        session: SessionId,
    ) -> Result<SpawnReceipt, OwnershipFailure> {
        self.start_child(ChildCommand {
            command,
            session: Some(session),
        })
        .await
    }

    async fn start_child(&self, command: ChildCommand) -> Result<SpawnReceipt, OwnershipFailure> {
        if command.task.trim().is_empty() {
            return Err(OwnershipFailure::EmptyTask);
        }
        let (is_leader, mut watch) = self.inner.begin_flight(&command.request_id);
        if !is_leader {
            let watched = contain_caller_wake(
                format!("owned spawn {}", command.request_id.as_str()),
                await_watch(&mut watch),
            )
            .await;
            if let Some(Err(error)) = self.inner.lookup(&command) {
                return Err(error);
            }
            return watched;
        }
        if let Some(found) = self.inner.lookup(&command) {
            self.inner
                .publish_flight(&command.request_id, found.clone());
            return found;
        }
        let shared = Arc::clone(&self.inner);
        let request = command.request_id.clone();
        let waiter = format!("owned spawn {}", command.request_id.as_str());
        let command = command.clone();
        tokio::spawn(async move {
            let observed = effect(
                "spawn_worker",
                || shared.drive_spawn(command),
                |result| result,
            )
            .await;
            if observed.faulted && !matches!(&observed.output, Some(Err(_))) {
                let _ = effect(
                    "spawn_recovery",
                    || async {
                        let closing = shared.revoke_request(&request);
                        shared.persist_revocation(closing).await;
                        shared.mark_unconfirmed(&request).await;
                    },
                    |_| (),
                )
                .await;
            }
            let result = observed.result(OwnershipFailure::Startup(PortFailure::Uncertain));
            shared.publish_flight(&request, result);
        });
        contain_caller_wake(waiter, await_watch(&mut watch)).await
    }

    /// Seal `command.lifetime` and join descendant cleanup.
    /// A second call joins the drain that is still running, or retries targets
    /// whose physical release was not confirmed. Overlapping calls share that
    /// one drain; they do not close the same target twice.
    pub async fn end_lifetime(&self, command: CloseCommand) -> Result<(), OwnershipFailure> {
        contain_caller_wake(
            format!("owned close {}", command.lifetime.as_str()),
            self.end_owned_lifetime(command),
        )
        .await
    }

    async fn end_owned_lifetime(&self, command: CloseCommand) -> Result<(), OwnershipFailure> {
        let evidence = self.inner.seal_now(
            &command.lifetime,
            mint_close(),
            command.cause,
            command.initiator,
        )?;
        let generation = self
            .inner
            .start_close(
                command.lifetime.clone(),
                command.external_attachment,
                evidence,
            )
            .ok_or(OwnershipFailure::Incomplete)?;
        match command.timeout {
            Some(duration) => {
                match nessa_timer::clock::timeout(duration, wait_generation(generation)).await {
                    Ok(result) => result,
                    Err(_) => Err(OwnershipFailure::Incomplete),
                }
            }
            None => wait_generation(generation).await,
        }
    }

    /// Current minted target and session for lease-scoped SDK resource evidence.
    /// Returns no scope for an unknown or Closed lifetime, or refused graph.
    /// `lifetime` names the exact cleanup target, independently of close timing.
    pub fn cleanup_scope(&self, lifetime: &AgentLifetimeId) -> Option<OwnedCleanupScope> {
        self.inner
            .with_graph(|graph| cleanup_scope(graph, lifetime))
    }

    /// Transfer a cleanup owner for an admitted lifetime, such as the root.
    /// `resources` remains the caller's responsibility until this returns success.
    /// A successful transfer is retained for close even if later audit/storage fails.
    /// Binding and never-bound absence claims serialize under the admission scope.
    /// An existing owner is not replaced; Closing recovery may accept a vacant
    /// owner slot only before physical release or an absence claim.
    /// Restored evidence debt uses [`Self::restore_closing_resources`] instead.
    ///
    /// # Errors
    /// Returns [`BindResourcesFailure`] with the exact rejected owner for an
    /// unknown/private/Closed identity, refused history, active factory flight,
    /// occupied slot, or confirmed absence/release.
    pub fn bind_resources(
        &self,
        lifetime: AgentLifetimeId,
        resources: Arc<dyn ChildResources>,
    ) -> Result<(), BindResourcesFailure> {
        self.transfer_resources(lifetime, resources, false)
    }

    /// Restore the resource owner a Closing graph still requires for cleanup or
    /// its own unacknowledged evidence. This uses the existing resource slot;
    /// it does not admit attachment, replace a live owner, or reserve capacity.
    /// The graph's exact cleanup targets, including released resources with
    /// evidence debt, own eligibility. Ordinary [`Self::bind_resources`] still
    /// refuses every acknowledged physical release.
    ///
    /// # Errors
    /// Returns the exact rejected owner for ordinary transfer refusals or when
    /// the graph no longer requires that lifetime's resource owner.
    pub fn restore_closing_resources(
        &self,
        lifetime: AgentLifetimeId,
        resources: Arc<dyn ChildResources>,
    ) -> Result<(), BindResourcesFailure> {
        self.transfer_resources(lifetime, resources, true)
    }

    fn transfer_resources(
        &self,
        lifetime: AgentLifetimeId,
        resources: Arc<dyn ChildResources>,
        restoring: bool,
    ) -> Result<(), BindResourcesFailure> {
        let result = self.inner.with_graph(|graph| {
            let mut owned = self.inner.resources.lock().expect("child resources");
            let refusal = self
                .inner
                .transfer_refusal(graph, &lifetime, restoring)
                .or_else(|| {
                    owned
                        .contains_key(&lifetime)
                        .then_some(BindResourcesRefusal::AlreadyBound)
                });
            if let Some(reason) = refusal {
                return Err(BindResourcesFailure { reason, resources });
            }
            self.inner
                .bound
                .lock()
                .expect("bound lifetimes")
                .insert(lifetime.clone());
            self.inner
                .gates
                .lock()
                .expect("lifetime gates")
                .get(&lifetime)
                .expect("admitted lifetime gate")
                .attachment_only
                .store(false, Ordering::Release);
            owned.insert(lifetime, resources);
            Ok(())
        });
        if result.is_ok() {
            self.inner.notify.notify_waiters();
        }
        result
    }

    /// Hand out participation for an admitted lifetime, for installation on its Agent.
    /// Gate handoff records possible external resource transfer; it does not prove
    /// physical existence, but it prevents subsequent never-bound absence claims.
    /// Private admissions, Closed history, and confirmed absence/release return
    /// `None`, as do active child flights whose typed factory request owns the gate.
    /// Refused restored history retains its already-sealed inspection
    /// gate, which cannot authorize attachment. Already-held gates keep their seal for
    /// correlated attachment cleanup reporting after close.
    pub fn participation(&self, lifetime: &AgentLifetimeId) -> Option<Arc<dyn OwnedLifetime>> {
        self.inner.with_graph(|graph| {
            if graph.refusal().is_some() {
                let gate = self
                    .inner
                    .gates
                    .lock()
                    .expect("lifetime gates")
                    .get(lifetime)
                    .cloned()?;
                return gate
                    .sealed
                    .load(Ordering::Acquire)
                    .then_some(gate as Arc<dyn OwnedLifetime>);
            }
            if self
                .inner
                .transfer_refusal(graph, lifetime, false)
                .is_some()
            {
                return None;
            }
            let gate = self
                .inner
                .gates
                .lock()
                .expect("lifetime gates")
                .get(lifetime)
                .cloned()?;
            self.inner
                .bound
                .lock()
                .expect("possible transfers")
                .insert(lifetime.clone());
            Some(gate as Arc<dyn OwnedLifetime>)
        })
    }

    /// Reload the store. Reserved, prepared, and attached spawns become unconfirmed
    /// and are not sent to the factory. A closing root resumes its drain.
    ///
    /// Call during quiescent startup, before admitting work or binding restored resources.
    /// Retained children reserve live room until validated physical release; roots do not.
    /// Repeating a quiescent reload does not reserve the same child twice. Insufficient
    /// room returns `NoRoom` after acknowledged rollback, without installing the snapshot.
    /// A room-adapter panic returns `Startup(Uncertain)`; an unacknowledged reservation
    /// or release is never compensated by inventing an extra release.
    /// Refused history is installed sealed and cannot release existing reservations.
    pub async fn resume(&self) -> Result<(), OwnershipFailure> {
        Arc::clone(&self.inner).resume_from_store().await
    }

    /// Reject an original preparation proven never to have initialized resources.
    ///
    /// This is a host recovery assertion, not an inference from a restored
    /// reservation. During quiescent startup the host must hold the original
    /// initialization command's exclusion and verify its immutable binding and
    /// acknowledged pre-initialization stage. Missing metadata, an interrupted
    /// initializer, or an absent terminal receipt cannot establish this promise.
    /// The existing graph records preparation rejection/absence, seals only this
    /// child subtree, and retains its original close owner and audit obligations.
    /// No factory or provider effect is repeated or synthetically acknowledged.
    /// Repeating the same confirmed absence does not release capacity twice.
    ///
    /// # Errors
    /// Refuses an unrelated identity, later preparation milestone, refused
    /// history, live factory flight or bound cleanup owner. Audit/store failures
    /// retain cleanup evidence; physically absent capacity may already be free.
    /// An ancestor's existing close remains separately owned and is not joined.
    ///
    /// # Cancellation
    /// A sealed child's absence and first close remain retained. Retry recovery
    /// with the same verified original command; cancellation permits no factory replay.
    pub async fn reject_unstarted_preparation(
        &self,
        request: &SpawnRequestId,
        child: &AgentLifetimeId,
    ) -> Result<(), OwnershipFailure> {
        let (closing, owner, ended) = self.inner.with_graph(|graph| {
            let stale = || OwnershipFailure::Domain(OwnershipError::StaleOutcome);
            if graph.refusal().is_some()
                || graph.child_lifetime(request) != Some(child)
                || self
                    .inner
                    .inflight
                    .lock()
                    .expect("inflight spawns")
                    .contains(child)
                || self
                    .inner
                    .resources
                    .lock()
                    .expect("child resources")
                    .contains_key(child)
            {
                return Err(stale());
            }
            let progress = graph.spawn_progress(request).ok_or_else(stale)?;
            let absent = graph.has_absence(child);
            if !matches!(
                progress,
                SpawnProgress::Unconfirmed {
                    known: KnownMilestone::Reserved
                }
            ) && !(absent && progress.known() == KnownMilestone::Reserved)
            {
                return Err(stale());
            }
            let ended = matches!(progress, SpawnProgress::Ended { .. });
            let closing = if absent {
                None
            } else {
                self.inner.revoke_child_in_graph(graph, child)
            };
            let owner = graph.close_owner(child).ok_or_else(stale)?;
            if !absent {
                let operation = graph.close_operation(&owner).cloned().ok_or_else(stale)?;
                let _retained = graph
                    .note_absence(
                        &owner,
                        &operation,
                        child,
                        AbsenceProof::PreparationRejectedWithoutOwner(request.clone()),
                    )
                    .map_err(OwnershipFailure::Domain)?;
            }
            Ok((closing, owner, ended))
        })?;
        self.inner.release_slot(child);
        if let Some(closing) = closing {
            self.inner.persist_evidence(&closing).await?;
        } else {
            self.inner
                .commit_snapshot()
                .await
                .map_err(OwnershipFailure::Store)?;
        }
        if !ended {
            if self.inner.with_graph(|graph| {
                matches!(
                    graph.spawn_progress(request),
                    Some(SpawnProgress::Unconfirmed { .. })
                )
            }) {
                self.inner
                    .advance(
                        request,
                        SpawnProgress::Draining {
                            known: KnownMilestone::Reserved,
                        },
                    )
                    .await?;
            }
            self.inner
                .advance(
                    request,
                    SpawnProgress::Ended {
                        known: KnownMilestone::Reserved,
                    },
                )
                .await?;
        }
        let generation = self
            .inner
            .start_drain(owner.clone(), false)
            .ok_or(OwnershipFailure::Incomplete)?;
        if owner == *child {
            wait_generation(generation).await
        } else {
            Ok(())
        }
    }

    /// Read one page of children. Illegal restored history stays readable.
    pub fn children(
        &self,
        parent: &AgentLifetimeId,
        cursor: Option<&AgentLifetimeId>,
        limit: usize,
    ) -> Result<nessa_agent_domain::agent_execution::subagents::ChildPage, OwnershipFailure> {
        self.inner.with_graph(|graph| {
            graph
                .children_page(parent, cursor, limit)
                .map_err(OwnershipFailure::Domain)
        })
    }

    /// Lifetime state, when the id is present.
    pub fn lifetime_state(&self, id: &AgentLifetimeId) -> Option<LifetimeState> {
        self.inner.with_graph(|graph| graph.lifetime_state(id))
    }

    /// First close cause, when sealing has started.
    pub fn close_cause(&self, id: &AgentLifetimeId) -> Option<LifetimeCause> {
        self.inner
            .with_graph(|graph| graph.close_cause(id).cloned())
    }

    /// First close initiator, when sealing has started.
    pub fn close_initiator(&self, id: &AgentLifetimeId) -> Option<Initiator> {
        self.inner
            .with_graph(|graph| graph.close_initiator(id).cloned())
    }

    /// Ancestor that cascaded this close.
    pub fn cascaded_from(&self, id: &AgentLifetimeId) -> Option<AgentLifetimeId> {
        self.inner
            .with_graph(|graph| graph.cascaded_from(id).cloned())
    }

    /// Spawn progress for a request id.
    pub fn spawn_progress(&self, id: &SpawnRequestId) -> Option<SpawnProgress> {
        self.inner
            .with_graph(|graph| graph.spawn_progress(id).cloned())
    }

    /// Admit or suppress one child result for the parent lifetime.
    pub async fn deliver_report(
        &self,
        report: ReportId,
        child: &AgentLifetimeId,
        parent: &AgentLifetimeId,
    ) -> Result<DeliveryState, OwnershipFailure> {
        let (evidence, token) = self.inner.with_graph(|graph| {
            let evidence = graph
                .admit_report(report.clone(), child, parent)
                .map_err(OwnershipFailure::Domain)?;
            let state = graph.report_state(&report).expect("admitted report");
            let token = self
                .inner
                .publication
                .lock()
                .expect("ownership publication")
                .begin(
                    PublicationTarget::Report(report.clone()),
                    PublishedState::Report(state),
                );
            Ok::<_, OwnershipFailure>((evidence, token))
        })?;
        let state = self
            .inner
            .with_graph(|graph| graph.report_state(&report))
            .ok_or(OwnershipFailure::Domain(OwnershipError::UnknownChild))?;
        self.inner.publish_evidence(&evidence, &token, None).await?;
        Ok(state)
    }
}

impl Shared {
    pub(super) fn with_graph<T>(&self, body: impl FnOnce(&mut OwnershipGraph) -> T) -> T {
        let _scope = self.scope.lock().expect("tree admission");
        let mut graph = self.graph.lock().expect("ownership graph");
        body(&mut graph)
    }

    fn transfer_refusal(
        &self,
        graph: &OwnershipGraph,
        lifetime: &AgentLifetimeId,
        restoring: bool,
    ) -> Option<BindResourcesRefusal> {
        match graph.lifetime_state(lifetime) {
            None => Some(BindResourcesRefusal::UnknownLifetime),
            Some(LifetimeState::Closed) => Some(BindResourcesRefusal::Closed),
            _ if graph.refusal().is_some() => Some(BindResourcesRefusal::RefusedHistory),
            _ if !self
                .publication
                .lock()
                .expect("ownership publication")
                .lifetime_eligible(graph, lifetime) =>
            {
                Some(BindResourcesRefusal::UnpublishedLifetime)
            }
            Some(LifetimeState::Open)
                if graph.snapshot().spawns.iter().any(|row| {
                    &row.child_lifetime == lifetime
                        && matches!(
                            row.progress,
                            SpawnProgress::Ended {
                                known: KnownMilestone::Reserved
                            }
                        )
                }) =>
            {
                Some(BindResourcesRefusal::Released)
            }
            _ if self
                .inflight
                .lock()
                .expect("inflight spawns")
                .contains(lifetime) =>
            {
                Some(BindResourcesRefusal::FactoryInFlight)
            }
            Some(LifetimeState::Open) if restoring => Some(BindResourcesRefusal::NotClosing),
            _ if restoring
                && !graph
                    .close_owner(lifetime)
                    .is_some_and(|root| graph.cleanup_targets(&root).contains(lifetime)) =>
            {
                Some(BindResourcesRefusal::Released)
            }
            _ if graph.has_absence(lifetime)
                || self
                    .absence_claimed
                    .lock()
                    .expect("absence claims")
                    .contains(lifetime)
                || (graph.snapshot().settlements.iter().any(|row| {
                    row.target == *lifetime && row.physical == PhysicalFact::Released
                }) && !restoring) =>
            {
                Some(BindResourcesRefusal::Released)
            }
            _ => None,
        }
    }

    pub(super) fn remember(
        &self,
        inner: Weak<Shared>,
        lifetime: AgentLifetimeId,
        sealed: bool,
        cleanup: CleanupOwner,
    ) {
        let flag = Arc::new(AtomicBool::new(sealed));
        let gate = Arc::new(LifetimeGate {
            inner,
            lifetime: lifetime.clone(),
            scope: Arc::clone(&self.scope),
            sealed: Arc::clone(&flag),
            attachment_only: AtomicBool::new(matches!(cleanup, CleanupOwner::Attachment)),
        });
        self.seals
            .lock()
            .expect("lifetime seals")
            .insert(lifetime.clone(), flag);
        self.gates
            .lock()
            .expect("lifetime gates")
            .insert(lifetime, gate);
    }

    pub(super) fn drop_unpublished_root(&self, lifetime: &AgentLifetimeId) -> bool {
        self.with_graph(|graph| {
            let mut publication = self.publication.lock().expect("ownership publication");
            if publication.root_eligible(lifetime)
                || self
                    .bound
                    .lock()
                    .expect("bound lifetimes")
                    .contains(lifetime)
            {
                return false;
            }
            if graph.discard_private_root(lifetime).is_ok() {
                publication.discard_root(lifetime);
                self.seals.lock().expect("lifetime seals").remove(lifetime);
                self.gates.lock().expect("lifetime gates").remove(lifetime);
                true
            } else {
                false
            }
        })
    }

    fn lookup(&self, command: &ChildCommand) -> Option<Result<SpawnReceipt, OwnershipFailure>> {
        self.with_graph(|graph| {
            let progress = graph.spawn_progress(&command.request_id).cloned()?;
            let Some(child) = graph.child_lifetime(&command.request_id).cloned() else {
                return Some(Err(OwnershipFailure::Domain(OwnershipError::UnknownSpawn)));
            };
            let Some(stored_policy) = graph.spawn_policy(&command.request_id).cloned() else {
                return Some(Err(OwnershipFailure::Domain(OwnershipError::UnknownSpawn)));
            };
            let Some(session) = graph.session_id(&child).cloned() else {
                return Some(Err(OwnershipFailure::Domain(OwnershipError::UnknownSpawn)));
            };
            let digest_ok = command
                .digest()
                .map(|digest| digest_matches(graph, &command.request_id, &digest))
                .unwrap_or(false);
            if stored_parent(graph, &command.request_id).as_ref() != Some(&command.parent)
                || !digest_ok
                || !origin_matches(graph, &command.request_id, &command.origin)
                || !model_matches(graph, &command.request_id, &command.model)
            {
                return Some(Err(OwnershipFailure::Domain(
                    OwnershipError::RequestConflict,
                )));
            }
            Some(Ok(SpawnReceipt {
                child,
                session,
                progress,
                policy: stored_policy,
            }))
        })
    }

    fn begin_flight(
        &self,
        request: &SpawnRequestId,
    ) -> (
        bool,
        watch::Receiver<Option<Result<SpawnReceipt, OwnershipFailure>>>,
    ) {
        let mut flights = self.flights.lock().expect("spawn flights");
        if let Some(sender) = flights.get(request) {
            return (false, sender.subscribe());
        }
        let (sender, receiver) = watch::channel(None);
        flights.insert(request.clone(), sender);
        (true, receiver)
    }

    fn publish_flight(
        &self,
        request: &SpawnRequestId,
        result: Result<SpawnReceipt, OwnershipFailure>,
    ) {
        let admitted = self.with_graph(|graph| graph.spawn_progress(request).is_some());
        let sender = {
            let mut flights = self.flights.lock().expect("spawn flights");
            if admitted {
                flights.get(request).cloned()
            } else {
                flights.remove(request)
            }
        };
        if let Some(sender) = sender {
            sender.send_replace(Some(result));
        }
    }

    async fn drive_spawn(
        self: &Arc<Self>,
        command: ChildCommand,
    ) -> Result<SpawnReceipt, OwnershipFailure> {
        if let Some(found) = self.lookup(&command) {
            return found;
        }
        let weak = Arc::downgrade(self);
        let admitted = self.with_graph(|graph| self.admit_new(graph, &command, weak))?;
        let _guard = InflightGuard {
            shared: Arc::clone(self),
            id: admitted.child.clone(),
        };
        if let Err(error) = self
            .publish_evidence(
                &admitted.evidence,
                &admitted.token,
                Some(&command.request_id),
            )
            .await
        {
            // Publication failure has already revoked admission before its
            // fallback evidence awaits; only now may a definite slot return.
            // Rejected means the publication did not happen, so this reservation
            // is not a live child. The graph row stays so an identical retry
            // still finds it and does not prepare a second child.
            if matches!(
                error,
                OwnershipFailure::Audit(PortFailure::Rejected)
                    | OwnershipFailure::Store(PortFailure::Rejected)
            ) {
                self.with_graph(|graph| {
                    if graph.refusal().is_none()
                        && graph.child_lifetime(&command.request_id) == Some(&admitted.child)
                        && self
                            .inflight
                            .lock()
                            .expect("inflight spawns")
                            .contains(&admitted.child)
                        && !self
                            .bound
                            .lock()
                            .expect("bound lifetimes")
                            .contains(&admitted.child)
                        && !self
                            .resources
                            .lock()
                            .expect("child resources")
                            .contains_key(&admitted.child)
                    {
                        self.revoke_child_in_graph(graph, &admitted.child);
                        if let Some(owner) = graph.close_owner(&admitted.child) {
                            let operation = graph
                                .close_operation(&owner)
                                .cloned()
                                .expect("first operation");
                            let _ = graph.note_absence(
                                &owner,
                                &operation,
                                &admitted.child,
                                AbsenceProof::AdmissionFailedBeforeFactory(
                                    command.request_id.clone(),
                                ),
                            );
                        }
                    }
                });
                self.release_slot(&admitted.child);
                self.notify.notify_waiters();
                // Preserve this actual flight-owned exclusion in the acknowledged
                // Closing safety snapshot. The immutable publication failure
                // remains the generation's result even if this write succeeds.
                let _ = self.commit_snapshot().await;
            }
            return Err(error);
        }
        let child = admitted.child.clone();
        let result = self.preparing_factory(&command, admitted).await;
        if result.is_err() {
            // Only this invocation's admitted child belongs to this fallback.
            let closing = self.revoke_child(&child);
            self.persist_revocation(closing).await;
        }
        result
    }

    fn admit_new(
        &self,
        graph: &mut OwnershipGraph,
        command: &ChildCommand,
        _weak: Weak<Shared>,
    ) -> Result<Admitted, OwnershipFailure> {
        if graph.spawn_progress(&command.request_id).is_some() {
            return Err(OwnershipFailure::Domain(OwnershipError::RequestConflict));
        }
        if let Some(refusal) = graph.refusal() {
            return Err(OwnershipFailure::Domain(
                if *refusal == OwnershipError::Cycle {
                    OwnershipError::Cycle
                } else {
                    OwnershipError::DispatchRefused
                },
            ));
        }
        if !self
            .publication
            .lock()
            .expect("ownership publication")
            .lifetime_eligible(graph, &command.parent)
        {
            return Err(OwnershipFailure::UnpublishedParent);
        }
        let policy = select_inherited_policy(command.policy.clone(), command.child_supports_policy)
            .map_err(OwnershipFailure::Domain)?;
        let parent_session = graph
            .session_id(&command.parent)
            .cloned()
            .ok_or(OwnershipFailure::Domain(OwnershipError::ParentMissing))?;
        if !synchronous(|| self.room.try_reserve())
            .ok_or(OwnershipFailure::Startup(PortFailure::Uncertain))?
        {
            return Err(OwnershipFailure::Domain(OwnershipError::NoRoom));
        }
        let child = mint_lifetime();
        let session = command.session.clone().unwrap_or_else(mint_session);
        let digest = command.digest().map_err(OwnershipFailure::Domain)?;
        let binding = SpawnBinding {
            parent_lifetime: command.parent.clone(),
            parent_session,
            request_id: command.request_id.clone(),
            task_digest: digest,
            policy: policy.clone(),
            model: command.model.clone(),
            origin: command.origin.clone(),
        };
        match graph.admit_spawn(SpawnAdmission {
            child_lifetime: child.clone(),
            child_session: session.clone(),
            binding,
            live_room: true,
        }) {
            Ok(evidence) => {
                self.held.lock().expect("live slots").insert(child.clone());
                self.inflight
                    .lock()
                    .expect("inflight spawns")
                    .insert(child.clone());
                self.remember(_weak, child.clone(), false, CleanupOwner::Resources);
                let token = self
                    .publication
                    .lock()
                    .expect("ownership publication")
                    .begin(
                        PublicationTarget::Spawn(command.request_id.clone()),
                        PublishedState::Spawn(SpawnProgress::Reserved),
                    );
                Ok(Admitted {
                    token,
                    child,
                    session,
                    evidence,
                    policy,
                })
            }
            Err(error) => {
                let _ = synchronous(|| self.room.release());
                Err(OwnershipFailure::Domain(error))
            }
        }
    }

    async fn preparing_factory(
        self: &Arc<Self>,
        command: &ChildCommand,
        admitted: Admitted,
    ) -> Result<SpawnReceipt, OwnershipFailure> {
        let owned_lifetime = self.with_graph(|_| {
            self.bound
                .lock()
                .expect("possible transfers")
                .insert(admitted.child.clone());
            self.gates
                .lock()
                .expect("lifetime gates")
                .get(&admitted.child)
                .cloned()
                .expect("admitted child gate") as Arc<dyn OwnedLifetime>
        });
        let mut preparation = None;
        let observed = effect(
            "child_preparation",
            || {
                self.factory.prepare(PrepareRequest {
                    owned_lifetime,
                    parent: command.parent.clone(),
                    child: admitted.child.clone(),
                    session: admitted.session.clone(),
                    policy: admitted.policy.clone(),
                    model: command.model.clone(),
                    task: command.task.clone(),
                    request: command.request_id.clone(),
                    origin: command.origin.clone(),
                })
            },
            |mut result| {
                self.with_graph(|graph| match &mut result {
                    Ok(prepared) => {
                        self.resources
                            .lock()
                            .expect("child resources")
                            .insert(admitted.child.clone(), prepared.resources.clone());
                        let evidence = graph
                            .note_prepared_owner(&command.request_id)
                            .expect("actual prepared owner follows reservation");
                        let progress = graph
                            .spawn_progress(&command.request_id)
                            .cloned()
                            .expect("prepared progress");
                        let token = self
                            .publication
                            .lock()
                            .expect("ownership publication")
                            .begin(
                                PublicationTarget::Spawn(command.request_id.clone()),
                                PublishedState::Spawn(progress),
                            );
                        preparation = Some((evidence, token));
                    }
                    Err(failure) => {
                        self.revoke_child_in_graph(graph, &admitted.child);
                        if let Some(cleanup) = failure.cleanup.take() {
                            self.resources
                                .lock()
                                .expect("child resources")
                                .insert(admitted.child.clone(), cleanup);
                        } else if failure.failure == PortFailure::Rejected
                            && !self
                                .resources
                                .lock()
                                .expect("child resources")
                                .contains_key(&admitted.child)
                        {
                            let owner = graph
                                .close_owner(&admitted.child)
                                .expect("revoked close owner");
                            let operation = graph
                                .close_operation(&owner)
                                .cloned()
                                .expect("first operation");
                            let _retained = graph
                                .note_absence(
                                    &owner,
                                    &operation,
                                    &admitted.child,
                                    AbsenceProof::PreparationRejectedWithoutOwner(
                                        command.request_id.clone(),
                                    ),
                                )
                                .expect("observed rejection matches its admitted request");
                            self.release_slot(&admitted.child);
                        }
                    }
                });
                result
            },
        )
        .await;
        if observed.faulted && !matches!(&observed.output, Some(Err(_))) {
            let closing = self.revoke_child(&admitted.child);
            self.persist_revocation(closing).await;
            let _ = self
                .advance(
                    &command.request_id,
                    SpawnProgress::Unconfirmed {
                        known: self.with_graph(|graph| {
                            graph
                                .spawn_progress(&command.request_id)
                                .expect("admitted progress")
                                .known()
                        }),
                    },
                )
                .await;
            return Err(OwnershipFailure::Startup(PortFailure::Uncertain));
        }
        let prepared = observed.result(PrepareFailure {
            failure: PortFailure::Uncertain,
            cleanup: None,
        });
        let prepared = match prepared {
            Ok(prepared) => prepared,
            Err(failure) => {
                // Stop new attachment admission before any fallible safety publication.
                // This revokes permission; it does not prove physical cleanup.
                let closing = self.revoke_child(&admitted.child);
                if let Some(cleanup) = failure.cleanup {
                    self.bound
                        .lock()
                        .expect("bound lifetimes")
                        .insert(admitted.child.clone());
                    self.resources
                        .lock()
                        .expect("child resources")
                        .insert(admitted.child.clone(), cleanup);
                }
                self.persist_revocation(closing).await;
                let known = SpawnProgress::Reserved.known();
                let next = match failure.failure {
                    PortFailure::Uncertain => SpawnProgress::Unconfirmed { known },
                    PortFailure::Rejected => SpawnProgress::StartupFailed { known },
                };
                let _ = self.advance(&command.request_id, next).await;
                if matches!(failure.failure, PortFailure::Rejected) {
                    self.finish_startup(&command.request_id, &admitted.child)
                        .await;
                }
                return Err(OwnershipFailure::Startup(failure.failure));
            }
        };
        self.bound
            .lock()
            .expect("bound lifetimes")
            .insert(admitted.child.clone());

        let dispatch = self.with_graph(|graph| {
            graph
                .dispatch_after_prepare(&command.request_id)
                .map_err(OwnershipFailure::Domain)
        })?;
        self.notify.notify_waiters();
        if matches!(dispatch, Dispatch::Drain | Dispatch::ChildUnavailable) {
            let root = if dispatch == Dispatch::ChildUnavailable {
                &admitted.child
            } else {
                &command.parent
            };
            let _ = self.close_claimed(root, &admitted.child).await;
            let _ = self
                .advance(
                    &command.request_id,
                    SpawnProgress::Ended {
                        known: self.with_graph(|graph| {
                            graph
                                .spawn_progress(&command.request_id)
                                .expect("actual preparation")
                                .known()
                        }),
                    },
                )
                .await;
            let error = if dispatch == Dispatch::ChildUnavailable {
                OwnershipError::ChildUnavailable
            } else {
                OwnershipError::ParentClosing
            };
            return Err(OwnershipFailure::Domain(error));
        }
        let (evidence, token) = preparation.expect("Ready preparation installed before Drop");
        self.publish_evidence(&evidence, &token, Some(&command.request_id))
            .await?;
        self.advance(&command.request_id, SpawnProgress::Attached)
            .await?;
        if command.session.is_some() {
            self.advance(&command.request_id, SpawnProgress::Ready)
                .await?;
            // Ready publication can await audit/storage while the parent closes.
            // Reuse the graph's admission decision after that publication.
            match self
                .with_graph(|graph| graph.dispatch_after_prepare(&command.request_id))
                .map_err(OwnershipFailure::Domain)?
            {
                Dispatch::Allowed => return self.receipt(&command.request_id),
                Dispatch::Drain => {
                    return Err(OwnershipFailure::Domain(OwnershipError::ParentClosing))
                }
                Dispatch::ChildUnavailable => {
                    return Err(OwnershipFailure::Domain(OwnershipError::ChildUnavailable))
                }
            }
        }
        let submitted = effect(
            "initial_submission",
            || prepared.submit.submit(&command.task, &command.request_id),
            |result| {
                result.map(|receipt| {
                    self.with_graph(|graph| {
                        let evidence = graph
                            .note_task_receipt(&command.request_id, receipt)
                            .map_err(OwnershipFailure::Domain)?;
                        let progress = graph
                            .spawn_progress(&command.request_id)
                            .cloned()
                            .expect("observed receipt progress");
                        let token = self
                            .publication
                            .lock()
                            .expect("ownership publication")
                            .begin(
                                PublicationTarget::Spawn(command.request_id.clone()),
                                PublishedState::Spawn(progress),
                            );
                        Ok::<_, OwnershipFailure>((evidence, token))
                    })
                })
            },
        )
        .await;
        if submitted.faulted && !matches!(&submitted.output, Some(Err(_))) {
            let closing = self.revoke_child(&admitted.child);
            self.persist_revocation(closing).await;
            self.mark_unconfirmed(&command.request_id).await;
            return Err(OwnershipFailure::Submission(PortFailure::Uncertain));
        }
        match submitted.result(PortFailure::Uncertain) {
            Ok(installed) => {
                let (evidence, token) = installed?;
                self.publish_evidence(&evidence, &token, Some(&command.request_id))
                    .await?;
                self.receipt(&command.request_id)
            }
            Err(PortFailure::Uncertain) => {
                let closing = self.revoke_child(&admitted.child);
                self.persist_revocation(closing).await;
                let _ = self
                    .advance(
                        &command.request_id,
                        SpawnProgress::Unconfirmed {
                            known: SpawnProgress::Attached.known(),
                        },
                    )
                    .await;
                Err(OwnershipFailure::Submission(PortFailure::Uncertain))
            }
            // There is no fallback await here; drive_spawn synchronously
            // revokes its locally admitted child before returning this error.
            Err(PortFailure::Rejected) => Err(OwnershipFailure::Submission(PortFailure::Rejected)),
        }
    }

    async fn finish_startup(self: &Arc<Self>, request: &SpawnRequestId, child: &AgentLifetimeId) {
        let owner = self.with_graph(|graph| graph.close_owner(child));
        if let Some(owner) = owner {
            // Ready definite failure has installed its actual owner or absence,
            // and this invocation will never submit. Release only this phase's
            // flight exclusion before the owned drain checks outstanding work.
            self.inflight.lock().expect("inflight spawns").remove(child);
            self.notify.notify_waiters();
            if self.with_graph(|graph| graph.has_absence(child)) {
                let _ = self
                    .advance(
                        request,
                        SpawnProgress::Ended {
                            known: KnownMilestone::Reserved,
                        },
                    )
                    .await;
            }
            if let Some(generation) = self.start_drain(owner.clone(), false) {
                if owner == *child {
                    let _ = wait_generation(generation).await;
                }
            }
        }
    }

    async fn close_claimed(
        &self,
        root: &AgentLifetimeId,
        target: &AgentLifetimeId,
    ) -> Result<(), OwnershipFailure> {
        let root = self
            .with_graph(|graph| graph.close_owner(target))
            .unwrap_or_else(|| root.clone());
        let Some(resources) = self.claim(target) else {
            return Ok(());
        };
        let (Some(cause), Some(initiator), Some(operation)) = self.close_facts(&root) else {
            return Err(OwnershipFailure::Incomplete);
        };
        let observed = effect(
            "resource_close",
            || resources.close(&cause, &initiator),
            |report| {
                self.install_report(&root, &operation, target, report)
                    .map(|_| report)
            },
        )
        .await;
        self.notify.notify_waiters();
        let report = observed.result(OwnershipFailure::Incomplete)?;
        if report.physical != PhysicalFact::Released
            || report.evidence != EvidenceFact::Acknowledged
        {
            return Err(OwnershipFailure::Incomplete);
        }
        Ok(())
    }

    fn claim(&self, target: &AgentLifetimeId) -> Option<Arc<dyn ChildResources>> {
        let resources = self
            .resources
            .lock()
            .expect("child resources")
            .get(target)
            .cloned()?;
        let mut claimed = self.claimed.lock().expect("close claims");
        if !claimed.insert(target.clone()) {
            return None;
        }
        Some(resources)
    }

    fn close_facts(
        &self,
        root: &AgentLifetimeId,
    ) -> (
        Option<LifetimeCause>,
        Option<Initiator>,
        Option<CloseOperationId>,
    ) {
        self.with_graph(|graph| {
            (
                graph.close_cause(root).cloned(),
                graph.close_initiator(root).cloned(),
                graph.close_operation(root).cloned(),
            )
        })
    }

    fn install_report(
        &self,
        root: &AgentLifetimeId,
        operation: &CloseOperationId,
        target: &AgentLifetimeId,
        report: super::ResourceReport,
    ) -> Result<(), OwnershipFailure> {
        self.with_graph(|graph| {
            self.install_report_on_graph(graph, root, operation, target, report)
        })
        .map_err(OwnershipFailure::Domain)?;
        if report.physical == PhysicalFact::Released {
            self.release_slot(target);
        }
        Ok(())
    }

    // Caller holds the existing graph/admission scope, including authority
    // selection when a bare attachment publishes its own resource observation.
    fn install_report_on_graph(
        &self,
        graph: &mut OwnershipGraph,
        root: &AgentLifetimeId,
        operation: &CloseOperationId,
        target: &AgentLifetimeId,
        report: super::ResourceReport,
    ) -> Result<(), OwnershipError> {
        let _retained =
            graph.apply_report(root, operation, target, report.physical, report.evidence)?;
        if report.physical == PhysicalFact::Released {
            let request = graph
                .snapshot()
                .spawns
                .iter()
                .find(|row| {
                    &row.child_lifetime == target
                        && matches!(
                            row.progress,
                            SpawnProgress::StartupFailed {
                                known: KnownMilestone::Reserved
                            }
                        )
                })
                .map(|row| row.binding.request_id.clone());
            if let Some(request) = request {
                let _ended = graph.advance_spawn(
                    &request,
                    SpawnProgress::Ended {
                        known: KnownMilestone::Reserved,
                    },
                )?;
            }
        }
        Ok(())
    }

    async fn reconcile_close(&self, root: &AgentLifetimeId) -> Result<(), OwnershipFailure> {
        if self.with_graph(|graph| graph.lifetime_state(root)) == Some(LifetimeState::Closed) {
            return self
                .commit_snapshot()
                .await
                .map_err(OwnershipFailure::Store);
        }
        let records = self.with_graph(|graph| graph.pending_close_evidence(root));
        let mut failure = None;
        for record in records {
            let observed = effect(
                "close_observation_audit",
                || self.audit.record(&record),
                |result| {
                    let acknowledgement = if result.is_ok() {
                        EvidenceFact::Acknowledged
                    } else {
                        EvidenceFact::Failed
                    };
                    self.with_graph(|graph| {
                        graph.acknowledge_observation(&record, acknowledgement)
                    })
                    .map_err(OwnershipFailure::Domain)?;
                    result.map_err(OwnershipFailure::Audit)
                },
            )
            .await;
            let result = observed.result(OwnershipFailure::Audit(PortFailure::Uncertain));
            if let Err(error) = result {
                failure.get_or_insert(error);
            }
        }
        // Actual Closing proof/debt must be durable before aggregate Completion.
        let saved = self
            .commit_snapshot()
            .await
            .map_err(OwnershipFailure::Store);
        if let Some(error) = failure {
            return Err(error);
        }
        saved?;
        let token = self.with_graph(|graph| {
            let operation = graph
                .close_operation(root)
                .cloned()
                .ok_or(OwnershipFailure::Incomplete)?;
            graph
                .prepare_completion(root, &operation)
                .map_err(|_| OwnershipFailure::Incomplete)
        })?;
        let already_acknowledged = self.with_graph(|graph| {
            graph.snapshot().close_completions.iter().any(|row| {
                row.record() == token.evidence()
                    && row.acknowledgement() == EvidenceFact::Acknowledged
            })
        });
        if !already_acknowledged {
            let observed = effect(
                "close_completion_audit",
                || self.audit.record(token.evidence()),
                |result| {
                    self.with_graph(|graph| {
                        graph.acknowledge_completion(
                            &token,
                            if result.is_ok() {
                                EvidenceFact::Acknowledged
                            } else {
                                EvidenceFact::Failed
                            },
                        )
                    })
                    .map_err(OwnershipFailure::Domain)?;
                    result.map_err(OwnershipFailure::Audit)
                },
            )
            .await;
            let result = observed.result(OwnershipFailure::Audit(PortFailure::Uncertain));
            if let Err(error) = result {
                let _ = self.commit_snapshot().await;
                return Err(error);
            }
        }
        self.commit_snapshot()
            .await
            .map_err(OwnershipFailure::Store)
    }

    async fn record_audit(&self, evidence: &OwnershipEvidence) -> Result<(), PortFailure> {
        let observed = effect(
            "ownership_audit",
            || self.audit.record(evidence),
            |result| result,
        )
        .await;
        observed.result(PortFailure::Uncertain)
    }

    async fn advance(
        &self,
        request: &SpawnRequestId,
        next: SpawnProgress,
    ) -> Result<(), OwnershipFailure> {
        let (evidence, token) = self.with_graph(|graph| {
            let evidence = graph
                .advance_spawn(request, next.clone())
                .map_err(OwnershipFailure::Domain)?;
            let token = self
                .publication
                .lock()
                .expect("ownership publication")
                .begin(
                    PublicationTarget::Spawn(request.clone()),
                    PublishedState::Spawn(next),
                );
            Ok::<_, OwnershipFailure>((evidence, token))
        })?;
        self.publish_evidence(&evidence, &token, Some(request))
            .await
    }

    fn receipt(&self, request: &SpawnRequestId) -> Result<SpawnReceipt, OwnershipFailure> {
        self.with_graph(|graph| {
            let progress = graph
                .spawn_progress(request)
                .cloned()
                .ok_or(OwnershipFailure::Domain(OwnershipError::UnknownSpawn))?;
            let child = graph
                .child_lifetime(request)
                .cloned()
                .ok_or(OwnershipFailure::Domain(OwnershipError::UnknownSpawn))?;
            let session = graph
                .session_id(&child)
                .cloned()
                .ok_or(OwnershipFailure::Domain(OwnershipError::UnknownSpawn))?;
            let policy = graph
                .spawn_policy(request)
                .cloned()
                .ok_or(OwnershipFailure::Domain(OwnershipError::UnknownSpawn))?;
            Ok(SpawnReceipt {
                child,
                session,
                progress,
                policy,
            })
        })
    }

    /// Audit captured permission; affirmative milestones become eligible only on acceptance.
    /// Captured nonrunnable safety facts use the shared writer regardless of audit outcome.
    /// `unconfirmed_request` conservatively retains a spawn after publication uncertainty.
    pub(super) async fn publish_evidence(
        &self,
        evidence: &OwnershipEvidence,
        token: &PublicationToken,
        unconfirmed_request: Option<&SpawnRequestId>,
    ) -> Result<(), OwnershipFailure> {
        if token.is_safety() {
            return self.persist_token_evidence(evidence, Some(token)).await;
        }
        let audit = effect(
            "permission_audit",
            || self.audit.record(evidence),
            |result| {
                if result.is_ok() {
                    self.with_graph(|_| {
                        self.publication
                            .lock()
                            .expect("ownership publication")
                            .acknowledge(token)
                    });
                }
                result
            },
        )
        .await;
        let audit = audit.result(PortFailure::Uncertain);
        match audit {
            Ok(()) => {
                self.with_graph(|_| {
                    self.publication
                        .lock()
                        .expect("ownership publication")
                        .acknowledge(token)
                });
            }
            Err(PortFailure::Rejected) => {
                if let Some(request) = unconfirmed_request {
                    let eligible = self.with_graph(|_| {
                        self.publication
                            .lock()
                            .expect("ownership publication")
                            .spawn_eligible(request)
                    });
                    if eligible {
                        self.mark_unconfirmed(request).await;
                    } else {
                        let closing = self.revoke_request(request);
                        self.persist_revocation(closing).await;
                    }
                }
                return Err(OwnershipFailure::Audit(PortFailure::Rejected));
            }
            Err(PortFailure::Uncertain) => {
                if let Some(request) = unconfirmed_request {
                    self.mark_unconfirmed(request).await;
                }
                return Err(OwnershipFailure::Audit(PortFailure::Uncertain));
            }
        }
        match self.commit_snapshot().await {
            Ok(()) => Ok(()),
            Err(PortFailure::Rejected) => {
                if let Some(request) = unconfirmed_request {
                    let closing = self.revoke_request(request);
                    self.persist_revocation(closing).await;
                }
                Err(OwnershipFailure::Store(PortFailure::Rejected))
            }
            Err(PortFailure::Uncertain) => {
                if let Some(request) = unconfirmed_request {
                    self.mark_unconfirmed(request).await;
                }
                Err(OwnershipFailure::Store(PortFailure::Uncertain))
            }
        }
    }

    /// Copy the graph and write it unless a newer copy is already acknowledged.
    ///
    /// The revision is taken with the copy, under the admission lock. Callers
    /// that lose the race return success: the newer copy includes this graph
    /// unless a later transition removed rows. The store is not asked to keep
    /// history; it still replaces the one retained body.
    pub(super) async fn commit_snapshot(&self) -> Result<(), PortFailure> {
        let (revision, snapshot) = self.with_graph(|graph| {
            let revision = self.publication_revision.fetch_add(1, Ordering::AcqRel) + 1;
            (
                revision,
                self.publication
                    .lock()
                    .expect("ownership publication")
                    .project(graph),
            )
        });
        #[cfg(test)]
        self.pause_before_publish().await;
        let _order = self.write_order.lock().await;
        if revision < self.published_revision.load(Ordering::Acquire) {
            return Ok(());
        }
        let observed = effect(
            "ownership_snapshot_write",
            || self.store.write(&snapshot),
            |result| {
                if result.is_ok() {
                    self.published_revision
                        .fetch_max(revision, Ordering::Release);
                }
                result
            },
        )
        .await;
        observed.result(PortFailure::Uncertain)
    }

    #[cfg(test)]
    async fn pause_before_publish(&self) {
        let pause = self.publish_pause.lock().expect("publish pause").take();
        if let Some(pause) = pause {
            pause.entered.notify_one();
            pause.release.notified().await;
        }
    }

    fn revoke_child_in_graph(
        &self,
        graph: &mut OwnershipGraph,
        child: &AgentLifetimeId,
    ) -> Option<OwnershipEvidence> {
        let first_close = graph.lifetime_state(child) == Some(LifetimeState::Open);
        let evidence = self
            .seal_in_graph(
                graph,
                child,
                mint_close(),
                LifetimeCause::TerminalFailure,
                Initiator::Runtime,
            )
            .ok()?;
        // Joins still seal every actual gate, but are not another first close.
        first_close.then_some(evidence)
    }

    fn revoke_child(&self, child: &AgentLifetimeId) -> Option<OwnershipEvidence> {
        self.with_graph(|graph| self.revoke_child_in_graph(graph, child))
    }

    fn revoke_request(&self, request: &SpawnRequestId) -> Option<OwnershipEvidence> {
        self.with_graph(|graph| {
            let child = graph.child_lifetime(request)?.clone();
            self.revoke_child_in_graph(graph, &child)
        })
    }

    async fn persist_revocation(&self, evidence: Option<OwnershipEvidence>) {
        if let Some(evidence) = evidence {
            // The original typed operation failure remains the returned error.
            let _ = self.persist_evidence(&evidence).await;
        } else {
            // A joined close may need a conservative writer retry; that does
            // not acknowledge or re-audit its existing evidence debt.
            let _ = self.commit_snapshot().await;
        }
    }

    async fn mark_unconfirmed(&self, request: &SpawnRequestId) {
        let (evidence, close) = self.with_graph(|graph| {
            let close = graph
                .child_lifetime(request)
                .cloned()
                .and_then(|child| self.revoke_child_in_graph(graph, &child));
            self.publication
                .lock()
                .expect("ownership publication")
                .retain_spawn(request);
            let Some(progress) = graph.spawn_progress(request).cloned() else {
                return (None, close);
            };
            let evidence = graph
                .advance_spawn(
                    request,
                    SpawnProgress::Unconfirmed {
                        known: progress.known(),
                    },
                )
                .ok();
            (evidence, close)
        });
        if let Some(evidence) = evidence {
            let _ = self.record_audit(&evidence).await;
        }
        if let Some(evidence) = close {
            let _ = self.record_audit(&evidence).await;
        }
        // Already-Unconfirmed and other terminal safety positions need no new
        // progress transition, but their close facts still use the same writer.
        let _ = self.commit_snapshot().await;
    }

    /// Write the snapshot even when the audit port rejects the record.
    /// Close intent and an interrupted cascade stay durable across that rejection.
    pub(super) async fn persist_evidence(
        &self,
        evidence: &OwnershipEvidence,
    ) -> Result<(), OwnershipFailure> {
        self.persist_token_evidence(evidence, None).await
    }

    async fn persist_token_evidence(
        &self,
        evidence: &OwnershipEvidence,
        token: Option<&PublicationToken>,
    ) -> Result<(), OwnershipFailure> {
        let observed = effect(
            "close_intent_audit",
            || self.audit.record(evidence),
            |result| {
                if result.is_ok() {
                    if let Some(token) = token {
                        self.with_graph(|_| {
                            self.publication
                                .lock()
                                .expect("ownership publication")
                                .acknowledge(token)
                        });
                    }
                }
                result
            },
        )
        .await;
        let audit = observed.result(PortFailure::Uncertain);
        if audit.is_ok() {
            if let Some(token) = token {
                self.with_graph(|_| {
                    self.publication
                        .lock()
                        .expect("ownership publication")
                        .acknowledge(token)
                });
            }
        }
        let stored = self.commit_snapshot().await;
        match (audit, stored) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(failure), _) => Err(OwnershipFailure::Audit(failure)),
            (Ok(()), Err(failure)) => Err(OwnershipFailure::Store(failure)),
        }
    }

    pub(super) fn seal_now(
        &self,
        lifetime: &AgentLifetimeId,
        operation: CloseOperationId,
        cause: LifetimeCause,
        initiator: Initiator,
    ) -> Result<OwnershipEvidence, OwnershipFailure> {
        self.with_graph(|graph| self.seal_in_graph(graph, lifetime, operation, cause, initiator))
    }

    fn seal_in_graph(
        &self,
        graph: &mut OwnershipGraph,
        lifetime: &AgentLifetimeId,
        operation: CloseOperationId,
        cause: LifetimeCause,
        initiator: Initiator,
    ) -> Result<OwnershipEvidence, OwnershipFailure> {
        let admission = graph
            .begin_close(lifetime, operation, cause, initiator)
            .map_err(OwnershipFailure::Domain)?;
        let seals = self.seals.lock().expect("lifetime seals");
        if let Some(flag) = seals.get(lifetime) {
            flag.store(true, Ordering::Release);
        }
        for target in &admission.targets {
            if let Some(flag) = seals.get(target) {
                flag.store(true, Ordering::Release);
            }
        }
        Ok(admission.evidence)
    }

    pub(super) fn retain_and_seal_root(
        &self,
        lifetime: &AgentLifetimeId,
    ) -> Result<OwnershipEvidence, OwnershipFailure> {
        self.with_graph(|graph| {
            let evidence = self.seal_in_graph(
                graph,
                lifetime,
                mint_close(),
                LifetimeCause::OwnerDisposed,
                Initiator::Runtime,
            )?;
            self.publication
                .lock()
                .expect("ownership publication")
                .retain_root(lifetime);
            Ok(evidence)
        })
    }

    pub(super) fn start_close(
        self: &Arc<Self>,
        root: AgentLifetimeId,
        external: bool,
        intent: OwnershipEvidence,
    ) -> Option<watch::Receiver<Option<Result<(), OwnershipFailure>>>> {
        let intent = (intent.before
            == nessa_agent_domain::agent_execution::subagents::OwnershipMeaning::Open)
            .then_some(intent);
        self.register_drain(root, external, intent)
    }

    pub(super) fn start_drain(
        self: &Arc<Self>,
        root: AgentLifetimeId,
        external: bool,
    ) -> Option<watch::Receiver<Option<Result<(), OwnershipFailure>>>> {
        self.register_drain(root, external, None)
    }

    fn register_drain(
        self: &Arc<Self>,
        root: AgentLifetimeId,
        external: bool,
        intent: Option<OwnershipEvidence>,
    ) -> Option<watch::Receiver<Option<Result<(), OwnershipFailure>>>> {
        let requested = root;
        let root = self.with_graph(|graph| graph.close_owner(&requested))?;
        // An external descendant caller cannot excuse its first owner's own
        // attachment cleanup. Registration still joins that owner's generation.
        // Enforcer: cascaded_child_external_close_does_not_skip_first_owner_physical_cleanup.
        let external = external && requested == root;
        // Closing is decided before the drains lock. Nothing holds the tree
        // scope and then takes `drains`, so holding `drains` across the later
        // graph read cannot cycle. The running-slot check and the insert share
        // one guard: two closes cannot both pass the check and start two drains.
        if !self.with_graph(|graph| {
            matches!(
                graph.lifetime_state(&root),
                Some(LifetimeState::Closing | LifetimeState::Closed)
            )
        }) {
            return None;
        }
        let mut drains = self.drains.lock().expect("close drains");
        if let Some(slot) = drains.get(&root) {
            if slot.receiver.borrow().is_none() {
                if external {
                    slot.external.store(true, Ordering::Release);
                }
                return Some(slot.receiver.clone());
            }
        }
        if !self.with_graph(|graph| {
            matches!(
                graph.lifetime_state(&root),
                Some(LifetimeState::Closing | LifetimeState::Closed)
            )
        }) {
            return None;
        }
        self.unclaim_unreleased(&root);
        #[cfg(test)]
        if self.drain_exclusion.load(Ordering::SeqCst) {
            assert!(
                self.drains.try_lock().is_err(),
                "start_drain must hold the drains lock from the running check through insert"
            );
        }
        let external_flag = Arc::new(AtomicBool::new(external));
        let (sender, receiver) = watch::channel(None);
        let selected = receiver.clone();
        drains.insert(
            root.clone(),
            DrainSlot {
                external: Arc::clone(&external_flag),
                receiver,
            },
        );
        drop(drains);
        let shared = Arc::clone(self);
        tokio::spawn(async move {
            let observed = effect(
                "close_worker",
                || async {
                    let committed = match intent {
                        Some(evidence) => shared.persist_evidence(&evidence).await,
                        None => Ok(()),
                    };
                    let drained = shared.drive_drain(root, external_flag).await;
                    match (committed, drained) {
                        (Err(error), Ok(())) => Err(error),
                        (_, result) => result,
                    }
                },
                |result| result,
            )
            .await;
            let result = observed.result(OwnershipFailure::Incomplete);
            sender.send_replace(Some(result));
        });
        Some(selected)
    }

    fn unclaim_unreleased(&self, root: &AgentLifetimeId) {
        self.with_graph(|graph| {
            let pending = graph.cleanup_targets(root);
            let mut claimed = self.claimed.lock().expect("close claims");
            for id in pending {
                claimed.remove(&id);
            }
        });
    }

    async fn wait_drain(&self, id: &AgentLifetimeId) -> Result<(), OwnershipFailure> {
        // Enforcer: cascaded_child_gate_joins_first_owner_failed_generation.
        let owner = self
            .with_graph(|graph| graph.close_owner(id))
            .ok_or(OwnershipFailure::Incomplete)?;
        let receiver = self
            .drains
            .lock()
            .expect("close drains")
            .get(&owner)
            .map(|slot| slot.receiver.clone());
        let Some(mut receiver) = receiver else {
            return Err(OwnershipFailure::Incomplete);
        };
        loop {
            if let Some(result) = receiver.borrow().clone() {
                return result;
            }
            if receiver.changed().await.is_err() {
                return Err(OwnershipFailure::Incomplete);
            }
        }
    }

    async fn drive_drain(
        self: &Arc<Self>,
        root: AgentLifetimeId,
        external: Arc<AtomicBool>,
    ) -> Result<(), OwnershipFailure> {
        if self.with_graph(|graph| graph.lifetime_state(&root)) == Some(LifetimeState::Closed) {
            return self
                .commit_snapshot()
                .await
                .map_err(OwnershipFailure::Store);
        }
        let dependencies = self.with_graph(|graph| graph.independent_closes(&root));
        let mut failure = None;
        for child in dependencies {
            let generation = self
                .start_drain(child, false)
                .ok_or(OwnershipFailure::Incomplete)?;
            if let Err(error) = wait_generation(generation).await {
                failure.get_or_insert(error);
            }
        }
        loop {
            let notified = self.notify.notified();
            tokio::pin!(notified);
            let targets = self.with_graph(|graph| graph.cleanup_targets(&root));
            let mut processed = false;
            for target in &targets {
                if external.load(Ordering::Acquire) && target == &root {
                    continue;
                }
                if !self
                    .resources
                    .lock()
                    .expect("child resources")
                    .contains_key(target)
                {
                    if target == &root
                        && self
                            .publication
                            .lock()
                            .expect("ownership publication")
                            .root_eligible(target)
                        && !self.bound.lock().expect("bound lifetimes").contains(target)
                    {
                        #[cfg(test)]
                        {
                            let pause = self.absence_pause.lock().expect("absence pause").take();
                            if let Some(pause) = pause {
                                pause.entered.notify_one();
                                pause.release.notified().await;
                            }
                        }
                        super::root::settle_never_bound(self, target).await?;
                        processed = true;
                    }
                    continue;
                }
                if !self.claimed.lock().expect("close claims").contains(target) {
                    processed = true;
                    if let Err(error) = self.close_claimed(&root, target).await {
                        failure.get_or_insert(error);
                    }
                }
            }
            if processed {
                self.notify.notify_waiters();
                continue;
            }
            if self.drain_blocked(&root, &external) {
                notified.await;
                continue;
            }
            let reconciled = self.reconcile_close(&root).await;
            return match (failure, reconciled) {
                (Some(error), _) => Err(error),
                (_, result) => result,
            };
        }
    }

    fn drain_blocked(&self, root: &AgentLifetimeId, external: &AtomicBool) -> bool {
        let targets = self.with_graph(|graph| graph.cleanup_targets(root));
        let external_root =
            external.load(Ordering::Acquire) && targets.iter().any(|target| target == root);
        if external_root || self.subtree_inflight(root) {
            return true;
        }
        let resources = self.resources.lock().expect("child resources");
        let claimed = self.claimed.lock().expect("close claims");
        targets.iter().any(|target| {
            target != root && resources.contains_key(target) && !claimed.contains(target)
        }) || targets.iter().any(|target| {
            !external.load(Ordering::Acquire)
                && target == root
                && resources.contains_key(target)
                && !claimed.contains(target)
        })
    }

    fn subtree_inflight(&self, root: &AgentLifetimeId) -> bool {
        self.with_graph(|graph| {
            let inflight = self.inflight.lock().expect("inflight spawns");
            closing_ids(graph, root)
                .into_iter()
                .any(|id| inflight.contains(&id))
        })
    }

    fn release_slot(&self, lifetime: &AgentLifetimeId) {
        if self.held.lock().expect("live slots").remove(lifetime) {
            let _ = synchronous(|| self.room.release());
        }
    }

    async fn resume_from_store(self: &Arc<Self>) -> Result<(), OwnershipFailure> {
        let snapshot = self.store.read().await.map_err(OwnershipFailure::Store)?;
        let publication = OwnershipPublication::restored(&snapshot);
        let mut restored = OwnershipGraph::restore(snapshot);
        let recovery = restored.recovery_records().to_vec();
        let refused = restored.refusal().is_some();
        let requests: Vec<_> = restored
            .snapshot()
            .spawns
            .into_iter()
            .map(|row| row.binding.request_id)
            .collect();
        let mut advances = Vec::new();
        if !refused {
            for request in &requests {
                let Some(progress) = restored.spawn_progress(request).cloned() else {
                    continue;
                };
                let next = match progress {
                    SpawnProgress::Reserved | SpawnProgress::Prepared | SpawnProgress::Attached => {
                        Some(SpawnProgress::Unconfirmed {
                            known: progress.known(),
                        })
                    }
                    _ => None,
                };
                if let Some(next) = next {
                    if let Ok(evidence) = restored.advance_spawn(request, next) {
                        advances.push(evidence);
                    }
                }
            }
        }
        let restored_snapshot = restored.snapshot();
        let nonrunnable_children: HashSet<_> = restored_snapshot
            .spawns
            .iter()
            .filter(|row| {
                matches!(
                    row.progress,
                    SpawnProgress::Unconfirmed { .. }
                        | SpawnProgress::StartupFailed { .. }
                        | SpawnProgress::Draining { .. }
                        | SpawnProgress::Ended { .. }
                )
            })
            .map(|row| row.child_lifetime.clone())
            .collect();
        let retained: HashSet<_> = restored_snapshot
            .spawns
            .iter()
            .filter(|row| {
                // Match the existing resource-transfer and slot-release authorities.
                // Audit delivery alone never proves physical release.
                !restored_snapshot.settlements.iter().any(|settlement| {
                    settlement.target == row.child_lifetime
                        && settlement.physical == PhysicalFact::Released
                }) && !(restored.lifetime_state(&row.child_lifetime) == Some(LifetimeState::Open)
                    && matches!(
                        row.progress,
                        SpawnProgress::Ended {
                            known: KnownMilestone::Reserved
                        }
                    ))
            })
            .map(|row| row.child_lifetime.clone())
            .collect();
        let rows = restored_snapshot.lifetimes;
        let weak = Arc::downgrade(self);
        self.with_graph(|graph| {
            let mut held = self.held.lock().expect("live slots");
            let mut release_uncertain = false;
            if !refused {
                for (acquired, _) in retained.difference(&held).enumerate() {
                    let reservation = synchronous(|| self.room.try_reserve());
                    if reservation != Some(true) {
                        // A panicked call has an unknown outcome. Release only the
                        // reservations whose successful acquisition was observed.
                        for _ in 0..acquired {
                            release_uncertain |= synchronous(|| self.room.release()).is_none();
                        }
                        return Err(if reservation == Some(false) && !release_uncertain {
                            OwnershipFailure::Domain(OwnershipError::NoRoom)
                        } else {
                            OwnershipFailure::Startup(PortFailure::Uncertain)
                        });
                    }
                }
                for _ in held.difference(&retained) {
                    release_uncertain |= synchronous(|| self.room.release()).is_none();
                }
                *held = retained;
            }
            *graph = restored;
            *self.publication.lock().expect("ownership publication") = publication;
            // A restored identity cannot prove never-bound absence.
            self.bound
                .lock()
                .expect("bound lifetimes")
                .extend(rows.iter().map(|r| r.lifetime_id.clone()));
            for row in &rows {
                self.remember(
                    Weak::clone(&weak),
                    row.lifetime_id.clone(),
                    refused
                        || row.state != LifetimeState::Open
                        || nonrunnable_children.contains(&row.lifetime_id),
                    CleanupOwner::Resources,
                );
            }
            if release_uncertain {
                Err(OwnershipFailure::Startup(PortFailure::Uncertain))
            } else {
                Ok(())
            }
        })?;
        if refused {
            return Ok(());
        }
        for evidence in &advances {
            let _ = self.persist_evidence(evidence).await;
        }
        for evidence in &recovery {
            let _ = self.persist_evidence(evidence).await;
        }
        let closing: Vec<_> = rows
            .into_iter()
            .filter(|row| row.state == LifetimeState::Closing && row.cascaded_from.is_none())
            .map(|row| row.lifetime_id)
            .collect();
        for lifetime in closing {
            self.start_drain(lifetime, false);
        }
        Ok(())
    }
}

struct Admitted {
    token: PublicationToken,
    child: AgentLifetimeId,
    session: SessionId,
    evidence: OwnershipEvidence,
    policy: ApprovalPolicy,
}

fn cleanup_scope(graph: &OwnershipGraph, target: &AgentLifetimeId) -> Option<OwnedCleanupScope> {
    if graph.refusal().is_some()
        || !matches!(
            graph.lifetime_state(target),
            Some(LifetimeState::Open | LifetimeState::Closing)
        )
    {
        return None;
    }
    Some(OwnedCleanupScope::new(
        target.clone(),
        graph.session_id(target)?.clone(),
    ))
}

fn closing_ids(graph: &OwnershipGraph, root: &AgentLifetimeId) -> Vec<AgentLifetimeId> {
    let mut pending = Vec::new();
    let mut seen = HashSet::new();
    walk_closing(graph, root, &mut seen, &mut pending);
    pending
}

fn walk_closing(
    graph: &OwnershipGraph,
    node: &AgentLifetimeId,
    seen: &mut HashSet<AgentLifetimeId>,
    pending: &mut Vec<AgentLifetimeId>,
) {
    if !seen.insert(node.clone()) {
        return;
    }
    if graph.lifetime_state(node) == Some(LifetimeState::Closing) {
        pending.push(node.clone());
    }
    let mut cursor = None;
    while let Ok(page) = graph.children_page(node, cursor.as_ref(), MAX_READ_PAGE) {
        let next = page.next.clone();
        for child in page.children {
            walk_closing(graph, &child.lifetime, seen, pending);
        }
        cursor = next;
        if cursor.is_none() {
            break;
        }
    }
}

fn digest_matches(graph: &OwnershipGraph, request: &SpawnRequestId, digest: &TaskDigest) -> bool {
    graph
        .snapshot()
        .spawns
        .into_iter()
        .any(|row| &row.binding.request_id == request && &row.binding.task_digest == digest)
}

fn origin_matches(graph: &OwnershipGraph, request: &SpawnRequestId, origin: &SpawnOrigin) -> bool {
    graph
        .snapshot()
        .spawns
        .into_iter()
        .any(|row| &row.binding.request_id == request && &row.binding.origin == origin)
}

fn model_matches(
    graph: &OwnershipGraph,
    request: &SpawnRequestId,
    model: &Option<nessa_agent_domain::agent_execution::subagents::ModelChoice>,
) -> bool {
    graph
        .snapshot()
        .spawns
        .into_iter()
        .any(|row| &row.binding.request_id == request && &row.binding.model == model)
}

fn task_digest(task: &str) -> Result<TaskDigest, OwnershipError> {
    let hash = Sha256::digest(task.as_bytes());
    TaskDigest::new(HEXLOWER.encode(&hash))
}

pub(super) fn mint_lifetime() -> AgentLifetimeId {
    AgentLifetimeId::new(format!("life-{}", Uuid::new_v4().simple())).expect("lifetime id")
}

fn mint_session() -> SessionId {
    SessionId::new(format!("sess-{}", Uuid::new_v4().simple())).expect("session id")
}

pub(super) fn mint_close() -> CloseOperationId {
    CloseOperationId::new(format!("close-{}", Uuid::new_v4().simple())).expect("close id")
}

async fn await_watch(
    receiver: &mut watch::Receiver<Option<Result<SpawnReceipt, OwnershipFailure>>>,
) -> Result<SpawnReceipt, OwnershipFailure> {
    loop {
        if let Some(result) = receiver.borrow().clone() {
            return result;
        }
        if receiver.changed().await.is_err() {
            return Err(OwnershipFailure::Incomplete);
        }
    }
}

fn to_agent(error: OwnershipFailure) -> AgentError {
    AgentError::InvalidInput(error.to_string())
}

fn host_actor(actor: &ActionContext) -> Result<HostActor, AgentError> {
    HostActor::new(actor.principal_id(), actor.surface_id(), actor.request_id())
        .map_err(|error| AgentError::InvalidInput(error.to_string()))
}

#[async_trait]
impl OwnedLifetime for LifetimeGate {
    fn cleanup_scope(&self) -> Option<OwnedCleanupScope> {
        let shared = self.inner.upgrade()?;
        shared.with_graph(|graph| {
            if !shared
                .gates
                .lock()
                .expect("lifetime gates")
                .get(&self.lifetime)
                .is_some_and(|gate| std::ptr::eq(gate.as_ref(), self))
            {
                return None;
            }
            cleanup_scope(graph, &self.lifetime)
        })
    }
    fn admission_scope(&self) -> Arc<Mutex<()>> {
        Arc::clone(&self.scope)
    }

    fn seal(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.sealed)
    }

    fn seal_for_disposal(&self) {
        let Some(shared) = self.inner.upgrade() else {
            return;
        };
        let Ok(evidence) = shared.seal_now(
            &self.lifetime,
            mint_close(),
            LifetimeCause::OwnerDisposed,
            Initiator::Runtime,
        ) else {
            return;
        };
        shared.start_close(self.lifetime.clone(), true, evidence);
    }

    async fn seal_for_host(&self, actor: &ActionContext) -> Result<(), AgentError> {
        let shared = self.inner.upgrade().ok_or(AgentError::Closed)?;
        let evidence = shared
            .seal_now(
                &self.lifetime,
                mint_close(),
                LifetimeCause::HostClose,
                Initiator::Host(host_actor(actor)?),
            )
            .map_err(to_agent)?;
        shared.start_close(self.lifetime.clone(), true, evidence);
        // Host attachment cleanup follows immediately; the owned generation
        // retains intent publication and later reports its exact outcome on join.
        Ok(())
    }

    async fn note_attachment(&self, released: bool, evidence_acknowledged: bool) {
        let Some(shared) = self.inner.upgrade() else {
            return;
        };
        let mut installed_release = false;
        let owner = shared.with_graph(|graph| {
            // Quiescent restoration replaces gates. An old capability cannot
            // publish into, or hand off a phase of, the reconstructed lifetime.
            if !shared
                .gates
                .lock()
                .expect("lifetime gates")
                .get(&self.lifetime)
                .is_some_and(|current| std::ptr::eq(current.as_ref(), self))
            {
                return None;
            }
            let owner = graph.close_owner(&self.lifetime)?;
            let operation = graph.close_operation(&owner)?.clone();
            if self.attachment_only.load(Ordering::Acquire) {
                let report = super::ResourceReport {
                    physical: if released {
                        PhysicalFact::Released
                    } else {
                        PhysicalFact::Failed
                    },
                    evidence: if evidence_acknowledged {
                        EvidenceFact::Acknowledged
                    } else {
                        EvidenceFact::Failed
                    },
                };
                let installed = shared
                    .install_report_on_graph(graph, &owner, &operation, &self.lifetime, report)
                    .is_ok();
                installed_release = installed && released;
            }
            Some(owner)
        });
        if installed_release {
            shared.release_slot(&self.lifetime);
        }
        if let Some(owner) = owner {
            // No graph lock while acquiring drains: registration takes them in
            // the opposite order. A descendant cannot release its ancestor's
            // still-running external attachment phase.
            if owner == self.lifetime {
                if let Some(drain) = shared.drains.lock().expect("close drains").get(&owner) {
                    drain.external.store(false, Ordering::Release);
                }
            }
            // The actual resource close may be waiting for this callback.
            // Hand off and notify; do not await that close here.
            let _ = shared.start_drain(owner, false);
        }
        shared.notify.notify_waiters();
    }

    async fn join_descendants(&self) -> Result<(), AgentError> {
        let shared = self.inner.upgrade().ok_or(AgentError::Closed)?;
        contain_caller_wake(
            format!("owned gate join {}", self.lifetime.as_str()),
            shared.wait_drain(&self.lifetime),
        )
        .await
        .map_err(to_agent)
    }
}

fn stored_parent(graph: &OwnershipGraph, request: &SpawnRequestId) -> Option<AgentLifetimeId> {
    graph
        .snapshot()
        .spawns
        .into_iter()
        .find_map(|row| (row.binding.request_id == *request).then_some(row.binding.parent_lifetime))
}

#[cfg(all(test, unix))]
mod process_cleanup {
    use super::{CloseCommand, OwnershipCoordinator, OwnershipDependencies, SpawnCommand};
    use crate::agent_execution::subagents::{
        ChildFactory, ChildResources, InitialSubmit, LiveCapacity, MemoryOwnershipStore,
        OwnershipAudit, PortFailure, PrepareFailure, PrepareRequest, PreparedChild, ResourceReport,
    };
    use async_trait::async_trait;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    use nessa_agent_domain::agent_execution::subagents::{
        ApprovalPolicy, EvidenceFact, HostActor, Initiator, LifetimeCause, OwnershipEvidence,
        PhysicalFact, PolicyRead, SpawnOrigin, SpawnRequestId, TaskReceiptId,
    };
    use std::os::unix::process::CommandExt;
    use std::process::Command;
    use std::sync::{
        atomic::{AtomicBool, Ordering as AtomicOrdering},
        Arc, Mutex,
    };

    struct GroupProcess {
        pid: i32,
        released: AtomicBool,
    }

    #[async_trait]
    impl ChildResources for GroupProcess {
        async fn close(&self, _cause: &LifetimeCause, _initiator: &Initiator) -> ResourceReport {
            unsafe {
                libc::kill(-(self.pid), libc::SIGKILL);
                let mut status = 0;
                libc::waitpid(self.pid, &mut status, 0);
            }
            let alive = unsafe { libc::kill(self.pid, 0) } == 0;
            self.released.store(!alive, AtomicOrdering::SeqCst);
            ResourceReport {
                physical: if alive {
                    PhysicalFact::Failed
                } else {
                    PhysicalFact::Released
                },
                evidence: EvidenceFact::Acknowledged,
            }
        }
    }

    struct ProcessFactory {
        child: Mutex<Option<Arc<GroupProcess>>>,
    }

    #[async_trait]
    impl ChildFactory for ProcessFactory {
        async fn prepare(&self, request: PrepareRequest) -> Result<PreparedChild, PrepareFailure> {
            let mut command = Command::new("sleep");
            command.arg("30");
            unsafe {
                command.pre_exec(|| {
                    if libc::setpgid(0, 0) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
            let child = command.spawn().expect("sleep");
            let process = Arc::new(GroupProcess {
                pid: child.id() as i32,
                released: AtomicBool::new(false),
            });
            // Leak the Child handle so dropping it does not kill ahead of the close.
            std::mem::forget(child);
            *self.child.lock().expect("process") = Some(Arc::clone(&process));
            let _ = request;
            Ok(PreparedChild {
                resources: process,
                submit: Arc::new(OnceSubmit),
            })
        }
    }

    struct OnceSubmit;

    #[async_trait]
    impl InitialSubmit for OnceSubmit {
        async fn submit(
            &self,
            _task: &str,
            _request: &SpawnRequestId,
        ) -> Result<TaskReceiptId, PortFailure> {
            Ok(TaskReceiptId::new("process-receipt").expect("receipt"))
        }
    }

    struct AcceptAudit;

    #[async_trait]
    impl OwnershipAudit for AcceptAudit {
        async fn record(&self, evidence: &OwnershipEvidence) -> Result<(), PortFailure> {
            let _ = evidence;
            Ok(())
        }
    }

    struct ReleasedRoot;

    #[async_trait]
    impl ChildResources for ReleasedRoot {
        async fn close(&self, _cause: &LifetimeCause, _initiator: &Initiator) -> ResourceReport {
            ResourceReport {
                physical: PhysicalFact::Released,
                evidence: EvidenceFact::Acknowledged,
            }
        }
    }

    #[tokio::test]
    async fn parent_close_kills_the_child_process_group() {
        physical_child_cleanup(false).await;
    }

    #[tokio::test]
    async fn parent_close_kills_the_prepared_child_process_group() {
        physical_child_cleanup(true).await;
    }

    async fn physical_child_cleanup(prepare_only: bool) {
        let factory = Arc::new(ProcessFactory {
            child: Mutex::new(None),
        });
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: Arc::new(MemoryOwnershipStore::new()),
            audit: Arc::new(AcceptAudit),
            factory: factory.clone(),
            room: Arc::new(LiveCapacity::new(4)),
        });
        let root = coordinator
            .open_root(SessionId::new("root-session").unwrap(), Initiator::Runtime)
            .await
            .unwrap();
        coordinator
            .bind_resources(root.clone(), Arc::new(ReleasedRoot))
            .unwrap();
        let command = SpawnCommand {
            parent: root.clone(),
            request_id: SpawnRequestId::new("proc-req").unwrap(),
            task: "sleep".to_owned(),
            policy: PolicyRead::Committed(
                ApprovalPolicy::new("read-only", "ask", "rev-1").unwrap(),
            ),
            child_supports_policy: true,
            model: None,
            origin: SpawnOrigin::Host(HostActor::new("person", "desktop", "spawn").unwrap()),
        };
        if prepare_only {
            coordinator
                .prepare_child(command, SessionId::new("prepared-process").unwrap())
                .await
                .unwrap();
        } else {
            coordinator.spawn(command).await.unwrap();
        }
        let process = factory.child.lock().expect("process").clone().unwrap();
        assert_eq!(unsafe { libc::kill(process.pid, 0) }, 0);
        coordinator
            .end_lifetime(CloseCommand {
                lifetime: root,
                cause: LifetimeCause::HostClose,
                initiator: Initiator::Runtime,
                external_attachment: false,
                timeout: None,
            })
            .await
            .unwrap();
        assert!(process.released.load(AtomicOrdering::SeqCst));
        assert_ne!(unsafe { libc::kill(process.pid, 0) }, 0);
    }
}

async fn wait_generation(
    mut receiver: watch::Receiver<Option<Result<(), OwnershipFailure>>>,
) -> Result<(), OwnershipFailure> {
    loop {
        if let Some(result) = receiver.borrow().clone() {
            return result;
        }
        if receiver.changed().await.is_err() {
            return Err(OwnershipFailure::Incomplete);
        }
    }
}

#[cfg(test)]
mod lifetime_races {
    use super::{
        CleanupOwner, CloseCommand, OwnershipCoordinator, OwnershipDependencies, OwnershipFailure,
        PublishPause, SpawnCommand,
    };
    use crate::agent_execution::subagents::{
        ChildFactory, ChildResources, InitialSubmit, LiveCapacity, MemoryOwnershipStore,
        OwnershipAudit, OwnershipStore, PortFailure, PrepareFailure, PrepareRequest, PreparedChild,
        ResourceReport,
    };
    use async_trait::async_trait;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    use nessa_agent_domain::agent_execution::subagents::{
        AgentLifetimeId, ApprovalPolicy, EvidenceFact, HostActor, Initiator, KnownMilestone,
        LifetimeCause, LifetimeState, OwnershipError, OwnershipEvidence, PhysicalFact, PolicyRead,
        SpawnOrigin, SpawnProgress, SpawnRequestId, TaskReceiptId,
    };
    use std::{
        future::Future,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc, Mutex,
        },
        task::{Context, Poll, Waker},
        time::Duration,
    };
    use tokio::sync::Notify;

    struct AcceptAudit;

    #[async_trait]
    impl OwnershipAudit for AcceptAudit {
        async fn record(&self, _evidence: &OwnershipEvidence) -> Result<(), PortFailure> {
            Ok(())
        }
    }

    struct Released;

    #[async_trait]
    impl ChildResources for Released {
        async fn close(&self, _cause: &LifetimeCause, _initiator: &Initiator) -> ResourceReport {
            ResourceReport {
                physical: PhysicalFact::Released,
                evidence: EvidenceFact::Acknowledged,
            }
        }
    }

    struct Holding {
        closes: AtomicUsize,
        hold: Arc<Notify>,
    }

    #[async_trait]
    impl ChildResources for Holding {
        async fn close(&self, _cause: &LifetimeCause, _initiator: &Initiator) -> ResourceReport {
            self.closes.fetch_add(1, Ordering::SeqCst);
            self.hold.notified().await;
            ResourceReport {
                physical: PhysicalFact::Released,
                evidence: EvidenceFact::Acknowledged,
            }
        }
    }

    struct OnceFactory {
        resources: Arc<Holding>,
    }

    #[async_trait]
    impl ChildFactory for OnceFactory {
        async fn prepare(&self, _request: PrepareRequest) -> Result<PreparedChild, PrepareFailure> {
            Ok(PreparedChild {
                resources: Arc::clone(&self.resources) as Arc<dyn ChildResources>,
                submit: Arc::new(OnceSubmit),
            })
        }
    }

    struct OnceSubmit;

    #[async_trait]
    impl InitialSubmit for OnceSubmit {
        async fn submit(
            &self,
            _task: &str,
            _request: &SpawnRequestId,
        ) -> Result<TaskReceiptId, PortFailure> {
            Ok(TaskReceiptId::new("receipt").expect("receipt"))
        }
    }

    #[tokio::test]
    async fn cleanup_scope_requires_current_gate_and_rejects_closed_targets() {
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: Arc::new(MemoryOwnershipStore::new()),
            audit: Arc::new(AcceptAudit),
            factory: Arc::new(OnceFactory {
                resources: Arc::new(Holding {
                    closes: AtomicUsize::new(0),
                    hold: Arc::new(Notify::new()),
                }),
            }),
            room: Arc::new(LiveCapacity::new(4)),
        });
        let session = SessionId::new("cleanup-scope-session").unwrap();
        let root = coordinator
            .open_root(session.clone(), Initiator::Runtime)
            .await
            .unwrap();
        let original = coordinator.participation(&root).unwrap();
        let scope = original
            .cleanup_scope()
            .expect("actual SDK cleanup may precede graph close");
        assert_eq!(scope.lifetime(), &root);
        assert_eq!(scope.session(), &session);
        let retained = coordinator
            .inner
            .gates
            .lock()
            .unwrap()
            .remove(&root)
            .unwrap();
        assert!(
            original.cleanup_scope().is_none(),
            "revoked installation cannot publish cleanup proof"
        );
        coordinator.inner.remember(
            Arc::downgrade(&coordinator.inner),
            root.clone(),
            false,
            CleanupOwner::Attachment,
        );
        let replacement = coordinator.participation(&root).unwrap();
        assert!(replacement.cleanup_scope().is_some());
        assert!(
            original.cleanup_scope().is_none(),
            "matching target attributes cannot replace gate identity"
        );
        coordinator
            .bind_resources(root.clone(), Arc::new(Released))
            .unwrap();
        coordinator
            .end_lifetime(CloseCommand {
                lifetime: root.clone(),
                cause: LifetimeCause::HostClose,
                initiator: Initiator::Host(
                    HostActor::new("person", "desktop", "close-scope").unwrap(),
                ),
                external_attachment: false,
                timeout: None,
            })
            .await
            .unwrap();
        assert!(replacement.cleanup_scope().is_none());
        assert!(coordinator.cleanup_scope(&root).is_none());
        drop(retained);
    }

    fn command(parent: AgentLifetimeId) -> SpawnCommand {
        SpawnCommand {
            parent,
            request_id: SpawnRequestId::new("child").unwrap(),
            task: "draft".to_owned(),
            policy: PolicyRead::Committed(
                ApprovalPolicy::new("read-only", "ask", "rev-1").unwrap(),
            ),
            child_supports_policy: true,
            model: None,
            origin: SpawnOrigin::Host(HostActor::new("person", "desktop", "spawn").unwrap()),
        }
    }

    struct RecordingReleased {
        closes: AtomicUsize,
        causes: Mutex<Vec<LifetimeCause>>,
    }

    #[async_trait]
    impl ChildResources for RecordingReleased {
        async fn close(&self, cause: &LifetimeCause, initiator: &Initiator) -> ResourceReport {
            assert_eq!(initiator, &Initiator::Runtime);
            self.closes.fetch_add(1, Ordering::SeqCst);
            self.causes.lock().unwrap().push(cause.clone());
            ResourceReport {
                physical: PhysicalFact::Released,
                evidence: EvidenceFact::Acknowledged,
            }
        }
    }

    async fn unclaimed_root_at_absence_boundary() -> (
        OwnershipCoordinator,
        Arc<MemoryOwnershipStore>,
        AgentLifetimeId,
        Arc<PublishPause>,
    ) {
        let store = Arc::new(MemoryOwnershipStore::new());
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: store.clone(),
            audit: Arc::new(AcceptAudit),
            factory: Arc::new(OnceFactory {
                resources: Arc::new(Holding {
                    closes: AtomicUsize::new(0),
                    hold: Arc::new(Notify::new()),
                }),
            }),
            room: Arc::new(LiveCapacity::new(4)),
        });
        let pause = Arc::new(PublishPause {
            entered: Notify::new(),
            release: Notify::new(),
        });
        *coordinator.inner.absence_pause.lock().unwrap() = Some(pause.clone());
        let mut opening = Box::pin(coordinator.open_root(
            SessionId::new("binding-between-inspections").unwrap(),
            Initiator::Runtime,
        ));
        assert!(matches!(
            opening
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        let root = nessa_timer::clock::timeout(Duration::from_secs(3), async {
            loop {
                if let Some(row) = store.read().await.unwrap().lifetimes.first() {
                    break row.lifetime_id.clone();
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("owned admission queued its unclaimed delivery");
        drop(opening);
        nessa_timer::clock::timeout(Duration::from_secs(3), pause.entered.notified())
            .await
            .expect("unclaimed reconciliation reached speculative absence boundary");
        assert_eq!(
            coordinator.lifetime_state(&root),
            Some(LifetimeState::Closing)
        );
        assert_eq!(
            coordinator.close_cause(&root),
            Some(LifetimeCause::OwnerDisposed)
        );
        assert!(!coordinator.inner.bound.lock().unwrap().contains(&root));
        assert!(!coordinator
            .inner
            .absence_claimed
            .lock()
            .unwrap()
            .contains(&root));
        (coordinator, store, root, pause)
    }

    #[tokio::test]
    async fn row_22_binding_between_absence_inspections_is_drained_without_caller_retry() {
        let (coordinator, store, root, pause) = unclaimed_root_at_absence_boundary().await;
        let owner = Arc::new(RecordingReleased {
            closes: AtomicUsize::new(0),
            causes: Mutex::new(Vec::new()),
        });
        coordinator
            .bind_resources(root.clone(), owner.clone())
            .unwrap();
        pause.release.notify_one();
        // Observe the original owned drain; no end_lifetime call starts a retry.
        let result = nessa_timer::clock::timeout(
            Duration::from_secs(3),
            coordinator.inner.wait_drain(&root),
        )
        .await
        .expect("original unclaimed-root drain finished");
        assert_eq!(
            result,
            Ok(()),
            "accepted cleanup owner must stay owned by the original drain"
        );
        assert_eq!(owner.closes.load(Ordering::SeqCst), 1);
        assert_eq!(
            *owner.causes.lock().unwrap(),
            vec![LifetimeCause::OwnerDisposed]
        );
        assert_eq!(
            coordinator.lifetime_state(&root),
            Some(LifetimeState::Closed)
        );
        let snapshot = store.read().await.unwrap();
        assert_eq!(snapshot.lifetimes[0].lifetime_id, root);
        assert_eq!(snapshot.lifetimes[0].state, LifetimeState::Closed);
        assert_eq!(snapshot.settlements[0].physical, PhysicalFact::Released);
        assert_eq!(snapshot.settlements[0].evidence, EvidenceFact::Acknowledged);
        assert!(!coordinator
            .inner
            .absence_claimed
            .lock()
            .unwrap()
            .contains(&root));
    }

    #[tokio::test]
    async fn row_22_gate_between_absence_inspections_retains_closing_incomplete() {
        let (coordinator, store, root, pause) = unclaimed_root_at_absence_boundary().await;
        let gate = coordinator
            .participation(&root)
            .expect("legal Closing gate handoff");
        assert!(gate.is_sealed());
        pause.release.notify_one();
        let result = nessa_timer::clock::timeout(
            Duration::from_secs(3),
            coordinator.inner.wait_drain(&root),
        )
        .await
        .expect("gate-only owned drain finished");
        assert_eq!(result, Err(OwnershipFailure::Incomplete));
        assert_eq!(
            coordinator.lifetime_state(&root),
            Some(LifetimeState::Closing)
        );
        let snapshot = store.read().await.unwrap();
        assert_eq!(snapshot.lifetimes[0].state, LifetimeState::Closing);
        assert!(snapshot.settlements.is_empty());
        assert!(!coordinator
            .inner
            .absence_claimed
            .lock()
            .unwrap()
            .contains(&root));
    }

    #[tokio::test]
    async fn row_37_retained_root_is_sealed_at_the_admission_scope_boundary() {
        let resources = Arc::new(Holding {
            closes: AtomicUsize::new(0),
            hold: Arc::new(Notify::new()),
        });
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: Arc::new(MemoryOwnershipStore::new()),
            audit: Arc::new(AcceptAudit),
            factory: Arc::new(OnceFactory {
                resources: Arc::clone(&resources),
            }),
            room: Arc::new(LiveCapacity::new(4)),
        });
        let session = SessionId::new("uncertain-root").unwrap();
        let root = AgentLifetimeId::new("uncertain-root-id").unwrap();
        coordinator.inner.with_graph(|graph| {
            let _ = graph
                .open_root(session.clone(), root.clone(), Initiator::Runtime)
                .unwrap();
            coordinator.inner.remember(
                Arc::downgrade(&coordinator.inner),
                root.clone(),
                false,
                CleanupOwner::Attachment,
            );
        });
        assert_eq!(coordinator.active_root_for_session(&session), None);

        // This is the first scope boundary after conservative retention. No
        // audit/store await or drain is needed to revoke attachment authority.
        let _ = coordinator.inner.retain_and_seal_root(&root).unwrap();
        coordinator.inner.with_graph(|graph| {
            assert_eq!(graph.lifetime_state(&root), Some(LifetimeState::Closing));
            assert!(coordinator
                .inner
                .publication
                .lock()
                .unwrap()
                .lifetime_eligible(graph, &root));
            assert_eq!(
                graph.close_cause(&root),
                Some(&LifetimeCause::OwnerDisposed)
            );
            assert!(coordinator.inner.seals.lock().unwrap()[&root].load(Ordering::Acquire));
        });
        assert_eq!(
            coordinator.active_root_for_session(&session),
            Some(root.clone())
        );
        let gate = coordinator.participation(&root).unwrap();
        assert!(gate.seal().load(Ordering::Acquire));
        assert_eq!(
            coordinator.spawn(command(root.clone())).await,
            Err(OwnershipFailure::Domain(OwnershipError::ParentClosing))
        );
        assert!(coordinator
            .inner
            .with_graph(|graph| graph.snapshot().spawns.is_empty()));
        assert_eq!(resources.closes.load(Ordering::SeqCst), 0);

        // Closing still accepts an actual cleanup owner; retention never
        // manufactures absence, and repeated sealing preserves the first cause.
        coordinator
            .bind_resources(root.clone(), Arc::new(Released))
            .unwrap();
        let _ = coordinator.inner.retain_and_seal_root(&root).unwrap();
        coordinator.inner.with_graph(|graph| {
            assert_eq!(
                graph.close_cause(&root),
                Some(&LifetimeCause::OwnerDisposed)
            );
            assert!(coordinator
                .inner
                .resources
                .lock()
                .unwrap()
                .contains_key(&root));
        });
    }

    #[tokio::test]
    async fn row_38_error_revocation_joins_preserve_first_cause_and_actual_gates_without_new_evidence(
    ) {
        let hold = Arc::new(Notify::new());
        let resources = Arc::new(Holding {
            closes: AtomicUsize::new(0),
            hold: hold.clone(),
        });
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: Arc::new(MemoryOwnershipStore::new()),
            audit: Arc::new(AcceptAudit),
            factory: Arc::new(OnceFactory {
                resources: resources.clone(),
            }),
            room: Arc::new(LiveCapacity::new(4)),
        });
        let root = coordinator
            .open_root(SessionId::new("join-root").unwrap(), Initiator::Runtime)
            .await
            .unwrap();
        let child = coordinator.spawn(command(root)).await.unwrap().child;
        let gate = coordinator.participation(&child).unwrap();
        let first = coordinator
            .inner
            .seal_now(
                &child,
                super::mint_close(),
                LifetimeCause::HostClose,
                Initiator::Runtime,
            )
            .unwrap();
        coordinator.inner.persist_evidence(&first).await.unwrap();
        assert!(coordinator.inner.revoke_child(&child).is_none());
        coordinator.inner.persist_revocation(None).await;
        assert!(gate.is_sealed());
        assert_eq!(
            coordinator.close_cause(&child),
            Some(LifetimeCause::HostClose)
        );
        assert_eq!(
            coordinator.lifetime_state(&child),
            Some(LifetimeState::Closing)
        );
        assert_eq!(resources.closes.load(Ordering::SeqCst), 0);
        hold.notify_one();
        coordinator
            .end_lifetime(CloseCommand {
                lifetime: child.clone(),
                cause: LifetimeCause::TerminalFailure,
                initiator: Initiator::Runtime,
                external_attachment: false,
                timeout: None,
            })
            .await
            .unwrap();
        assert_eq!(resources.closes.load(Ordering::SeqCst), 1);
        assert_eq!(
            coordinator.lifetime_state(&child),
            Some(LifetimeState::Closed)
        );
        assert!(coordinator.inner.revoke_child(&child).is_none());
        assert!(gate.is_sealed());
        assert_eq!(
            coordinator.close_cause(&child),
            Some(LifetimeCause::HostClose)
        );
    }

    #[tokio::test]
    async fn an_older_snapshot_does_not_replace_a_newer_seal() {
        let store = Arc::new(MemoryOwnershipStore::new());
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: Arc::clone(&store) as Arc<dyn crate::agent_execution::subagents::OwnershipStore>,
            audit: Arc::new(AcceptAudit),
            factory: Arc::new(OnceFactory {
                resources: Arc::new(Holding {
                    closes: AtomicUsize::new(0),
                    hold: Arc::new(Notify::new()),
                }),
            }),
            room: Arc::new(LiveCapacity::new(4)),
        });
        let pause = Arc::new(PublishPause {
            entered: Notify::new(),
            release: Notify::new(),
        });
        coordinator.pause_next_snapshot_write(Arc::clone(&pause));
        let opening = {
            let coordinator = coordinator.clone();
            tokio::spawn(async move {
                coordinator
                    .open_root(
                        SessionId::new("root-session").unwrap(),
                        Initiator::Host(HostActor::new("person", "desktop", "open").unwrap()),
                    )
                    .await
            })
        };
        pause.entered.notified().await;
        let root = coordinator
            .inner
            .with_graph(|graph| graph.snapshot().lifetimes[0].lifetime_id.clone());
        coordinator
            .bind_resources(root.clone(), Arc::new(Released))
            .unwrap();
        coordinator
            .end_lifetime(CloseCommand {
                lifetime: root.clone(),
                cause: LifetimeCause::HostClose,
                initiator: Initiator::Host(HostActor::new("person", "desktop", "close").unwrap()),
                external_attachment: false,
                timeout: None,
            })
            .await
            .unwrap();
        pause.release.notify_one();
        opening.await.unwrap().unwrap();
        let stored = store.read().await.unwrap();
        let row = stored
            .lifetimes
            .iter()
            .find(|row| row.lifetime_id == root)
            .expect("root row");
        assert_eq!(row.state, LifetimeState::Closed);
        assert_eq!(row.cause, Some(LifetimeCause::HostClose));
    }

    #[tokio::test]
    async fn row_30_already_safety_reconciliation_still_writes_current_fact() {
        let store = Arc::new(MemoryOwnershipStore::new());
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: store.clone(),
            audit: Arc::new(AcceptAudit),
            factory: Arc::new(OnceFactory {
                resources: Arc::new(Holding {
                    closes: AtomicUsize::new(0),
                    hold: Arc::new(Notify::new()),
                }),
            }),
            room: Arc::new(LiveCapacity::new(4)),
        });
        let root = coordinator
            .open_root(SessionId::new("root-session").unwrap(), Initiator::Runtime)
            .await
            .unwrap();
        let request = command(root);
        coordinator.spawn(request.clone()).await.unwrap();
        let safety = SpawnProgress::Unconfirmed {
            known: KnownMilestone::TaskAdmitted {
                receipt: TaskReceiptId::new("receipt").unwrap(),
            },
        };
        coordinator.inner.with_graph(|graph| {
            let _ = graph
                .advance_spawn(&request.request_id, safety.clone())
                .unwrap();
        });
        coordinator
            .inner
            .mark_unconfirmed(&request.request_id)
            .await;
        assert_eq!(store.read().await.unwrap().spawns[0].progress, safety);
    }

    #[tokio::test]
    async fn overlapping_closes_share_one_drain() {
        let hold = Arc::new(Notify::new());
        let resources = Arc::new(Holding {
            closes: AtomicUsize::new(0),
            hold: Arc::clone(&hold),
        });
        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
            store: Arc::new(MemoryOwnershipStore::new()),
            audit: Arc::new(AcceptAudit),
            factory: Arc::new(OnceFactory {
                resources: Arc::clone(&resources),
            }),
            room: Arc::new(LiveCapacity::new(4)),
        });
        coordinator.require_drain_exclusion();
        let root = coordinator
            .open_root(SessionId::new("root-session").unwrap(), Initiator::Runtime)
            .await
            .unwrap();
        coordinator
            .bind_resources(root.clone(), Arc::new(Released))
            .unwrap();
        coordinator.spawn(command(root.clone())).await.unwrap();
        let first = {
            let coordinator = coordinator.clone();
            let root = root.clone();
            tokio::spawn(async move {
                coordinator
                    .end_lifetime(CloseCommand {
                        lifetime: root,
                        cause: LifetimeCause::HostClose,
                        initiator: Initiator::Host(
                            HostActor::new("person", "desktop", "first").unwrap(),
                        ),
                        external_attachment: false,
                        timeout: None,
                    })
                    .await
            })
        };
        let second = {
            let coordinator = coordinator.clone();
            let root = root.clone();
            tokio::spawn(async move {
                coordinator
                    .end_lifetime(CloseCommand {
                        lifetime: root,
                        cause: LifetimeCause::Deletion,
                        initiator: Initiator::Host(
                            HostActor::new("person", "desktop", "second").unwrap(),
                        ),
                        external_attachment: false,
                        timeout: None,
                    })
                    .await
            })
        };
        nessa_timer::clock::timeout(std::time::Duration::from_secs(5), async {
            while resources.closes.load(Ordering::SeqCst) == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("child close started");
        assert_eq!(resources.closes.load(Ordering::SeqCst), 1);
        hold.notify_one();
        nessa_timer::clock::timeout(std::time::Duration::from_secs(5), first)
            .await
            .expect("first close")
            .unwrap()
            .unwrap();
        nessa_timer::clock::timeout(std::time::Duration::from_secs(5), second)
            .await
            .expect("second close")
            .unwrap()
            .unwrap();
        assert_eq!(resources.closes.load(Ordering::SeqCst), 1);
    }
}
