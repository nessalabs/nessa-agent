//! Agents that sit idle with nobody watching are stopped, and their
//! conversations stay open (issue #998, `docs/design/agent-parking.md`).
//!
//! ```text
//! every few seconds, for each live conversation:
//!   busy, or an app call waiting ──▶ touched now
//!   followed ──▶ touched now
//!   untouched for park_after ──▶ take the submission lock
//!     ──▶ the same checks again ──▶ suspend (lease ends idle) ──▶ slot released
//!   its agent closed its thread ──▶ parked once idle, watched or not
//! the next message ──▶ opens the conversation ──▶ session/resume
//! an opening past the bound on live agents ──▶ the parkable one touched
//!   longest ago is parked now (`make_room`)
//! ```
//!
//! Parking is the suspend an agent that stopped itself already gets: what it
//! owes stays owed and its provider session id stays recorded. The submission
//! lock is held until the slot is released, so a message that arrives meanwhile
//! waits and then opens the conversation again rather than being refused.
use super::super::{
    records::SelectionHeld, ConversationError, ConversationService, LiveConversation, Slot,
};
use crate::timer::clock;
use futures_util::{stream, StreamExt};
use nessa_agent_domain::agent_execution::leases::LeaseEndCause;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_engine::handles::Phase;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_conversation_core::ConversationId;
use std::sync::{atomic::Ordering, Arc};
use std::time::Duration;
use uuid::Uuid;

use super::super::super::{
    environment::AgentEnd, mcp_apps::McpAppInitiator, metadata_target::load_conversation,
    LeaseScope,
};

/// The longest wait between two looks at the live conversations. A short
/// idle limit is looked at four times within it instead.
const MOST_BETWEEN_SWEEPS: Duration = Duration::from_secs(15);

/// Agents parked at once. Each park saves its lease's end through the one
/// store, as a shutdown's stops do, so they go a few at a time.
const PARKS_AT_ONCE: usize = 64;

impl ConversationService {
    /// `id`'s agent closed its own thread (`close_thread`): once its turn
    /// ends, and no background command of it runs, it is parked, watched or
    /// not, and a thread in a cloud workspace stops its VM with it. Whatever
    /// opens it before a new message, a read or a restart's resumption, is
    /// parked again once idle; the next new message opens it again.
    ///
    /// # Errors
    /// [`ConversationError::Unavailable`] when it is not open now, and
    /// [`ConversationError::AgentUnsupported`] when its agent cannot resume
    /// its session, so it is never parked.
    pub async fn close_after_turn(&self, id: &ConversationId) -> Result<(), ConversationError> {
        let slot = self
            .inner
            .conversations
            .lock()
            .await
            .get(id)
            .cloned()
            .ok_or(ConversationError::Unavailable)?;
        let live = settled(&slot).ok_or(ConversationError::Unavailable)?;
        if !live.agent.about().operations().session_resume() {
            return Err(ConversationError::AgentUnsupported);
        }
        self.mark_closed(id).await?;
        tracing::info!(conversation_id = %id, "the agent closed its thread; it stops once its turn ends");
        Ok(())
    }

    /// Write `id`'s close to the store, then refresh any open slot's copy
    /// of it. The store is the close's one authority; see [`Slot::closing`].
    async fn mark_closed(&self, id: &ConversationId) -> Result<(), ConversationError> {
        self.inner.metadata.close_thread(id).await?;
        let opened = self.inner.conversations.lock().await.get(id).cloned();
        match opened {
            Some(slot) => self.refresh_closing(id, &slot).await,
            None => Ok(()),
        }
    }

    /// Copy `id`'s close mark, as the store now says, into `slot` (the
    /// contract on [`Slot::closing`]).
    pub(in crate::application::service) async fn refresh_closing(
        &self,
        id: &ConversationId,
        slot: &Slot,
    ) -> Result<(), ConversationError> {
        let _change = slot.closing_changes.lock().await;
        let closed = self.inner.metadata.thread_closed(id).await?;
        slot.closing.store(closed, Ordering::SeqCst);
        Ok(())
    }

