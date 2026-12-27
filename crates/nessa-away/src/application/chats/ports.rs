use crate::domain::{AwayError, ChatCard, ChatRecord, ChatRoot};
use async_trait::async_trait;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug)]
pub struct Asker<'a> {
    pub organization: &'a str,
    pub principal: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatStands {
    Kept,
    Deleted,
    Erased,
}

pub trait ChatRecords: Send + Sync {
    fn list(&self) -> Result<(Vec<ChatRecord>, Vec<String>), AwayError>;
    fn read(&self, chat: &str) -> Result<Option<ChatRecord>, AwayError>;
    fn save(&self, record: &ChatRecord) -> Result<(), AwayError>;
    fn remove(&self, chat: &str) -> Result<(), AwayError>;
}

pub type SaveLeaving<'a> = &'a (dyn Fn() -> Result<(), AwayError> + Send + Sync);

#[async_trait]
pub trait ChatsHere: Send + Sync {
    async fn agents(&self) -> Result<Option<Vec<String>>, AwayError>;
    async fn card(&self, chat: &str) -> Result<ChatCard, AwayError>;
    async fn root(&self, chat: &str) -> Result<ChatRoot, AwayError>;
    async fn folder(&self, chat: &str) -> Result<Option<PathBuf>, AwayError>;
    async fn is_in_a_project(&self, chat: &str) -> Result<bool, AwayError>;
    async fn title(&self, chat: &str) -> Result<Option<String>, AwayError>;
    async fn entitle(&self, chat: &str, title: &str) -> Result<(), AwayError>;
    async fn is_known(&self, chat: &str) -> Result<bool, AwayError>;
    async fn stands(&self, chat: &str) -> Result<ChatStands, AwayError>;
    async fn delete(&self, chat: &str, who: &str) -> Result<(), AwayError>;
    async fn may_move(&self, chat: &str, who: &Asker<'_>) -> Result<bool, AwayError>;
    async fn may_move_from(
        &self,
        chat: &str,
        sender: &str,
        who: &Asker<'_>,
    ) -> Result<bool, AwayError>;
    async fn is_at_work(&self, chat: &str) -> Result<bool, AwayError>;
    async fn may_leave(&self, chat: &str) -> Result<(), AwayError>;
    async fn leave(&self, chat: &str, saved: SaveLeaving<'_>) -> Result<(), AwayError>;
    async fn halt(&self, chat: &str, who: &str) -> Result<(), AwayError>;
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
    async fn pack(&self, chat: &str, folder: &Path) -> Result<(), AwayError>;
    async fn unpack(&self, chat: &str, folder: &Path) -> Result<(), AwayError>;
    async fn unpack_as(&self, chat: &str, folder: &Path) -> Result<(), AwayError>;
    async fn erase(&self, chat: &str) -> Result<(), AwayError>;
}
