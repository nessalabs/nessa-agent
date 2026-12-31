#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod infrastructure;

use std::path::PathBuf;

use async_trait::async_trait;
use nessa_conversation_core::ConversationId;
use nessa_gateway_frame::Caller;
use tokio::sync::watch;

pub const MOST_READERS: usize = 5;

pub type Stop = watch::Receiver<bool>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    Late,
    Stopped,
    Broken,
    TooLongAQuestion,
}

#[async_trait]
pub trait Reader<Question, Answer>: Send + Sync {
    async fn read(&self, question: &Question, stop: Stop) -> Result<Answer, NoAnswer>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFolder {
    NoSuchChat,
    ChatIsElsewhere,
    Unavailable,
}

#[async_trait]
pub trait FoldersOfChats: Send + Sync {
    async fn folder_for_terminals(
        &self,
        caller: &Caller,
        request_id: &str,
        chat: &ConversationId,
    ) -> Result<PathBuf, NoFolder>;
}
