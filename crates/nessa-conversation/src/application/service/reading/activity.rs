use super::super::ConversationService;
use std::{sync::Arc, time::Duration};
use tokio::sync::oneshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drain {
    Drained,
    Busy(GatewayActivity),
    Retired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GatewayActivity {
    pub running_conversations: usize,
    pub background_commands: usize,
    pub app_calls: usize,
}

impl GatewayActivity {
    pub fn busy(&self) -> bool {
        self.running_conversations > 0 || self.background_commands > 0 || self.app_calls > 0
    }
}

impl ConversationService {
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
                None => true,
                Some(Err(_)) => false,
                Some(Ok(live)) => {
                    !live.app_reviews.entries().is_empty()
                        || !live.agent.state().unfinished().is_empty()
                }
            };
            if busy {
                running_conversations += 1;
            }
        }
        let background_commands = self.background_tasks_running();
        let app_calls = self.app_calls_running();
        GatewayActivity {
            running_conversations,
            background_commands,
            app_calls,
        }
    }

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
        self.spawn_task(async move {
            tokio::select! {
                _ = released => {}
                _ = retired.wait_for(|retired| *retired) => {}
            }
            drop(held);
        });
        *self.draining_slot() = Some(release);
        Drain::Drained
    }

    pub fn reopen(&self) {
        if let Some(release) = self.draining_slot().take() {
            let _ = release.send(());
        }
    }

    pub fn drained(&self) -> bool {
        self.draining_slot().is_some()
    }

    fn draining_slot(&self) -> std::sync::MutexGuard<'_, Option<oneshot::Sender<()>>> {
        self.inner
            .reading
            .drain
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
