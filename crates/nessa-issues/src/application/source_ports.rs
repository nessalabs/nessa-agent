use super::ports::IssueFuture;
use crate::domain::{GithubRepo, ProjectId};
use nessa_auth_ports::domain::Owner;
use std::{future::Future, pin::Pin};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceKind {
    Nessa,
    Github(GithubSource),
    Provider(uuid::Uuid),
}

impl SourceKind {
    pub fn mirrored_by(&self) -> Option<String> {
        match self {
            Self::Nessa => None,
            Self::Github(_) => Some(super::GITHUB_REGISTRATION.to_owned()),
            Self::Provider(registration) => Some(registration.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubSource {
    pub repo_id: u64,
    pub name: GithubRepo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState {
    Pending,
    Armed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutcome {
    Complete,
    Paging,
    NotConnected,
    Unauthorized,
    NotFound,
    Unreachable,
    RateLimited,
    TooManyChanges,
}

impl SyncOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Paging => "paging",
            Self::NotConnected => "not_connected",
            Self::Unauthorized => "unauthorized",
            Self::NotFound => "not_found",
            Self::Unreachable => "unreachable",
            Self::RateLimited => "rate_limited",
            Self::TooManyChanges => "too_many_changes",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "complete" => Self::Complete,
            "paging" => Self::Paging,
            "not_connected" => Self::NotConnected,
            "unauthorized" => Self::Unauthorized,
            "not_found" => Self::NotFound,
            "unreachable" => Self::Unreachable,
            "rate_limited" => Self::RateLimited,
            "too_many_changes" => Self::TooManyChanges,
            _ => return None,
        })
    }
}

impl From<SourceError> for SyncOutcome {
    fn from(error: SourceError) -> Self {
        match error {
            SourceError::NotConnected => Self::NotConnected,
            SourceError::Unauthorized => Self::Unauthorized,
            SourceError::NotFound => Self::NotFound,
            SourceError::Unreachable => Self::Unreachable,
            SourceError::RateLimited => Self::RateLimited,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRow {
    pub provider_revision: Option<u64>,
    pub kind: SourceKind,
    pub state: SourceState,
    pub version: u64,
    pub synced_at: Option<i64>,
    pub outcome: Option<SyncOutcome>,
    pub attempted_at: Option<i64>,
    pub pending_since: Option<i64>,
}

impl SourceRow {
    pub fn syncing(&self) -> Option<&GithubSource> {
        match (&self.kind, self.state) {
            (SourceKind::Github(github), SourceState::Armed) => Some(github),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceStale;

pub trait SourceStore: Send + Sync {
    fn checkpoint(
        &self,
        binding: super::provider::Binding,
    ) -> IssueFuture<'_, super::provider::Checkpoint>;
    fn apply_page(
        &self,
        binding: super::provider::Binding,
        before: super::provider::Checkpoint,
        page: super::provider::ShareablePage,
    ) -> IssueFuture<'_, ()>;
    fn source(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, Option<SourceRow>>;

    fn put_source(
        &self,
        owner: Owner,
        project: ProjectId,
        kind: SourceKind,
        expected: Option<u64>,
        at: i64,
    ) -> IssueFuture<'_, Result<SourceRow, SourceStale>>;

    fn put_pending(
        &self,
        owner: Owner,
        project: ProjectId,
        kind: SourceKind,
        at: i64,
    ) -> IssueFuture<'_, SourceRow>;

    fn arm(
        &self,
        owner: Owner,
        project: ProjectId,
        made: Option<SourceKind>,
        at: i64,
    ) -> IssueFuture<'_, Option<SourceRow>>;

    fn drop_pending(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, ()>;

    fn sweep_pending(&self, before: i64) -> IssueFuture<'_, usize>;

    fn armed_github(&self) -> IssueFuture<'_, Vec<(Owner, ProjectId, u64)>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoIdentity {
    pub id: u64,
    pub name: GithubRepo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceError {
    NotConnected,
    NotFound,
    Unauthorized,
    Unreachable,
    RateLimited,
}

pub type SourceFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, SourceError>> + Send + 'a>>;

pub trait GithubRepos: Send + Sync {
    fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity>;
}
