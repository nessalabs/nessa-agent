use async_trait::async_trait;
use nessa_auth_core::OrganizationId;
use nessa_cloud_contract::{
    ChangePart, LiveMessage, LiveMessageRequest, LivePage, Person, Refusal, UploadedContent,
};
use nessa_cloud_sealing::Entropy;
use nessa_docs::application::LiveDocs;
use nessa_docs::domain::Author;
use std::sync::Arc;
use tokio::sync::mpsc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceProblem {
    Unavailable,
    Malformed,
    SignInRequired,
    Refused(Box<Refusal>),
}

pub type Answer<T> = Result<T, ServiceProblem>;

pub struct RoomLine {
    pub send: mpsc::Sender<LiveMessageRequest>,
    pub receive: mpsc::Receiver<LiveMessage>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewContent {
    pub request: String,
    pub revision: u64,
    pub through: u64,
    pub content: UploadedContent,
}

#[async_trait]
pub trait LiveService: Send + Sync {
    async fn page(&self, page: &str) -> Answer<LivePage>;

    async fn upload(&self, room: &str, digest: &str, bytes: Vec<u8>) -> Answer<UploadedContent>;

    async fn read(&self, room: &str, content: &UploadedContent) -> Answer<Vec<u8>>;

    async fn replace(&self, room: &str, content: &NewContent) -> Answer<LivePage>;

    async fn connect(&self, room: &str) -> Answer<RoomLine>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotKnown;

#[async_trait]
pub trait LocalNames: Send + Sync {
    async fn name_of(&self, organization: &OrganizationId, author: &Author) -> Option<String>;
}

pub struct AppChange {
    pub part: ChangePart,
    pub by: Person,
    pub agent: Option<String>,
    pub at_ms: u64,
    pub plain: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovingProblem {
    SavedCopyUnreadable,
    NotMoved,
}

#[async_trait]
pub trait AppMoving: Send + Sync {
    fn most_given_bytes(&self) -> usize;

    async fn moved(
        &self,
        saved: Option<Vec<u8>>,
        changes: Vec<AppChange>,
        keeps_comments: bool,
    ) -> Result<Vec<u8>, MovingProblem>;
}

#[derive(Clone)]
pub struct SharedDocPorts {
    pub live: Arc<dyn LiveService>,
    pub docs: Arc<LiveDocs>,
    pub names: Arc<dyn LocalNames>,
    pub moving: Arc<dyn AppMoving>,
    pub entropy: Arc<dyn Entropy>,
}
