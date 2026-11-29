//! What one governed principal (an installed app) may keep and run, and
//! the fence that ends its work, decided here, where its work takes effect.
//!
//! ```text
//! create / submit (not a replay) ──▶ governed? ── no ──▶ go on
//!     └─ yes ─▶ take the principal's gate, held through the effect
//!               fenced? ───────────────────────────── yes ─▶ PrincipalFenced
//!               PrincipalAdmission::admit(kept, busy) ─ no ─▶ PrincipalLimitReached
//!               go on: the create writes its record, the submit its turn,
//!               and the gate counts the conversation busy from now
//! fence_principal ──▶ take the gate (every admitted effect has landed)
//!                     mark it fenced: nothing more is admitted
//! stop_principal / delete_principal ──▶ each conversation, stopped or
//!                     tombstoned by the service's own stop and delete
//! ```
//!
//! The gate is the one authority on what the principal has at work: a
//! conversation joins it under the gate as its work is admitted, and leaves
//! it only once its own agent shows nothing unsettled. Nothing outside the
//! service counts, waits for a turn to settle, or remembers a delete.
use super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::metadata_target::load_conversation;
use crate::application::share_grants::Reader;
use nessa_auth::application::ports::PortFuture;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::SessionSnapshot;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::OwnedMutexGuard;

/// What a governed principal already has, as one call that could add to it
/// finds it: facts for the decider, not a verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrincipalUsage {
    /// The conversations it keeps.
    pub kept: u64,
    /// Of them, those with work not yet settled: running, or queued.
    pub busy: u64,
    /// The call makes a new conversation.
    pub creates: bool,
    /// The call starts work in a conversation that has none.
    pub starts_work: bool,
}

/// Decides whose work is governed, and how much of it a governed principal
/// may have. Composition binds it; unbound, no principal is governed.
pub trait PrincipalAdmission: Send + Sync {
    /// Whether `principal`'s creates and sends are counted and fenced at all.
    fn governs(&self, principal: &PrincipalId) -> bool;
    /// Whether a call by `caller`, finding `usage`, may go on. `Err` when it
    /// could not be decided, and it does not go on either.
    fn admit<'a>(
        &'a self,
        caller: &'a ConversationCaller,
        usage: PrincipalUsage,
    ) -> PortFuture<'a, bool, ()>;
}

/// One governed principal's gate.
#[derive(Default)]
pub(super) struct Gate {
    fenced: bool,
    /// Its conversations whose work was admitted and has not been seen
    /// settled since. Filled from the catalogue the first time the gate is
    /// used after a start, so work resumed then is counted too.
    busy: HashSet<ConversationId>,
    seeded: bool,
    /// Its conversations created here since the start that the catalogue
    /// may not show yet: a row is listed only once its summary is written,
    /// after the create has answered. Each leaves once listed or deleted.
    created: HashSet<ConversationId>,
}

/// One principal's gate, shared by all its calls.
type SharedGate = Arc<tokio::sync::Mutex<Gate>>;

/// Every governed principal's gate, by organization and principal.
#[derive(Default)]
pub(super) struct Principals {
    admission: std::sync::OnceLock<Arc<dyn PrincipalAdmission>>,
    gates: Mutex<HashMap<(OrganizationId, PrincipalId), SharedGate>>,
}

/// Held through one admitted effect: the gate, and whether the effect's
/// conversation is to be counted busy once it lands.
pub(super) struct Admitted {
    gate: OwnedMutexGuard<Gate>,
}

impl Admitted {
    /// Count `conversation` busy: its work was admitted under this gate.
    pub(super) fn working(&mut self, conversation: &ConversationId) {
        self.gate.busy.insert(conversation.clone());
    }

    /// Count `conversation` kept: its record was written under this gate.
    pub(super) fn created(&mut self, conversation: &ConversationId) {
        self.gate.created.insert(conversation.clone());
    }
}

/// What a governed principal has, for its owner to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrincipalActivity {
    pub kept: u64,
    pub busy: u64,
}

impl ConversationService {
    /// Bind what governs principals' work. A second bind is ignored.
    pub fn bind_principal_admission(&self, admission: Arc<dyn PrincipalAdmission>) {
        let _ = self.inner.principals.admission.set(admission);
    }

