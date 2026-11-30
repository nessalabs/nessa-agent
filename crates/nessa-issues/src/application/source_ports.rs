//! What a project's outside issue source needs: where the source and its
//! mirror links are kept ([`SourceStore`]), and the tracker's reads
//! ([`ExternalIssues`], one adapter per tracker, which only ever reads).
//!
//! The statecharts are `docs/state/services/gateway/issue-source-sync.md`
//! (the source, its version fence and the runner) and
//! `issue-mirror-follow.md` (what one read does to a mirror).
use super::ports::{IssueFuture, NewIssue};
use crate::domain::{Change, Entry, GithubRepo, Issue, IssueId, Owner, ProjectId, Seen};
use std::{future::Future, pin::Pin};

/// Where a project takes its issues from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceKind {
    Nessa,
    Github(GithubSource),
}

/// A GitHub repository, by GitHub's numeric id, which a rename or a
/// transfer keeps, and the name it was last read under, for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubSource {
    pub repo_id: u64,
    pub name: GithubRepo,
}

/// A source made with its project is pending until the project exists;
/// nothing syncs it until it is armed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState {
    Pending,
    Armed,
}

/// How the last sync of the current source version ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutcome {
    Complete,
    /// The first read is still paging through the repository.
    Paging,
    NotConnected,
    Unauthorized,
    NotFound,
    Unreachable,
    RateLimited,
    /// More changed since the watermark than one scan may list (a bulk
    /// import): nothing past it was taken, and the next scan starts over.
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

/// A project's source as the store keeps it. `version` moves on with every
/// change of source, back to an earlier one too; everything a sync writes
/// names the version it read. The sync fields are this version's only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRow {
    pub kind: SourceKind,
    pub state: SourceState,
    pub version: u64,
    /// Every change on GitHub before this time (Unix seconds) has been
    /// applied. The next scan lists what changed from it on.
    pub watermark: Option<i64>,
    /// The scan under way, if one is.
    pub scan: Option<Scan>,
    /// Issues read so far by this version's first sync.
    pub read: u64,
    pub synced_at: Option<i64>,
    pub outcome: Option<SyncOutcome>,
    pub attempted_at: Option<i64>,
    /// When the deletion sweep last ran, and the issue number it goes on
    /// after.
    pub swept_at: Option<i64>,
    pub sweep_after: u64,
    pub pending_since: Option<i64>,
}

/// One pass over the issues changed since `since`, listed oldest created
/// first. That order never moves under the scan: an issue's creation time
/// is fixed, one changed meanwhile stays in the listing, and a new one
/// lands at its end. So `offset`, the entries listed so far (pull requests
/// counted), stays a true position however many share one second, until
/// an entry before it goes (a deleted or transferred issue): then each
/// later one moves one place back. `last` is the entry it listed last, so
/// that move can be seen, and the scan started over rather than step past
/// an entry it never read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scan {
    pub since: Option<i64>,
    /// When it started (Unix seconds), less a margin for the clocks: what
    /// changes from here on is listed by the next scan.
    pub began: i64,
    pub offset: u32,
    /// The number of the entry at `offset - 1`, when it listed one.
    pub last: Option<u64>,
    /// The earliest change it listed but could not take: the next scan
    /// starts no later.
    pub floor: Option<i64>,
}

impl Scan {
    /// Where the next scan starts once this one has listed everything.
    pub fn watermark(&self) -> i64 {
        self.floor.map_or(self.began, |floor| floor.min(self.began))
    }
}

impl SourceRow {
    /// The repository an armed GitHub source syncs, if this is one.
    pub fn syncing(&self) -> Option<&GithubSource> {
        match (&self.kind, self.state) {
            (SourceKind::Github(github), SourceState::Armed) => Some(github),
            _ => None,
        }
    }
}

/// What the sync last saw of a mirror's outside issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorLink {
    pub issue: IssueId,
    pub seen: Seen,
    /// The outside issue's `updated_at` then, Unix seconds.
    pub seen_updated_at: i64,
    pub body_hash: String,
}

/// What a sync write records on a mirror's link, in the same transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seeing {
    pub repo_id: u64,
    pub number: u64,
    pub seen: Seen,
    pub updated_at: i64,
    pub body_hash: String,
}

/// Why the store took no part of a sync write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fenced {
    /// The project's source moved on since the run read it, or is no longer
    /// an armed GitHub source. The run ends.
    SourceMoved,
    /// The issue moved on since it was read. The next run tries again.
    Stale,
    /// The outside issue already has a mirror.
    Taken,
}

/// A `set_source` named a version that is no longer the stored one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceStale;

