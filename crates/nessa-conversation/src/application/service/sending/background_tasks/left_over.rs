use super::{BackgroundTasks, Key};
use crate::application::{background_tasks::BackgroundTaskError, ConversationService};
use crate::domain::{TaskDelivery, TaskOutcome};
use nessa_conversation_core::ConversationId;
use nessa_timer::again::contained;
use std::sync::{Arc, MutexGuard, PoisonError};

#[derive(Clone)]
pub(super) struct LeftOver {
    pub(super) key: Key,
    pub(super) withdrawn: bool,
}

impl BackgroundTasks {
    pub(super) fn left_over(&self) -> MutexGuard<'_, Option<Vec<LeftOver>>> {
        self.left_over
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
    pub(super) fn know_what_was_left(&self) -> bool {
        self.left_over().is_some()
    }
    fn was_stopped(&self, conversation: &ConversationId) -> bool {
        self.starts().epochs.contains_key(conversation)
    }
}

impl ConversationService {
    pub async fn resume_background_tasks(&self) -> Result<usize, BackgroundTaskError> {
        let Some(tasks) = self.inner.sending.background_tasks.as_ref() else {
            return Ok(0);
        };
        let _writes = tasks.writes.lock().await;
        if !tasks.know_what_was_left() {
            let pending = tasks.store.pending().await?;
            let left = pending.into_iter().map(|record| LeftOver {
                withdrawn: tasks.was_stopped(&record.source.conversation),
                key: (record.source.conversation, record.id),
            });
            *tasks.left_over() = Some(left.collect());
        }
        let left = tasks.left_over().clone().unwrap_or_default();
        let count = left.len();
        let mut last_failure = None;
        for LeftOver { key, withdrawn } in left {
            let error = match contained(self.take_up_left_over(tasks, &key, withdrawn)).await {
                Ok(Ok(())) => {
                    if let Some(left) = tasks.left_over().as_mut() {
                        left.retain(|other| other.key != key);
                    }
                    continue;
                }
                Ok(Err(error)) => error,
                Err(_) => BackgroundTaskError::Storage,
            };
            tracing::warn!(conversation_id = %key.0, task = key.1.as_str(), ?error, "a background task left from the last run was not taken up yet");
            last_failure = Some(error);
        }
        last_failure.map_or(Ok(count), Err)
    }

    async fn take_up_left_over(
        &self,
        tasks: &Arc<BackgroundTasks>,
        key: &Key,
        withdrawn: bool,
    ) -> Result<(), BackgroundTaskError> {
        let (conversation, task) = key;
        let Some(mut record) = tasks.store.read(conversation, task).await? else {
            return Ok(());
        };
        if record.lifecycle.outcome().is_none() {
            let previous = record.lifecycle.revision();
            let at = self
                .inner
                .clock
                .unix_milliseconds()
                .max(record.lifecycle.admitted_at_ms());
            record.lifecycle = match record.lifecycle.settle(TaskOutcome::interrupted(), at) {
                Ok(settled) => settled,
                Err(error) => {
                    tracing::error!(conversation_id = %conversation, task = task.as_str(), ?error, "a background task left from the last run can't be marked as interrupted");
                    return Ok(());
                }
            };
            tasks.store.save(record.clone(), Some(previous)).await?;
        }
        if record.lifecycle.delivery() == TaskDelivery::Waiting {
            self.spawn_background_owner(tasks.clone(), record, None, withdrawn);
        }
        Ok(())
    }
}
