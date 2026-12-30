use async_trait::async_trait;

use nessa_conversation_core::ConversationId;

use crate::domain::{Entry, Port, Run, Service, ServiceId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Gone { left_over: bool },
    StillRuns,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeptFailure {
    Unsupported,
    Busy,
    Failed(String),
}

#[async_trait]
pub trait Kept: Send {
    async fn exited(&mut self) -> bool;

    async fn end(&mut self) -> Ending;
}

#[async_trait]
pub trait Keeper: Send + Sync {
    fn can_keep(&self) -> bool;

    async fn start(&self, service: &Service) -> Result<Box<dyn Kept>, KeptFailure>;

    async fn take_back(&self, service: &ServiceId) -> Result<Option<Box<dyn Kept>>, KeptFailure>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreProblem(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    Now,
    Overtaken(Option<Service>),
}

#[async_trait]
pub trait ServiceStore: Send + Sync {
    async fn all(&self) -> Result<Vec<Service>, StoreProblem>;

    async fn one(&self, service: &ServiceId) -> Result<Option<Service>, StoreProblem>;

    async fn put(
        &self,
        seen: Option<Run>,
        service: &Service,
        entries: Vec<Entry>,
    ) -> Result<Saved, StoreProblem>;

    async fn remove(
        &self,
        seen: Run,
        service: &ServiceId,
        entries: Vec<Entry>,
    ) -> Result<Saved, StoreProblem>;

    async fn note(&self, entry: Entry) -> Result<(), StoreProblem>;
}

#[async_trait]
pub trait Places: Send + Sync {
    async fn works_here(&self, chat: &ConversationId) -> Option<bool>;
}

#[async_trait]
pub trait Ports: Send + Sync {
    async fn answers(&self, port: Port) -> bool;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogPart {
    pub text: String,
    pub cut: bool,
}

#[async_trait]
pub trait Logs: Send + Sync {
    async fn tail(&self, service: &ServiceId, run: u32) -> Result<LogPart, StoreProblem>;

    async fn say(&self, service: &ServiceId, run: u32, line: &str);

    async fn keep_within_limit(&self, service: &ServiceId, run: u32);

    async fn remove(&self, service: &ServiceId);
}
