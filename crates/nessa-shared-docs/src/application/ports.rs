use super::locked::Bytes;
use async_trait::async_trait;
use nessa_account_key::application::{Initiator, KeySecret};
use nessa_auth::domain::OrganizationId;
use nessa_cloud_contract::{
    ChangePart, KeyRef, LiveMessage, LiveMessageRequest, LivePage, Person, Refusal, RoomKeyRequest,
    UploadedContent,
};
use nessa_cloud_sealing::Entropy;
use nessa_docs::application::{DocMerge, LiveDocs};
use nessa_docs::domain::Author;
use std::collections::BTreeSet;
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
    pub key: Option<KeyRef>,
}

#[async_trait]
pub trait LiveService: Send + Sync {
    async fn page(&self, page: &str) -> Answer<LivePage>;

    async fn set_key(&self, room: &str, request: &RoomKeyRequest) -> Answer<LivePage>;

    async fn upload(&self, room: &str, digest: &str, bytes: Vec<u8>) -> Answer<UploadedContent>;

    async fn read(&self, room: &str, content: &UploadedContent) -> Answer<Vec<u8>>;

    async fn replace(&self, room: &str, content: &NewContent) -> Answer<LivePage>;

    async fn connect(&self, room: &str) -> Answer<RoomLine>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyProblem {
    Later,
    NotFound,
    PersonChanged,
    Refused,
}

#[async_trait]
pub trait PageKeys: Send + Sync {
    async fn key_for(&self, key: &str) -> Result<KeySecret, KeyProblem>;

    async fn open(&self, key: &KeyRef) -> Result<KeySecret, KeyProblem>;

    async fn open_of(&self, owner: &str, key: &KeyRef) -> Result<KeySecret, KeyProblem>;

    async fn check_code(&self, account: &str) -> Result<String, KeyProblem>;

    async fn readers(&self, key: &str) -> Result<BTreeSet<String>, KeyProblem>;

    async fn share(&self, key: &str, account: &str) -> Result<(), KeyProblem>;

    async fn stop_sharing(&self, by: Initiator, key: &str, account: &str)
        -> Result<(), KeyProblem>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotKnown;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JoinedPeople {
    pub owner: Option<String>,
    pub accounts: BTreeSet<String>,
    pub still_invited: usize,
}

#[async_trait]
pub trait PagePeople: Send + Sync {
    async fn joined(&self, page: &str) -> Result<JoinedPeople, NotKnown>;
}

#[async_trait]
pub trait LocalNames: Send + Sync {
    async fn name_of(&self, organization: &OrganizationId, author: &Author) -> Option<String>;
}

pub struct AppChange {
    pub part: ChangePart,
    pub by: Person,
    pub agent: Option<String>,
    pub at_ms: u64,
    pub plain: Bytes,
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
        saved: Option<Bytes>,
        changes: Vec<AppChange>,
        keeps_comments: bool,
    ) -> Result<Bytes, MovingProblem>;
}

#[derive(Clone)]
pub struct SharedDocPorts {
    pub live: Arc<dyn LiveService>,
    pub keys: Arc<dyn PageKeys>,
    pub docs: Arc<LiveDocs>,
    pub merge: Arc<dyn DocMerge>,
    pub names: Arc<dyn LocalNames>,
    pub moving: Arc<dyn AppMoving>,
    pub entropy: Arc<dyn Entropy>,
}