    fn principal_gate(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> SharedGate {
        let mut gates = self
            .inner
            .principals
            .gates
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Arc::clone(
            gates
                .entry((organization.clone(), principal.clone()))
                .or_default(),
        )
    }

    /// Admit one create or one fresh submit by `caller`, or refuse it.
    /// `None` when `caller` is not governed. The answer is held until the
    /// effect has landed, so the next call, and a fence, see it.
    /// `conversation` is the one a submit goes to; `None` for a create.
    pub(super) async fn admit_principal(
        &self,
        caller: &ConversationCaller,
        conversation: Option<&ConversationId>,
    ) -> Result<Option<Admitted>, ConversationError> {
        let Some(admission) = self.inner.principals.admission.get().cloned() else {
            return Ok(None);
        };
        if !admission.governs(&caller.principal_id) {
            return Ok(None);
        }
        let mut gate = self
            .principal_gate(&caller.organization_id, &caller.principal_id)
            .lock_owned()
            .await;
        if gate.fenced {
            return Err(ConversationError::PrincipalFenced);
        }
        let busy = self.settle_busy(&mut gate, caller).await?;
        let usage = PrincipalUsage {
            kept: match conversation {
                // Only a create adds one, so only a create needs the count.
                None => self.kept(&mut gate, caller).await?.len() as u64,
                Some(_) => 0,
            },
            busy: busy.len() as u64,
            creates: conversation.is_none(),
            starts_work: conversation.is_some_and(|id| !busy.contains(id)),
        };
        match admission.admit(caller, usage).await {
            Ok(true) => Ok(Some(Admitted { gate })),
            Ok(false) => Err(ConversationError::PrincipalLimitReached),
            Err(()) => Err(ConversationError::Unavailable),
        }
    }

    /// The conversations of `caller`'s principal at work now: what the gate
    /// holds, less each one its agent shows settled.
    async fn settle_busy(
        &self,
        gate: &mut Gate,
        caller: &ConversationCaller,
    ) -> Result<HashSet<ConversationId>, ConversationError> {
        if !gate.seeded {
            gate.busy.extend(self.owned(caller).await?);
            gate.seeded = true;
        }
        let mut busy = HashSet::new();
        for id in std::mem::take(&mut gate.busy) {
            if self.has_work(&id).await {
                busy.insert(id);
            }
        }
        gate.busy.clone_from(&busy);
        Ok(busy)
    }

    /// Whether `id`'s agent, open here now, has work not yet settled.
    async fn has_work(&self, id: &ConversationId) -> bool {
        let Some(live) = self.live(id).await else {
            return false;
        };
        unsettled(live.agent.session_manager().snapshot().await)
    }

    /// Every conversation `caller`'s principal keeps, archived or not, read
    /// a catalogue page at a time. `Err` when a page could not be read to
    /// its end.
    async fn owned(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Vec<ConversationId>, ConversationError> {
        let mut owned = Vec::new();
        for archived in [false, true] {
            let mut cursor = None;
            loop {
                let page = self
                    .inner
                    .listing
                    .observe(
                        &caller.organization_id,
                        &caller.principal_id,
                        archived,
                        cursor,
                        &Reader::Owner,
                    )
                    .await?;
                owned.extend(
                    page.conversations
                        .iter()
                        .map(|listed| listed.conversation.id().clone()),
                );
                if page.complete {
                    break;
                }
                cursor = Some(page.cursor.ok_or(ConversationError::Unavailable)?);
            }
        }
        Ok(owned)
    }

    /// Every conversation `caller`'s principal keeps: what the catalogue
    /// lists, and each created here that it does not list yet and whose
    /// record is still there, undeleted.
    async fn kept(
        &self,
        gate: &mut Gate,
        caller: &ConversationCaller,
    ) -> Result<HashSet<ConversationId>, ConversationError> {
        let mut kept: HashSet<ConversationId> = self.owned(caller).await?.into_iter().collect();
        let mut unlisted = HashSet::new();
        for id in std::mem::take(&mut gate.created) {
            if kept.contains(&id) {
                continue;
            }
            let record = load_conversation(self.inner.metadata.as_ref(), &id).await;
            match record {
                Ok(Some(record))
                    if record.deletion().is_none()
                        && record.allows(&caller.organization_id, &caller.principal_id) =>
                {
                    unlisted.insert(id.clone());
                    kept.insert(id);
                }
                Ok(_) => {}
                Err(error) => {
                    // Not known gone: still counted, and asked again.
                    gate.created.extend(unlisted);
                    gate.created.insert(id);
                    return Err(error);
                }
            }
        }
        gate.created = unlisted;
        Ok(kept)
    }

    /// What `caller`'s principal keeps and has at work now.
    pub async fn principal_activity(
        &self,
        caller: &ConversationCaller,
    ) -> Result<PrincipalActivity, ConversationError> {
        let _admission = self.admit().await?;
        let mut gate = self
            .principal_gate(&caller.organization_id, &caller.principal_id)
            .lock_owned()
            .await;
        let busy = self.settle_busy(&mut gate, caller).await?.len() as u64;
        Ok(PrincipalActivity {
            kept: self.kept(&mut gate, caller).await?.len() as u64,
            busy,
        })
    }

    /// Refuse every create and send of `caller`'s principal from now on,
    /// once every one already admitted has landed: after this, nothing of
    /// its can appear that a stop or a delete would not find. Until
    /// [`Self::unfence_principal`], or this gateway starts again.
    pub async fn fence_principal(&self, caller: &ConversationCaller) {
        self.principal_gate(&caller.organization_id, &caller.principal_id)
            .lock()
            .await
            .fenced = true;
    }

    /// Admit `caller`'s principal's work again: it holds a credential anew.
    pub async fn unfence_principal(&self, caller: &ConversationCaller) {
        self.principal_gate(&caller.organization_id, &caller.principal_id)
            .lock()
            .await
            .fenced = false;
    }

    /// Stop every conversation of `caller`'s principal that has work, as
    /// `caller`: its agent is closed under the submission lock, so a message
    /// on its way finishes landing first and settles on the stopped agent,
    /// and what was queued goes with it. Answers once each is settled; how
    /// many it stopped.
    pub async fn stop_principal(
        &self,
        caller: &ConversationCaller,
    ) -> Result<u64, ConversationError> {
        let actor = caller.actor()?;
        let busy = {
            let _admission = self.admit().await?;
            let mut gate = self
                .principal_gate(&caller.organization_id, &caller.principal_id)
                .lock_owned()
                .await;
            self.settle_busy(&mut gate, caller).await?
        };
        let mut stopped = 0;
        for id in busy {
            match self.stop_after_submissions(&id, &actor).await {
                Ok(()) => stopped += 1,
                Err(_) => return Err(ConversationError::Unavailable),
            }
        }
        Ok(stopped)
    }

    /// Delete every conversation of `caller`'s principal, as `caller`. One
    /// is done once its tombstone is written: from then on it is gone to
    /// every command, and what is left of its erasure is the service's own
    /// to finish ([`Self::finish_deletions`]). How many it deleted. Fence
    /// the principal first, or one created meanwhile is left.
    pub async fn delete_principal(
        &self,
        caller: &ConversationCaller,
    ) -> Result<u64, ConversationError> {
        let owned = {
            let _admission = self.admit().await?;
            let mut gate = self
                .principal_gate(&caller.organization_id, &caller.principal_id)
                .lock_owned()
                .await;
            self.kept(&mut gate, caller).await?
        };
        let mut deleted = 0;
        for id in owned {
            match self.delete(id, caller.clone()).await {
                Ok(_) | Err(ConversationError::DeletionIncomplete(_)) => deleted += 1,
                Err(ConversationError::NotFound | ConversationError::Deleted) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(deleted)
    }
}

/// Whether a session shows work not yet settled: a turn running, or one
/// accepted and waiting its turn.
fn unsettled(snapshot: Option<SessionSnapshot>) -> bool {
    snapshot.is_some_and(|snapshot| {
        snapshot
            .invocations
            .iter()
            .any(|record| record.result.is_none())
    })
}
