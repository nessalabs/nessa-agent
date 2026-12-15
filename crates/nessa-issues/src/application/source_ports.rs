use super::ports::{IssueFuture, NewIssue};
use crate::domain::{Change, Entry, GithubRepo, Issue, IssueId, ProjectId, Seen};
use nessa_auth::domain::Owner;
use std::{future::Future, pin::Pin};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceKind {
    Nessa,
    Github(GithubSource),
    Provider(uuid::Uuid),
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
    pub watermark: Option<i64>,
    pub scan: Option<Scan>,
    pub read: u64,
    pub synced_at: Option<i64>,
    pub outcome: Option<SyncOutcome>,
    pub attempted_at: Option<i64>,
    pub swept_at: Option<i64>,
    pub sweep_after: u64,
    pub pending_since: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scan {
    pub since: Option<i64>,
    pub began: i64,
    pub offset: u32,
    pub last: Option<u64>,
    pub floor: Option<i64>,
}

impl Scan {
    pub fn advance(&mut self, page: &ChangedPage, boundary_moved: bool) -> bool {
        if boundary_moved {
            self.offset = 0;
            self.last = None;
        } else {
            self.offset = self.offset.saturating_add(page.listed);
            self.last = page.last.or(self.last);
        }
        page.full || boundary_moved
    }

    pub fn watermark(&self) -> i64 {
        self.floor.map_or(self.began, |floor| floor.min(self.began))
    }
}

impl SourceRow {
    pub fn syncing(&self) -> Option<&GithubSource> {
        match (&self.kind, self.state) {
            (SourceKind::Github(github), SourceState::Armed) => Some(github),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorLink {
    pub issue: IssueId,
    pub seen: Seen,
    pub seen_updated_at: i64,
    pub body_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seeing {
    pub repo_id: u64,
    pub number: u64,
    pub seen: Seen,
    pub updated_at: i64,
    pub body_hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fenced {
    SourceMoved,
    Stale,
    Taken,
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

    fn mirror(
        &self,
        owner: Owner,
        project: ProjectId,
        repo_id: u64,
        number: u64,
    ) -> IssueFuture<'_, Option<MirrorLink>>;

    fn open_mirror(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        new: NewIssue,
        seeing: Seeing,
    ) -> IssueFuture<'_, Result<Issue, Fenced>>;

    fn follow(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        change: Option<(u64, Change, Vec<Entry>)>,
        seeing: Seeing,
    ) -> IssueFuture<'_, Result<Option<Issue>, Fenced>>;

    fn advance(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        watermark: Option<i64>,
        scan: Option<Scan>,
        read: u64,
    ) -> IssueFuture<'_, Result<(), Fenced>>;

    fn finish(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        outcome: SyncOutcome,
        at: i64,
        synced: bool,
    ) -> IssueFuture<'_, Result<(), Fenced>>;

    fn rename(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        name: GithubRepo,
    ) -> IssueFuture<'_, Result<(), Fenced>>;

    fn sweep_page(
        &self,
        owner: Owner,
        project: ProjectId,
        repo_id: u64,
        after: u64,
        limit: usize,
    ) -> IssueFuture<'_, Vec<(u64, Issue)>>;

    fn swept(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        at: i64,
        after: u64,
    ) -> IssueFuture<'_, Result<(), Fenced>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutsideState {
    Open,
    Closed,
    NotPlanned,
}

impl OutsideState {
    pub fn seen(self) -> Seen {
        match self {
            Self::Open => Seen::Open,
            Self::Closed | Self::NotPlanned => Seen::Closed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutsideIssue {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub state: OutsideState,
    pub updated_at: i64,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedPage {
    pub issues: Vec<OutsideIssue>,
    pub listed: u32,
    pub last: Option<u64>,
    pub full: bool,
    pub server_time: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    Found(OutsideIssue),
    Missing,
    Moved,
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

pub trait ExternalIssues: Send + Sync {
    fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity>;
    fn repository(&self, id: u64) -> SourceFuture<'_, RepoIdentity>;
    fn changed(&self, id: u64, since: Option<i64>, offset: u32) -> SourceFuture<'_, ChangedPage>;
    fn number_before(
        &self,
        id: u64,
        since: Option<i64>,
        offset: u32,
    ) -> SourceFuture<'_, Option<u64>>;
    fn issue(&self, id: u64, number: u64) -> SourceFuture<'_, Look>;
}
