use crate::domain::{AwayError, ChatCard, ChatRecord, HistoryMark, HistoryPiece};
use async_trait::async_trait;
use std::path::PathBuf;

pub trait ChatRecords: Send + Sync {
    fn list(&self) -> Result<(Vec<ChatRecord>, Vec<String>), AwayError>;
    fn read(&self, chat: &str) -> Result<Option<ChatRecord>, AwayError>;
    fn save(&self, record: &ChatRecord) -> Result<(), AwayError>;
    fn remove(&self, chat: &str) -> Result<(), AwayError>;
}

pub type SaveLeaving<'a> = &'a (dyn Fn() -> Result<(), AwayError> + Send + Sync);

#[async_trait]
pub trait ChatsHere: Send + Sync {
    async fn agents(&self) -> Result<Vec<String>, AwayError>;
    async fn card(&self, chat: &str) -> Result<ChatCard, AwayError>;
    async fn folder(&self, chat: &str) -> Result<Option<PathBuf>, AwayError>;
    async fn may_leave(&self, chat: &str) -> Result<(), AwayError>;
    async fn leave(&self, chat: &str, saved: SaveLeaving<'_>) -> Result<(), AwayError>;
    async fn settle(
        &self,
        chat: &str,
        card: &ChatCard,
        project: Option<&str>,
        who: &str,
    ) -> Result<(), AwayError>;
}

#[async_trait]
pub trait Histories: Send + Sync {
    async fn mark(&self, chat: &str) -> Result<HistoryMark, AwayError>;
    async fn read(
        &self,
        chat: &str,
        after: HistoryMark,
        max_bytes: usize,
    ) -> Result<HistoryPiece, AwayError>;
    async fn add(&self, chat: &str, piece: &HistoryPiece) -> Result<HistoryMark, AwayError>;
}
