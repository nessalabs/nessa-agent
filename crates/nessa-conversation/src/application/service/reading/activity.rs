//! What runs on this gateway now, whoever started it (`server.activity`).
//!
//! Every other read is scoped to its caller's own conversations, so a list
//! asked with one credential misses work started with another. This one
//! answers for the whole gateway, so a cloud box is never put to sleep under
//! a turn somebody else started (#1427).
//!
//! ```text
//! each conversation slot:
//!   still opening ──▶ running (an opening is work under way)
//!   open, agent busy or an app call waiting on a review ──▶ running
//!   open and idle ──▶ not counted
//! background commands ──▶ counted by their owner (any conversation)
//! MCP App tool calls ──▶ counted while each holds its permit
//! ```
//!
//! A cloud box goes to sleep only once its gateway is drained
//! (`server.drain`, docs/state/services/gateway/cloud-box-sleep.md):
//!
//! ```text
//! open ──drain, idle──▶ drained (admission held; nothing new is admitted)
//! open ──drain, busy──▶ open (nothing changed)
//! drained ──reopen, or the gateway retiring──▶ open
//! ```
use super::super::ConversationService;
use std::{sync::Arc, time::Duration};
use tokio::sync::oneshot;

/// What a drain found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drain {
    /// Nothing ran: admission stays closed until [`ConversationService::reopen`].
    Drained,
    /// Something ran, or an admitted command did not finish within the
    /// wait: nothing changed.
    Busy(GatewayActivity),
    /// The gateway is retiring.
    Retired,
}

/// What runs on this gateway now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GatewayActivity {
    /// Conversations opening, or open with a turn running, queued, or waiting
    /// on a review.
    pub running_conversations: usize,
    /// Background commands an agent started that have not ended.
    pub background_commands: usize,
    /// MCP App tool calls under way, whatever their agent is doing.
    pub app_calls: usize,
}

impl GatewayActivity {
    /// Whether anything at all is under way.
    pub fn busy(&self) -> bool {
        self.running_conversations > 0 || self.background_commands > 0 || self.app_calls > 0
    }
}

impl ConversationService {
    /// What runs on this gateway now, for every principal.
    ///
    /// The slots are copied out and the lock let go before any agent is
    /// asked, so a slow agent never holds up an opening.
    pub async fn activity(&self) -> GatewayActivity {
        let slots: Vec<_> = self
            .inner
            .conversations
            .lock()
            .await
            .values()
            .map(Arc::clone)
            .collect();
        let mut running_conversations = 0;
        for slot in slots {
            let busy = match slot.value.get() {
                // Still opening: something is about to run there.
                None => true,
                // An opening that failed holds nothing that runs.
                Some(Err(_)) => false,
                Some(Ok(live)) => {
                    !live.app_reviews.entries().is_empty() || !live.agent.is_idle().await
                }
            };
            if busy {
                running_conversations += 1;
            }
        }
        let background_commands = self
            .inner
            .background_tasks
            .get()
            .map_or(0, |tasks| tasks.running_count());
        let app_calls = super::super::tools::app_calls::MAX_APP_CALLS
            .saturating_sub(self.inner.app_calls.available_permits());
        GatewayActivity {
            running_conversations,
            background_commands,
            app_calls,
        }
    }

    /// Close admission if nothing runs, in one step: admitted commands are
    /// joined first, for at most `wait`, and the count is taken while
    /// nothing new can be admitted. Drained again, it answers drained.
    /// A caller serializes it with [`Self::reopen`], as the gateway's
    /// `server.drain` and `server.reopen` do, so a reopen never runs while
    /// a drain is still taking admission.
    pub async fn drain(&self, wait: Duration) -> Drain {
        if self.inner.retirement.get().is_some() {
            return Drain::Retired;
        }
        if self.drained() {
            return Drain::Drained;
        }
        let Ok(held) =
            nessa_timer::clock::timeout(wait, self.inner.admission.clone().write_owned()).await
        else {
            return Drain::Busy(self.activity().await);
        };
        if self.inner.retirement.get().is_some() {
            return Drain::Retired;
        }
        let activity = self.activity().await;
        if activity.busy() {
            return Drain::Busy(activity);
        }
        let (release, released) = oneshot::channel();
        let mut retired = self.inner.retired.subscribe();
        tokio::spawn(async move {
            tokio::select! {
                _ = released => {}
                _ = retired.wait_for(|retired| *retired) => {}
            }
            drop(held);
        });
        *self.draining_slot() = Some(release);
        Drain::Drained
    }

    /// Admit again after a drain. Reopened already, it changes nothing.
    pub fn reopen(&self) {
        if let Some(release) = self.draining_slot().take() {
            let _ = release.send(());
        }
    }

    /// Whether admission is held closed by a drain now.
    pub fn drained(&self) -> bool {
        self.draining_slot().is_some()
    }

    fn draining_slot(&self) -> std::sync::MutexGuard<'_, Option<oneshot::Sender<()>>> {
        self.inner
            .drain
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