    /// The thread whose agent created `child` with `create_thread`, if one
    /// did. The SDK's ownership record of the spawn is the one place that
    /// says so; it keeps closed history, so a child that already ended still
    /// names it. A fact for the access policy, which decides who may close
    /// `child` (`conversation.close_created`).
    pub fn thread_creator(&self, child: &ConversationId) -> Option<String> {
        let ownership = self.inner.ownership.get()?;
        let session = SessionId::new(child.to_string()).ok()?;
        ownership
            .coordinator
            .child_lifetime_for_session(&session)
            .and_then(|lifetime| ownership.coordinator.spawn_binding_for_lifetime(&lifetime))
            .map(|binding| binding.parent_session.as_str().to_owned())
    }

    /// `parent` closes `child`, a thread the access policy admitted it to
    /// close (`close_thread` with a `threadId`). The same close as the
    /// child's own: open now, it stops once its turn ends; not open now, the
    /// mark alone keeps whatever opens it before a new message parked.
    ///
    /// # Errors
    /// [`ConversationError::AgentUnsupported`] when it is open on an agent
    /// that cannot resume its session, so it is never parked.
    pub async fn close_created_thread(
        &self,
        parent: &ConversationId,
        child: &ConversationId,
    ) -> Result<(), ConversationError> {
        let opened = self.inner.conversations.lock().await.get(child).cloned();
        if let Some(live) = opened.as_ref().and_then(|slot| settled(slot)) {
            if !live.agent.about().operations().session_resume() {
                return Err(ConversationError::AgentUnsupported);
            }
        }
        self.mark_closed(child).await?;
        tracing::info!(conversation_id = %child, parent = %parent, "a thread was closed by the thread that created it");
        Ok(())
    }

    /// Park idle agents until the gateway retires: those nobody watches
    /// after `park_after`, when it is set, and those whose agent closed its
    /// thread at once. Started once by composition.
    pub async fn run_parking(&self) {
        let park_after = self.inner.limits.park_after;
        let shortest = park_after.map_or(MOST_BETWEEN_SWEEPS, |park_after| {
            park_after.min(MOST_BETWEEN_SWEEPS)
        });
        let between = (shortest / 4).clamp(Duration::from_millis(100), MOST_BETWEEN_SWEEPS);
        loop {
            tokio::select! {
                () = clock::sleep(between) => {}
                () = self.retired() => return,
            }
            if self.inner.retirement.get().is_some() {
                return;
            }
            self.sweep(park_after).await;
        }
    }

    /// One look at every live conversation, parking those nobody watches
    /// that sat untouched for `park_after`. Returns how many it parked.
    #[cfg(test)]
    pub(in crate::application::service) async fn park_idle(&self, park_after: Duration) -> usize {
        self.sweep(Some(park_after)).await
    }

    /// One look at every live conversation: touch those in use, and park
    /// those untouched for their limit ([`Self::idle_limit`]). Returns how
    /// many it parked.
    pub(in crate::application::service) async fn sweep(
        &self,
        park_after: Option<Duration>,
    ) -> usize {
        let owners: Vec<(ConversationId, Arc<Slot>)> = self
            .inner
            .conversations
            .lock()
            .await
            .iter()
            .map(|(id, slot)| (id.clone(), slot.clone()))
            .collect();
        let now = self.inner.clock.unix_milliseconds();
        let mut due = Vec::new();
        for (id, slot) in owners {
            let Some(live) = settled(&slot) else {
                continue;
            };
            match self.idle_limit(&id, &slot, &live, park_after).await {
                Idle::InUse => slot.touch(now),
                Idle::Never => {}
                Idle::Withdrawn => due.push((id, slot)),
                Idle::After(limit) => {
                    if slot.untouched_for(now) >= limit {
                        due.push((id, slot));
                    }
                }
            }
        }
        stream::iter(due)
            .map(|(id, slot)| async move { self.park(&id, slot, park_after).await })
            .buffer_unordered(PARKS_AT_ONCE)
            .filter(|parked| std::future::ready(*parked))
            .count()
            .await
    }

