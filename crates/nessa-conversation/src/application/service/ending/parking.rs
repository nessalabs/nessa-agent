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

const MOST_BETWEEN_SWEEPS: Duration = Duration::from_secs(15);

const PARKS_AT_ONCE: usize = 64;

impl ConversationService {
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

    async fn mark_closed(&self, id: &ConversationId) -> Result<(), ConversationError> {
        self.inner.metadata.close_thread(id).await?;
        let opened = self.inner.conversations.lock().await.get(id).cloned();
        match opened {
            Some(slot) => self.refresh_closing(id, &slot).await,
            None => Ok(()),
        }
    }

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

    pub fn thread_creator(&self, child: &ConversationId) -> Option<String> {
        let ownership = self.inner.ownership.as_ref()?;
        let session = SessionId::new(child.to_string()).ok()?;
        ownership
            .coordinator
            .child_lifetime_for_session(&session)
            .and_then(|lifetime| ownership.coordinator.spawn_binding_for_lifetime(&lifetime))
            .map(|binding| binding.parent_session.as_str().to_owned())
    }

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

    #[cfg(test)]
    pub(in crate::application::service) async fn park_idle(&self, park_after: Duration) -> usize {
        self.sweep(Some(park_after)).await
    }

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

    async fn idle_limit(
        &self,
        id: &ConversationId,
        slot: &Slot,
        live: &LiveConversation,
        park_after: Option<Duration>,
    ) -> Idle {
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

    async fn could_park(&self, live: &LiveConversation) -> bool {
        live.agent.about().operations().session_resume() && self.could_release(live).await
    }

    async fn could_release(&self, live: &LiveConversation) -> bool {
        (live.agent.state().phase() == Phase::Ready || live.ended_by_itself())
            && live.app_reviews.entries().is_empty()
            && live.agent.state().unfinished().is_empty()
    }

    async fn parkable(&self, id: &ConversationId, live: &LiveConversation) -> bool {
        self.could_park(live).await && !self.inner.live_changes.followed(id)
    }

    async fn park(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        park_after: Option<Duration>,
    ) -> bool {
        let Ok(_admission) = self.admit().await else {
            return false;
        };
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

enum Idle {
    InUse,
    Never,
    After(Duration),
    Withdrawn,
}

pub(in crate::application::service) enum ParkWhen {
    IdleFor(Option<Duration>),
    UnusedSince(u64),
    TurnEnded,
    Leaves,
}

fn settled(slot: &Slot) -> Option<Arc<LiveConversation>> {
    if slot.stopping.load(Ordering::SeqCst) {
        return None;
    }
    slot.value.get()?.as_ref().ok().cloned()
}
