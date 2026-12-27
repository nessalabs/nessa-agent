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
//! stop_principal ──▶ each conversation at work: its agent closed (opened
//!                     first when let go for a retry), its commands stopped
//! delete_principal ──▶ each conversation it keeps, tombstoned
//! ```
//!
//! The gate is the one authority on what the principal has at work: a
//! conversation joins it under the gate as its work is admitted, and leaves
//! it only once it shows nothing unsettled (`has_work`). What it keeps is
//! its records, read under the gate. Nothing outside the service counts,
//! waits for a turn to settle, or remembers a delete. The models are
//! docs/state/tla/services/gateway/AppPrincipalGate.tla and
//! AppPrincipalTeardown.tla.
use super::super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{load_conversation, RequestedConversation};
use crate::domain::ConversationRefusal;
use nessa_agent_ports::agent_execution::commands::CreationFailure;
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::application::ports::PortFuture;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;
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
pub(in crate::application::service) struct Gate {
    fenced: bool,
    /// Its conversations whose work was admitted and has not been seen
    /// settled since. Filled from its records the first time the gate is
    /// used after a start, once the unfinished marks are loaded, so work a
    /// restart cut off, which resumes outside the gate, is counted too.
    busy: HashSet<ConversationId>,
    seeded: bool,
}

/// One principal's gate, shared by all its calls.
type SharedGate = Arc<tokio::sync::Mutex<Gate>>;

/// Every governed principal's gate, by organization and principal.
#[derive(Default)]
pub(in crate::application::service) struct Principals {
    admission: std::sync::OnceLock<Arc<dyn PrincipalAdmission>>,
    gates: Mutex<HashMap<(OrganizationId, PrincipalId), SharedGate>>,
}

/// Held through one admitted effect, so the next call and a fence see it
/// landed. A create needs nothing more: its record is what counts it.
pub(in crate::application::service) struct Admitted {
    gate: OwnedMutexGuard<Gate>,
}

impl Admitted {
    /// Count `conversation` busy: its work was admitted under this gate.
    pub(in crate::application::service) fn working(&mut self, conversation: &ConversationId) {
        self.gate.busy.insert(conversation.clone());
    }
}

/// What a governed principal has, for its owner to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrincipalActivity {
    pub kept: u64,
    pub busy: u64,
}

pub struct Unfenced {
    _gate: tokio::sync::OwnedMutexGuard<Gate>,
}

impl ConversationService {
    /// Bind what governs principals' work. A second bind is ignored.
    pub fn bind_principal_admission(&self, admission: Arc<dyn PrincipalAdmission>) {
        let _ = self.inner.sharing.principals.admission.set(admission);
    }

    async fn unfenced_gate(
        &self,
        caller: &ConversationCaller,
    ) -> Result<tokio::sync::OwnedMutexGuard<Gate>, ConversationError> {
        let gate = self
            .principal_gate(&caller.organization_id, &caller.principal_id)
            .lock_owned()
            .await;
        if gate.fenced {
            return Err(ConversationError::PrincipalFenced);
        }
        Ok(gate)
    }

    fn principal_gate(&self, organization: &OrganizationId, principal: &PrincipalId) -> SharedGate {
        let mut gates = self
            .inner
            .sharing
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
    pub(in crate::application::service) async fn admit_principal(
        &self,
        caller: &ConversationCaller,
        conversation: Option<&ConversationId>,
    ) -> Result<Option<Admitted>, ConversationError> {
        let Some(admission) = self.inner.sharing.principals.admission.get().cloned() else {
            return Ok(None);
        };
        if !admission.governs(&caller.principal_id) {
            return Ok(None);
        }
        let mut gate = self.unfenced_gate(caller).await?;
        let busy = self.settle_busy(&mut gate, caller).await?;
        let usage = PrincipalUsage {
            kept: match conversation {
                // Only a create adds one, so only a create needs the count.
                None => self.counted(caller).await?.len() as u64,
                Some(_) => 0,
            },
            busy: busy.len() as u64,
            creates: conversation.is_none(),
            starts_work: conversation.is_some_and(|id| !busy.contains(id)),
        };
        // A message to a conversation already at work spends nothing, so
        // the fence alone decides it. It may come from the service itself,
        // such as an auto-pick's answer or a command's result, with no
        // credential of the app's to ask policy with.
        if !usage.creates && !usage.starts_work {
            return Ok(Some(Admitted { gate }));
        }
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
            // A turn a restart cut off is owed under its mark, and resumes
            // outside the gate: the marks are loaded before anything is
            // judged settled.
            self.load_unfinished_marks().await?;
            gate.busy.extend(self.kept(caller).await?);
            gate.seeded = true;
        }
        gate.busy.extend(
            self.inner
                .metadata
                .of_app(&caller.organization_id, &caller.principal_id)
                .await?,
        );
        let mut busy = HashSet::new();
        for id in std::mem::take(&mut gate.busy) {
            if self.has_work(caller, &id).await {
                busy.insert(id);
            }
        }
        gate.busy.clone_from(&busy);
        Ok(busy)
    }

