use crate::{
    application::{ChatCopies, ChatMoves, ChatRecords},
    domain::{AwayError, ChatRuns},
};
use nessa_conversation::application::{ConversationPlaces, EnvironmentFuture, PlacementError};
use nessa_conversation_core::ConversationId;
use std::sync::{Arc, OnceLock, Weak};

struct Movers {
    moves: Weak<ChatMoves>,
    copies: Weak<ChatCopies>,
}

pub struct MovedChats {
    records: Arc<dyn ChatRecords>,
    movers: OnceLock<Movers>,
}

impl MovedChats {
    pub fn new(records: Arc<dyn ChatRecords>) -> Self {
        Self {
            records,
            movers: OnceLock::new(),
        }
    }

    pub fn bind(&self, moves: &Arc<ChatMoves>, copies: &Arc<ChatCopies>) {
        let _ = self.movers.set(Movers {
            moves: Arc::downgrade(moves),
            copies: Arc::downgrade(copies),
        });
    }

    async fn forget(&self, chat: &str) -> Result<(), AwayError> {
        let Some(kept) = self.records.read(chat)? else {
            return Ok(());
        };
        let not_yet = || AwayError::Machine("moves of chats aren't set up".into());
        let movers = self.movers.get().ok_or_else(not_yet)?;
        match kept.runs {
            ChatRuns::Ours { .. } => {
                let moves = movers.moves.upgrade().ok_or_else(not_yet)?;
                moves.forget(chat).await
            }
            ChatRuns::Visits(_) => {
                let copies = movers.copies.upgrade().ok_or_else(not_yet)?;
                copies.forget(chat).await
            }
        }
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
            self.forget(&conversation.to_string())
                .await
                .map_err(|error| {
                    tracing::warn!(%error, %conversation, "a deleted chat's copy is not gone yet");
                    PlacementError::Unavailable
                })
        })
    }
}
