use crate::application::{ChatMoves, ChatRecords};
use nessa_conversation::application::{ConversationPlaces, EnvironmentFuture, PlacementError};
use nessa_conversation_core::ConversationId;
use std::sync::{Arc, OnceLock, Weak};

pub struct MovedChats {
    records: Arc<dyn ChatRecords>,
    moves: OnceLock<Weak<ChatMoves>>,
}

impl MovedChats {
    pub fn new(records: Arc<dyn ChatRecords>) -> Self {
        Self {
            records,
            moves: OnceLock::new(),
        }
    }

    pub fn bind(&self, moves: &Arc<ChatMoves>) {
        let _ = self.moves.set(Arc::downgrade(moves));
    }
}

impl ConversationPlaces for MovedChats {
    fn read<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        Box::pin(async move {
            match self.records.read(&conversation.to_string()) {
                Ok(None) => Ok(()),
                Ok(Some(kept)) if kept.may_run_here() => Ok(()),
                Ok(Some(_)) => Err(PlacementError::Moved),
                Err(error) => {
                    tracing::warn!(%error, %conversation, "where a chat runs can't be read");
                    Err(PlacementError::Unreadable)
                }
            }
        })
    }

    fn erase<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        Box::pin(async move {
            if let Some(moves) = self.moves.get().and_then(Weak::upgrade) {
                moves.was_deleted(&conversation.to_string());
            }
            Ok(())
        })
    }
}
