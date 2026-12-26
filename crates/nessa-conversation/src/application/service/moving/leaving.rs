use super::super::{
    ending::parking::ParkWhen,
    records::{ConversationRecords, SelectionHeld},
    ConversationError, ConversationService,
};
use crate::application::PlaceRefused;
use nessa_conversation_core::ConversationId;
use std::{fmt, future::Future};

#[derive(Debug)]
pub enum NotLeft {
    AtWork,
    Failed(ConversationError),
}

impl fmt::Display for NotLeft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AtWork => {
                f.write_str("this chat is at work. Stop it or wait until it is done, then move it")
            }
            Self::Failed(error) => error.fmt(f),
        }
    }
}

struct Leaves<'a> {
    records: &'a ConversationRecords,
    id: &'a ConversationId,
}

impl<'a> Leaves<'a> {
    fn begin(records: &'a ConversationRecords, id: &'a ConversationId) -> Self {
        records.with(id, |record| record.leaves = true);
        Self { records, id }
    }
}

impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        self.records.with(self.id, |record| record.leaves = false);
    }
}

impl ConversationService {
    pub async fn leave<T>(
        &self,
        id: &ConversationId,
        saved: impl Future<Output = Result<T, ConversationError>>,
    ) -> Result<T, NotLeft> {
        let _admission = self
            .admit()
            .await
            .map_err(|halt| NotLeft::Failed(halt.into()))?;
        let submissions = self.inner.records.mode_changes().lock(id).await;
        if self.marked(id).is_some() {
            return Err(NotLeft::AtWork);
        }
        let _leaves = Leaves::begin(&self.inner.records, id);
        let open = self.inner.conversations.lock().await.get(id).cloned();
        if let Some(slot) = open {
            let held = SelectionHeld::of_guard(&submissions);
            if !self.park_held(id, slot, ParkWhen::Leaves, held).await {
                return Err(NotLeft::AtWork);
            }
        }
        saved.await.map_err(NotLeft::Failed)
    }

    pub(in crate::application::service) fn stays_for_now(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let leaves = self
            .inner
            .records
            .read(id, |record| record.is_some_and(|record| record.leaves));
        if leaves {
            return Err(ConversationError::PlaceRefused(PlaceRefused(
                "this chat is on its way to another machine".into(),
            )));
        }
        Ok(())
    }
}