    /// Whether `id` has work not yet settled: its agent, open here now,
    /// shows a turn running or waiting; it owes a turn its unfinished mark
    /// keeps (an automatic retry, or resumption after a start) while its
    /// agent is not open; or deferred work of its will come back as a
    /// message from the service: a detached command running, or an ask
    /// auto-pick will answer. Not known settled counts as work.
    async fn has_work(&self, caller: &ConversationCaller, id: &ConversationId) -> bool {
        if self.marked(id).is_some() || self.background_running_for(id) {
            return true;
        }
        if let Some(live) = self.live(id).await {
            if unsettled(live.agent.session().snapshot().await) {
                return true;
            }
        }
        !matches!(self.auto_pick_waiting(caller, id).await, Ok(None))
    }

    async fn auto_pick_waiting(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<Option<String>, ConversationError> {
        let summaries = &self.inner.summaries;
        let Some(ask) = summaries
            .load(id)
            .await?
            .and_then(|summary| summary.ask().cloned())
        else {
            return Ok(None);
        };
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id).await? else {
            return Ok(None);
        };
        let paused = summaries
            .decisions(id)
            .await?
            .decisions
            .into_iter()
            .any(|decision| decision.ask.ask_id == ask.ask_id && decision.auto_pick_paused);
        let person = ConversationCaller {
            person: None,
            ..caller.clone()
        };
        Ok(self
            .auto_pick_due(&record, &ask, &person, paused)
            .await?
            .map(|_| ask.ask_id))
    }

    /// Every conversation `caller`'s principal keeps: each record of its
    /// without a tombstone, listed by the catalogue or not. Under the gate,
    /// every create admitted before has written its record or failed.
    async fn kept(
        &self,
        caller: &ConversationCaller,
    ) -> Result<HashSet<ConversationId>, ConversationError> {
        Ok(self
            .inner
            .metadata
            .owned(&caller.owner())
            .await?
            .into_iter()
            .collect())
    }

