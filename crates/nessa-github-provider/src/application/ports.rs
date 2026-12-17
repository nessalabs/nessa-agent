//! What the provider asks of GitHub and of its own data directory. The
//! infrastructure implements these; tests substitute them.
use crate::domain::{intent::IntentRecord, issue::GithubIssue, reaction::Reaction};
use async_trait::async_trait;

/// A repository the signed-in person can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repository {
    pub id: u64,
    /// GraphQL node id.
    pub node: String,
    /// `owner/name` now.
    pub name: String,
}

/// One page of a repository's issues, oldest created first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuePage {
    pub issues: Vec<GithubIssue>,
    /// GitHub's page cursor after the last issue.
    pub end: Option<String>,
    pub has_next: bool,
    /// GitHub's clock when it answered (its `Date` header), Unix seconds.
    pub server_time: i64,
}

/// Why GitHub gave no usable answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upstream {
    /// Not signed in, the sign-in refused, or the thing not visible to it.
    Revoked,
    RateLimited,
    /// No answer, or one this provider cannot read. For a write the effect
    /// is not known.
    Unavailable,
}

#[async_trait]
pub trait GithubIssues: Send + Sync {
    /// The repository with this numeric id, as the signed-in person sees it.
    async fn repository(&self, id: u64) -> Result<Repository, Upstream>;
    /// One page of the repository's issues updated at or after `since`
    /// (every issue when `None`), after GitHub's page cursor `after`.
    async fn issues(
        &self,
        repository: &Repository,
        since: Option<i64>,
        after: Option<&str>,
    ) -> Result<IssuePage, Upstream>;
    /// One issue by its node id, read whole; `None` when it does not exist,
    /// is not an issue, or the sign-in cannot see it.
    async fn issue(&self, handle: &str) -> Result<Option<GithubIssue>, Upstream>;
    /// Post a comment on the issue or pull request `subject` (a node id);
    /// the new comment's node id.
    async fn add_comment(&self, subject: &str, body: &str) -> Result<String, Upstream>;
    /// Give or take back the signed-in person's `reaction` on `subject`.
    /// GitHub treats both as idempotent.
    async fn set_reaction(
        &self,
        subject: &str,
        reaction: Reaction,
        on: bool,
    ) -> Result<(), Upstream>;
}

/// The intent record could not be read or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordUnavailable;

/// The provider's own record of comment intents, kept in its data directory.
/// A write returns only once it is durable.
pub trait IntentRecords: Send + Sync {
    fn read(&self, intent: &str) -> Result<Option<IntentRecord>, RecordUnavailable>;
    fn write(&self, intent: &str, record: &IntentRecord) -> Result<(), RecordUnavailable>;
}
