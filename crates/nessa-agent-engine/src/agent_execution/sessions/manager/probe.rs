//! One session manager driven over a storage lease from another crate's tests.
//!
//! A store's tests check what the manager's message saves leave in that store.
//! They need a manager that already holds a conversation, and nothing outside
//! this module can assemble one. Only builds with `test-support` have it.
use super::{
    AttachmentLease, Continuation, Evidence, PendingMessageCommit, SessionManager,
    SessionSaveGeneration, SessionSaveUnit, SessionSnapshot, SessionStorageLease, StorageError,
};
use crate::agent_execution::{executions::ExecutionEvent, sessions::RuntimeMessageCommitClock};
use nessa_agent_domain::agent_execution::{executions::ExecutionId, sessions::SessionId};
use nessa_agent_ports::host_context::NoHostContext;
use std::{
    collections::HashMap,
    sync::{atomic::AtomicBool, Arc, OnceLock, RwLock},
    time::Duration,
};
use tokio::sync::Mutex;

/// A session manager over a caller's storage lease, on the running clock.
pub struct SessionManagerProbe(SessionManager);

/// What the manager holds between saves.
pub struct ProbedEvidence {
    /// How many decision batches wait for a save.
    pub pending: usize,
    /// The state with every decision applied.
    pub observed: Option<SessionSnapshot>,
    /// The state storage has acknowledged.
    pub committed: Option<SessionSnapshot>,
    /// The save generation a message save is waiting to use.
    pub message_commit: Option<SessionSaveGeneration>,
}

impl SessionManagerProbe {
    /// A manager whose storage acknowledged `committed` at `generation`, with
    /// `pending` applied after it. Pending output is due for a save at once.
    ///
    /// # Panics
    ///
    /// When `committed` does not validate, or `pending` does not follow it.
    pub fn resume(
        id: SessionId,
        lease: Arc<dyn SessionStorageLease>,
        generation: SessionSaveGeneration,
        committed: SessionSnapshot,
        pending: Vec<SessionSaveUnit>,
    ) -> Self {
        let mut evidence = Evidence {
            observed: Continuation::restore(Some(committed)).expect("a valid committed state"),
            message_commit: (!pending.is_empty()).then(|| PendingMessageCommit {
                generation: generation.clone(),
                deadline: Duration::ZERO,
                bytes: 1,
                retained_bytes: 1,
                count: 1,
            }),
            save_generation: Some(generation),
            ..Evidence::default()
        };
        for unit in pending {
            evidence
                .record(unit.changes().to_vec())
                .expect("a pending batch follows the committed state");
        }
        Self(SessionManager {
            tasks: tokio::sync::watch::Sender::new(()),
            host: Arc::new(NoHostContext),
            id,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            storage_lease: lease,
            evidence: Arc::new(Mutex::new(evidence)),
            dispatched: RwLock::new(HashMap::new()),
            attachment: Arc::new(AttachmentLease::empty()),
            open_fresh_context: AtomicBool::new(false),
            handoff: std::sync::Mutex::new(None),
            shown_artifacts: OnceLock::new(),
            turn_offers: OnceLock::new(),
            expected: std::sync::Mutex::new(None),
            snapshot_clones: std::sync::atomic::AtomicUsize::new(0),
        })
    }

    /// Let `id` report output.
    pub fn begin_dispatch(&self, id: &ExecutionId) {
        self.0.begin_dispatch(id);
    }

    /// Record one provider event.
    pub async fn event(&self, event: ExecutionEvent) -> Result<(), StorageError> {
        self.0.event(event).await
    }

    /// Wait until the pending message save is due, and return its generation.
    /// None when no message waits.
    pub async fn message_commit_due(&self) -> Option<SessionSaveGeneration> {
        let (generation, deadline) = self.0.pending_message_deadline().await?;
        self.0.wait_for_message_deadline(deadline).await;
        Some(generation)
    }

    /// Save the messages that wait on `generation`, if they are due.
    pub async fn flush_due_messages(
        &self,
        generation: SessionSaveGeneration,
    ) -> Result<(), StorageError> {
        self.0.flush_due_messages(generation).await
    }

    /// Save everything recorded so far.
    pub async fn flush_observed(&self) -> Result<(), StorageError> {
        self.0.flush_observed().await
    }

    /// The state storage has acknowledged.
    pub async fn snapshot(&self) -> Option<SessionSnapshot> {
        self.0.snapshot().await
    }

    /// Read what the manager holds, once no save is using it.
    pub async fn evidence(&self) -> ProbedEvidence {
        let mut evidence = self.0.evidence.lock().await;
        ProbedEvidence {
            pending: evidence.pending.len(),
            observed: evidence.observed().cloned(),
            committed: evidence.committed(),
            message_commit: evidence
                .message_commit
                .as_ref()
                .map(|pending| pending.generation.clone()),
        }
    }
}