    async fn counted(
        &self,
        caller: &ConversationCaller,
    ) -> Result<HashSet<ConversationId>, ConversationError> {
        let mut counted = self.kept(caller).await?;
        counted.extend(
            self.inner
                .metadata
                .of_app(&caller.organization_id, &caller.principal_id)
                .await?,
        );
        Ok(counted)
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
        let busy = self.settle_busy(&mut gate, caller).await?;
        let own = self.counted(caller).await?;
        Ok(PrincipalActivity {
            kept: own.len() as u64,
            busy: busy.into_iter().filter(|id| own.contains(id)).count() as u64,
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

    pub async fn unfenced(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Unfenced, ConversationError> {
        self.unfenced_gate(caller)
            .await
            .map(|gate| Unfenced { _gate: gate })
    }

    pub async fn while_unfenced<T>(
        &self,
        caller: &ConversationCaller,
        work: impl std::future::Future<Output = T>,
    ) -> Result<T, ConversationError> {
        let gate = self.unfenced_gate(caller).await?;
        let answer = work.await;
        drop(gate);
        Ok(answer)
    }

    pub async fn create_then_while_unfenced<T>(
        &self,
        id: ConversationId,
        chat: ConversationCaller,
        requested: RequestedConversation,
        caller: &ConversationCaller,
        work: impl std::future::Future<Output = T>,
    ) -> Result<Result<T, ConversationError>, CreationFailure<ConversationError>> {
        let store = self
            .commands()
            .ok_or(CreationFailure::Target(ConversationError::Unavailable))?;
        self.create_command(store, id, chat, requested).await?;
        Ok(self.while_unfenced(caller, work).await)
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
    /// and what was queued goes with it; then each detached command of its
    /// is stopped, its result withdrawn, and an ask auto-pick would answer
    /// is paused, left for a person. Once the agent is closed its commands
    /// get a last pass, for one its turn started meanwhile. Each step is tried for every
    /// conversation even when another fails, since each ends work on its
    /// own; then the first failure is answered. Answers once each is
    /// settled; how many it stopped.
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
            let busy = self.settle_busy(&mut gate, caller).await?;
            let own = self.counted(caller).await?;
            busy.into_iter()
                .filter(|id| own.contains(id))
                .collect::<Vec<_>>()
        };
        let mut stopped = 0;
        let mut failed = None;
        for id in busy {
            match self.stop_conversation_work(caller, &actor, &id).await {
                Ok(()) => stopped += 1,
                Err(error) => {
                    tracing::warn!(conversation = %id, ?error, "an app's conversation is not confirmed stopped");
                    failed.get_or_insert(ConversationError::Unavailable);
                }
            }
        }
        if let Some(error) = failed {
            return Err(error);
        }
        Ok(stopped)
    }

    async fn open_to_stop(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let opener = match self.access().admit(&record, caller) {
            Ok(()) => caller.clone(),
            Err(ConversationRefusal::Unavailable) => return Err(ConversationError::Unavailable),
            Err(ConversationRefusal::NotFound | ConversationRefusal::Deleted) => {
                ConversationCaller::owner_of(&record, &caller.surface_id, &caller.action_id)?
            }
        };
        self.resolve(id, &opener).await.map(|_| ())
    }

    /// End every kind of work `id` has, each step tried whether or not an
    /// earlier one failed; the first failure is answered.
    pub(in crate::application::service) async fn stop_conversation_work(
        &self,
        caller: &ConversationCaller,
        actor: &nessa_agent_ports::agent_execution::permissions::ActionContext,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        // Work owed an automatic retry has no agent open to close: it is
        // opened first, so its close declines what it owed rather than
        // leaving it to resume after this answers.
        let opened = if self.live(id).await.is_none() && self.marked(id).is_some() {
            self.open_to_stop(caller, id).await
        } else {
            Ok(())
        };
        // Its agent and its commands end on their own: neither waits on
        // the other, so a close held up to its stop budget does not hold a
        // command running.
        let close = async {
            match opened {
                Ok(()) => self
                    .stop_after_submissions(id, actor)
                    .await
                    .map_err(|_| ConversationError::Unavailable),
                Err(error) => Err(error),
            }
        };
        let commands = async {
            self.stop_conversation_commands(id, actor)
                .await
                .map_err(|_| ConversationError::Unavailable)
        };
        let (closed, commands) = tokio::join!(close, commands);
        // A turn still running before its close could start a command after
        // the first pass: once the agent is closed, a last pass ends it. A
        // start still on its way began before a pass, so it is refused.
        let commands = commands.and(
            self.stop_conversation_commands(id, actor)
                .await
                .map_err(|_| ConversationError::Unavailable),
        );
        let asks = match self.auto_pick_waiting(caller, id).await {
            Ok(Some(ask)) => {
                let at = self.inner.clock.unix_milliseconds();
                let paused = self
                    .inner
                    .summaries
                    .pause_auto_pick(id, &ask, Some(at))
                    .await;
                if matches!(paused, Ok(true)) {
                    self.inner.live_changes.publish(id);
                    self.wake_auto_pick();
                    self.decision_traces()
                        .event(&self.telemetry(), &ask, "auto_pick_paused", at);
                }
                paused.map(|_| ())
            }
            Ok(None) => Ok(()),
            Err(error) => Err(error),
        };
        closed.and(commands).and(asks)
    }

    pub async fn delete_principal(
        &self,
        caller: &ConversationCaller,
    ) -> Result<u64, ConversationError> {
        let owned = {
            let _admission = self.admit().await?;
            // Under the gate: every create admitted before has landed.
            let _gate = self
                .principal_gate(&caller.organization_id, &caller.principal_id)
                .lock_owned()
                .await;
            self.kept(caller).await?
        };
        let mut deleted = 0;
        for id in owned {
            match self
                .delete_with(id, caller.clone(), ChatArtifacts::Delete)
                .await
            {
                Ok(_) | Err(ConversationError::DeletionIncomplete(_)) => deleted += 1,
                Err(ConversationError::NotFound | ConversationError::Deleted) => {}
                Err(error) => return Err(error),
            }
        }
        self.delete_owned_artifacts(caller, &caller.owner()).await?;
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