/// The one place projects' sources and mirror links are kept. Every sync
/// write is one transaction that also checks the source version.
pub trait SourceStore: Send + Sync {
    fn source(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, Option<SourceRow>>;

    /// Take `project`'s issues from `kind`, moving the version on, and start
    /// the new setting unread. Its state is the stored one, read in the same
    /// transaction: a pending source stays pending, an armed one armed, and
    /// a new one is armed. Setting what is in force already changes nothing.
    /// With `expected`, only while the stored version is that one (0 when
    /// none is stored).
    fn put_source(
        &self,
        owner: Owner,
        project: ProjectId,
        kind: SourceKind,
        expected: Option<u64>,
        at: i64,
    ) -> IssueFuture<'_, Result<SourceRow, SourceStale>>;

    /// Keep `kind` pending for a project about to be made, in one
    /// transaction: stored when there is none, left as it is when an armed
    /// source is there (another create made the project first) or the same
    /// one is, and in place of any other pending one otherwise.
    fn put_pending(
        &self,
        owner: Owner,
        project: ProjectId,
        kind: SourceKind,
        at: i64,
    ) -> IssueFuture<'_, SourceRow>;

    /// A pending source, armed: its project exists now. The version stays.
    /// With `made`, the project was made asking for that source, so it is
    /// stored armed when no source is there at all or another one is
    /// pending (a refused create under the same request removed or replaced
    /// it). An armed one stays as it is. In one transaction; answers the row when it armed one.
    fn arm(
        &self,
        owner: Owner,
        project: ProjectId,
        made: Option<SourceKind>,
        at: i64,
    ) -> IssueFuture<'_, Option<SourceRow>>;

    /// Remove a pending source whose project was never made.
    fn drop_pending(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, ()>;

    /// Remove every pending source older than `before`. Answers how many.
    fn sweep_pending(&self, before: i64) -> IssueFuture<'_, usize>;

    /// Every armed GitHub source, with its owner and project.
    fn armed_github(&self) -> IssueFuture<'_, Vec<(Owner, ProjectId, u64)>>;

    /// The mirror of outside issue `number` of repository `repo_id`.
    fn mirror(
        &self,
        owner: Owner,
        project: ProjectId,
        repo_id: u64,
        number: u64,
    ) -> IssueFuture<'_, Option<MirrorLink>>;

    /// Open a mirror and its link, at source version `version`.
    fn open_mirror(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        new: NewIssue,
        seeing: Seeing,
    ) -> IssueFuture<'_, Result<Issue, Fenced>>;

    /// Record what the sync saw of a mirror's outside issue and, when it
    /// changed the mirror, commit that change from the mirror's version
    /// `base`, all at source version `version`.
    fn follow(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        change: Option<(u64, Change, Vec<Entry>)>,
        seeing: Seeing,
    ) -> IssueFuture<'_, Result<Option<Issue>, Fenced>>;

    /// Record how far the scan is, or, with `scan` none, that it listed
    /// everything and the watermark moved; and count what was read.
    fn advance(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        watermark: Option<i64>,
        scan: Option<Scan>,
        read: u64,
    ) -> IssueFuture<'_, Result<(), Fenced>>;

    /// How a run ended, at `at`. `synced` marks the source synced then.
    fn finish(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        outcome: SyncOutcome,
        at: i64,
        synced: bool,
    ) -> IssueFuture<'_, Result<(), Fenced>>;

    /// The repository is called `name` now. The version stays.
    fn rename(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        name: GithubRepo,
    ) -> IssueFuture<'_, Result<(), Fenced>>;

    /// Up to `limit` open mirrors of repository `repo_id` not seen gone,
    /// numbered after `after`, by number, with that number.
    fn sweep_page(
        &self,
        owner: Owner,
        project: ProjectId,
        repo_id: u64,
        after: u64,
        limit: usize,
    ) -> IssueFuture<'_, Vec<(u64, Issue)>>;

    /// The sweep ran at `at` and goes on after issue `after` next time.
    fn swept(
        &self,
        owner: Owner,
        project: ProjectId,
        version: u64,
        at: i64,
        after: u64,
    ) -> IssueFuture<'_, Result<(), Fenced>>;
}

/// Whether an outside issue is open, and how it was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutsideState {
    Open,
    Closed,
    /// Closed as not planned: Canceled here.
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

/// One outside issue as the tracker tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutsideIssue {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub state: OutsideState,
    /// Unix seconds.
    pub updated_at: i64,
    /// Where a person reads it.
    pub url: String,
}

/// One page of a repository's issues changed since a time, the oldest
/// created first. `listed` counts every entry GitHub listed, pull requests
/// too, which are left out of `issues`; `full` says the page held all it
/// could, so more may follow; `last` is the number of its last entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedPage {
    pub issues: Vec<OutsideIssue>,
    pub listed: u32,
    pub last: Option<u64>,
    pub full: bool,
}

/// One outside issue read by its own number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    Found(OutsideIssue),
    /// 404 or 410: deleted, or no longer this sign-in's to read.
    Missing,
    /// Transferred elsewhere.
    Moved,
}

/// A repository as the tracker names it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoIdentity {
    pub id: u64,
    pub name: GithubRepo,
}

/// Why an outside tracker could not be read. Nothing was changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceError {
    /// No sign-in to that tracker.
    NotConnected,
    /// The tracker has no such project, or it is not this sign-in's to read.
    NotFound,
    /// The tracker refused the sign-in.
    Unauthorized,
    /// The tracker did not answer, or answered with something unreadable.
    Unreachable,
    /// The tracker's rate limit.
    RateLimited,
}

pub type SourceFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, SourceError>> + Send + 'a>>;

/// Reads an outside tracker. It only ever reads.
pub trait ExternalIssues: Send + Sync {
    /// The repository called `name`.
    fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity>;
    /// The repository GitHub numbers `id`.
    fn repository(&self, id: u64) -> SourceFuture<'_, RepoIdentity>;
    /// Its issues changed at or after `since`, oldest created first, from
    /// the `offset`th entry on: one page, as large as the tracker answers.
    fn changed(&self, id: u64, since: Option<i64>, offset: u32) -> SourceFuture<'_, ChangedPage>;
    /// The number of the entry just before the `offset`th in that same
    /// listing, pull requests counted, or none when there is none. Read
    /// now, so it says where that entry is now.
    fn number_before(
        &self,
        id: u64,
        since: Option<i64>,
        offset: u32,
    ) -> SourceFuture<'_, Option<u64>>;
    /// Its issue `number`.
    fn issue(&self, id: u64, number: u64) -> SourceFuture<'_, Look>;
}
