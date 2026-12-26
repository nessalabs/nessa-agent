use super::{ConversationError, Environment, EnvironmentFuture};
use nessa_conversation_core::ConversationId;
use std::{fmt, path::PathBuf, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskForPlace {
    pub thread: ConversationId,
    pub place: String,
    pub folder: Option<PathBuf>,
    pub agent: String,
    pub initiator: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedThread {
    pub machine: String,
    pub branch: String,
    pub folder: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceRefused(pub String);

impl fmt::Display for PlaceRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub trait OtherMachines: Send + Sync {
    fn admit(&self, ask: AskForPlace) -> EnvironmentFuture<'_, Result<PlacedThread, PlaceRefused>>;
    fn withdraw<'a>(&'a self, thread: &'a ConversationId) -> EnvironmentFuture<'a, ()>;
    fn placed(&self, thread: &ConversationId) -> Result<Option<PlacedThread>, ConversationError>;
    fn own_folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError>;
    fn environment(
        &self,
        thread: &ConversationId,
    ) -> Result<Option<Arc<dyn Environment>>, ConversationError>;
}
