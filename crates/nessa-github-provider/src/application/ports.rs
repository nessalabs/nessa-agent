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
    async fn issue(&self, at: Generation, handle: &str) -> Result<Option<GithubIssue>, Upstream>;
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