    /// How long `live` must sit untouched to be parked by a sweep under
    /// `park_after`. An agent that is attached, able to resume its provider
    /// session, idle and with no app call waiting on a review may be parked;
    /// one that cannot resume would lose its session's context, and a
    /// permission review or a question belongs to a running turn. One whose
    /// agent closed its thread waits for nothing, watched or not, while no
    /// background command of it runs. Otherwise
    /// it waits `park_after` while nobody follows it.
    async fn idle_limit(
        &self,
        id: &ConversationId,
        slot: &Slot,
        live: &LiveConversation,
        park_after: Option<Duration>,
    ) -> Idle {
        // Whether a command it started still runs is the task owner's to
        // say: while one does, the thread is in use, closed or not.
        let running = self.background_task_runs_for(id);
        if !live.agent.about().offered() {
            return if !running && self.could_release(live).await {
                Idle::Withdrawn
            } else {
                Idle::InUse
            };
        }
        if !self.could_park(live).await {
            return Idle::InUse;
        }
        if slot.closing.load(Ordering::SeqCst) || live.lease.scope() == LeaseScope::Turn {
            // Its agent closed its thread: parked now that it is idle.
            return if running {
                Idle::InUse
            } else {
                Idle::After(Duration::ZERO)
            };
        }
        if self.inner.live_changes.followed(id) {
            return Idle::InUse;
        }
        park_after.map_or(Idle::Never, Idle::After)
    }

    /// Whether `live` is in a state an agent may be parked in, whoever
    /// watches it.
    async fn could_park(&self, live: &LiveConversation) -> bool {
        live.agent.about().operations().session_resume() && self.could_release(live).await
    }

    async fn could_release(&self, live: &LiveConversation) -> bool {
        (live.agent.state().phase() == Phase::Ready || live.ended_by_itself())
            && live.app_reviews.entries().is_empty()
            && live.agent.state().unfinished().is_empty()
    }

    /// Whether `live` could be parked now to make room: as a sweep would,
    /// and with nobody following it.
    async fn parkable(&self, id: &ConversationId, live: &LiveConversation) -> bool {
        self.could_park(live).await && !self.inner.live_changes.followed(id)
    }

    /// Park `slot` if, under the conversation's submission lock, it is still
    /// the live owner and untouched for its limit under `park_after`, asked
    /// again. Returns whether it was parked.
    async fn park(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        park_after: Option<Duration>,
    ) -> bool {
        // Retirement waits for this to finish, or this does not start.
        let Ok(_admission) = self.admit().await else {
            return false;
        };
        // Held until the slot is released: what arrives meanwhile waits for
        // it, and opens the conversation again once it is gone.
        let submissions = self.inner.records.mode_changes().lock(id).await;
        self.park_held(
            id,
            slot,
            ParkWhen::IdleFor(park_after),
            SelectionHeld::of_guard(&submissions),
        )
        .await
    }

    pub(in crate::application::service) async fn park_after_turn(
        &self,
        id: &ConversationId,
        live: Arc<LiveConversation>,
    ) -> Option<Arc<LiveConversation>> {
        if live.lease.scope() != LeaseScope::Turn {
            return Some(live);
        }
        let waiting = Arc::downgrade(&live);
        drop(live);
        let Ok(_admission) = self.admit().await else {
            return None;
        };
        let submissions = self.inner.records.mode_changes().lock(id).await;
        let live = waiting.upgrade()?;
        if !live.agent.recovery().list().await.is_empty() {
            return Some(live);
        }
        if self.marked(id).is_some() {
            if let Err(error) = self.clear_if_nothing_owed(id, &live).await {
                tracing::warn!(conversation_id = %id, %error, "settled conversation history could not be acknowledged");
                drop(live);
                drop(submissions);
                self.schedule_retry(id, true).await;
                return None;
            }
        }
        drop(live);
        let slot = self.inner.conversations.lock().await.get(id).cloned()?;
        self.park_held(
            id,
            slot,
            ParkWhen::TurnEnded,
            SelectionHeld::of_guard(&submissions),
        )
        .await;
        None
    }

