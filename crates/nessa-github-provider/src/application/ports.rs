use super::sign_in::Generation;
use crate::domain::{intent::IntentRecord, issue::GithubIssue, reaction::Reaction};
use async_trait::async_trait;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repository {
    pub id: u64,
    pub node: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuePage {
    pub issues: Vec<GithubIssue>,
    pub end: Option<String>,
    pub has_next: bool,
    pub server_time: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upstream {
    Revoked,
    Gone,
    RateLimited,
    Unavailable,
}

pub const NODES_PER_ASK: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whereabouts {
    Here,
    MovedTo { repository: u64, number: u64 },
    Gone,
}

#[async_trait]
pub trait GithubIssues: Send + Sync {
    fn authority(&self) -> Result<Generation, Upstream>;
    async fn repository(&self, at: Generation, id: u64) -> Result<Repository, Upstream>;
    async fn issues(
        &self,
        at: Generation,
        repository: &Repository,
        since: Option<i64>,
        after: Option<&str>,
    ) -> Result<IssuePage, Upstream>;
    async fn issue(&self, at: Generation, node: &str) -> Result<Option<GithubIssue>, Upstream>;
    async fn repositories_of(
        &self,
        at: Generation,
        nodes: &[String],
    ) -> Result<Vec<Option<u64>>, Upstream>;
    async fn whereabouts(
        &self,
        at: Generation,
        repository: u64,
        number: u64,
    ) -> Result<Whereabouts, Upstream>;
    async fn add_comment(
        &self,
        at: Generation,
        subject: &str,
        body: &str,
    ) -> Result<String, Upstream>;
    async fn set_reaction(
        &self,
        at: Generation,
        subject: &str,
        reaction: Reaction,
        on: bool,
    ) -> Result<(), Upstream>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordUnavailable;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    Mine,
    Taken,
}

pub trait IntentRecords: Send + Sync {
    fn read(&self, intent: &str) -> Result<Option<IntentRecord>, RecordUnavailable>;
    fn claim(&self, intent: &str) -> Result<Claim, RecordUnavailable>;
    fn write(&self, intent: &str, record: &IntentRecord) -> Result<(), RecordUnavailable>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub number: u64,
    pub handle: String,
    pub node: String,
}

pub trait Lineage: Send + Sync {
    fn handle_of(&self, node: &str) -> Result<Option<String>, RecordUnavailable>;
    fn node_of(&self, handle: &str) -> Result<Option<String>, RecordUnavailable>;
    fn follow(&self, node: &str, handle: &str) -> Result<(), RecordUnavailable>;
    fn place(&self, repository: u64, placed: &Placed) -> Result<(), RecordUnavailable>;
    fn placed(&self, repository: u64) -> Result<Vec<Placed>, RecordUnavailable>;
    fn repositories(&self) -> Result<Vec<u64>, RecordUnavailable>;
    fn unplace(&self, repository: u64, number: u64) -> Result<(), RecordUnavailable>;
}