    /// Park `slot` with its conversation's submission lock held, if it is
    /// still the live owner, parkable, and unused as `when` asks. Returns
    /// whether it was parked.
    pub(in crate::application::service) async fn park_held(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        when: ParkWhen,
        _submissions: SelectionHeld<'_>,
    ) -> bool {
        let owner = self.inner.conversations.lock().await.get(id).cloned();
        if !owner.is_some_and(|owner| Arc::ptr_eq(&owner, &slot)) {
            return false;
        }
        let Some(live) = settled(&slot) else {
            return false;
        };
        let now = self.inner.clock.unix_milliseconds();
        // Its limit is asked again, not carried from the sweep: whether it
        // is watched, busy, running something or closing may have changed
        // (a message clears a close), and with it the limit.
        let mut withdrawn = false;
        let idle_for = match when {
            ParkWhen::IdleFor(park_after) => {
                match self.idle_limit(id, &slot, &live, park_after).await {
                    Idle::After(limit) if slot.untouched_for(now) >= limit => Some(limit),
                    Idle::Withdrawn => {
                        withdrawn = true;
                        None
                    }
                    _ => return false,
                }
            }
            ParkWhen::TurnEnded => {
                let running = self.background_task_runs_for(id);
                if live.lease.scope() != LeaseScope::Turn
                    || running
                    || !self.could_park(&live).await
                {
                    return false;
                }
                None
            }
            ParkWhen::Leaves => {
                if self.background_task_runs_for(id) || !self.could_release(&live).await {
                    return false;
                }
                None
            }
            ParkWhen::UnusedSince(touched) => {
                if !(slot.touched.load(Ordering::SeqCst) <= touched
                    && self.parkable(id, &live).await)
                {
                    return false;
                }
                None
            }
        };
        // A delete lets go of the lock once its tombstone is written, and
        // stops the agent itself: its lease ends as the delete's, not idle.
        match load_conversation(self.inner.metadata.as_ref(), id).await {
            Ok(Some(record)) if record.deletion().is_none() => {}
            _ => return false,
        }
        drop(live);
        let (operation, prefix, cause) = if withdrawn {
            ("agent_withdrawn", "withdrawn", LeaseEndCause::Revoked)
        } else {
            ("agent_idle", "idle", LeaseEndCause::Idle)
        };
        let Ok(actor) =
            ActionContext::new("gateway", operation, format!("{prefix}-{}", Uuid::new_v4()))
        else {
            return false;
        };
        match (idle_for, when) {
            _ if withdrawn => {
                tracing::info!(conversation_id = %id, "ending an idle agent whose launch is no longer offered here")
            }
            (Some(limit), _) => {
                tracing::info!(conversation_id = %id, idle_seconds = limit.as_secs(), "parking an idle agent")
            }
            (None, ParkWhen::TurnEnded) => {
                tracing::info!(conversation_id = %id, "parking an agent after its turn")
            }
            (None, ParkWhen::Leaves) => {
                tracing::info!(conversation_id = %id, "stopping an idle agent whose chat moves")
            }
            (None, _) => {
                tracing::info!(conversation_id = %id, "parking an idle agent to make room")
            }
        }
        match self
            .stop_and_release(
                id,
                slot,
                &actor,
                &McpAppInitiator::System,
                cause,
                AgentEnd::Suspend,
            )
            .await
        {
            Ok(()) => true,
            Err(stop) => {
                tracing::warn!(conversation_id = %id, ?stop, "an idle agent's stop did not confirm cleanup");
                false
            }
        }
    }
}

/// How long a live conversation must sit untouched before a sweep parks it.
enum Idle {
    /// In use now: touched.
    InUse,
    /// Never parked by a sweep: nobody watches it, and idle agents here are
    /// not parked.
    Never,
    /// Parked once untouched this long.
    After(Duration),
    Withdrawn,
}

/// How long a conversation must have gone unused for [`ConversationService::park_held`]
/// to park it.
pub(in crate::application::service) enum ParkWhen {
    /// Untouched for its limit under the sweep's `park_after`
    /// ([`ConversationService::idle_limit`]): the idle sweep.
    IdleFor(Option<Duration>),
    /// Untouched since it was picked, at this touch: past the bound on live
    /// agents, the one used longest ago, however recently
    /// ([`ConversationService::make_room`]). A read or message that lands
    /// between the pick and the lock makes it used, and the next is tried.
    UnusedSince(u64),
    TurnEnded,
    Leaves,
}

/// The live conversation `slot` holds, when it opened and nothing is
/// stopping it.
fn settled(slot: &Slot) -> Option<Arc<LiveConversation>> {
    if slot.stopping.load(Ordering::SeqCst) {
        return None;
    }
    slot.value.get()?.as_ref().ok().cloned()
}
