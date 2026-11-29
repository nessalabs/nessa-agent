//! What the issues service needs from outside: where issues are kept, the
//! wall clock, and Cedar's answer on what a thread may do to an issue.
use crate::domain::{
    AssignmentRecord, Change, Entry, EntryId, ExternalIssue, ExternalProject, Issue, IssueId,
    IssueNumber, Owner, ProjectId, Role, Status, ThreadId,
};
use std::{future::Future, pin::Pin};

pub type IssueFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, StoreError>> + Send + 'a>>;

/// The store could not answer. Nothing was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    Unavailable,
}

/// A write the store refused because the issue moved on, or because a
/// thread's assignment it depended on ended, since it was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitRefusal {
    Stale,
    Missing,
}

/// Which issues to list. Closed issues are left out unless asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IssueFilter {
    pub project: Option<ProjectId>,
    pub include_closed: bool,
    pub status: Option<Status>,
}

/// What a new issue starts with. The store gives it its number.
#[derive(Debug, Clone)]
pub struct NewIssue {
    pub issue: Issue,
    pub opened: Entry,
}

/// The one place issues, their assignments and their timeline are kept.
/// Each write is one transaction.
pub trait IssueStore: Send + Sync {
    /// Keep a new issue under the next number of its owner's, with its
    /// opening entry. The issue's own number is replaced.
    fn create(&self, owner: Owner, new: NewIssue) -> IssueFuture<'_, Issue>;

    fn read(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Option<Issue>>;

    fn read_number(&self, owner: Owner, number: IssueNumber) -> IssueFuture<'_, Option<Issue>>;

    /// Issues, most recently changed first.
    fn list(&self, owner: Owner, filter: IssueFilter, limit: usize) -> IssueFuture<'_, Vec<Issue>>;

    /// Entries oldest first, after `after` when given.
    fn entries(
        &self,
        owner: Owner,
        id: IssueId,
        after: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Entry>>;

    /// Store a change made from version `base`, with its entries, and end
    /// the assignments it ends. Refused, and nothing written, when the
    /// stored version is no longer `base`.
    fn commit(
        &self,
        owner: Owner,
        base: u64,
        change: Change,
        entries: Vec<Entry>,
    ) -> IssueFuture<'_, Result<Issue, CommitRefusal>>;

    /// Append an entry without changing the issue. When `holder` is given,
    /// the entry is written only while that thread still holds an open
    /// assignment on the issue, checked in the same transaction.
    fn append(
        &self,
        owner: Owner,
        entry: Entry,
        holder: Option<ThreadId>,
    ) -> IssueFuture<'_, Result<(), CommitRefusal>>;

    /// The open issues a thread is on, with the owner they belong to.
    fn assigned_to(&self, thread: ThreadId) -> IssueFuture<'_, Vec<(Owner, Issue)>>;

    /// Every assignment the issue has had, ended ones too, oldest first.
    fn assignments(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Vec<AssignmentRecord>>;

    /// The outside project `project` takes its issues from, if any.
    fn source(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, Option<ProjectSource>>;

    /// Take `project`'s issues from `source`, or from Nessa when `None`. A
    /// different outside project starts unread.
    fn set_source(
        &self,
        owner: Owner,
        project: ProjectId,
        source: Option<ExternalProject>,
    ) -> IssueFuture<'_, ()>;

    /// Record that `project` was read from `source` at `at`, only while it
    /// still takes its issues from there.
    fn mark_synced(
        &self,
        owner: Owner,
        project: ProjectId,
        source: ExternalProject,
        at: i64,
    ) -> IssueFuture<'_, ()>;
}

/// Where a project takes its issues from, and when it was last read there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSource {
    pub project: ExternalProject,
    pub synced_at: Option<i64>,
}

/// One open issue in an outside project, as the tracker tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutsideIssue {
    pub issue: ExternalIssue,
    pub title: String,
    pub body: String,
}

/// An outside project's open issues. `complete` is false when there were
/// more than one read may hold, so an issue missing from `issues` may still
/// be open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenIssues {
    pub issues: Vec<OutsideIssue>,
    pub complete: bool,
}

/// Why an outside project could not be read. Nothing was changed.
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
}

pub type SourceFuture<'a> =
    Pin<Box<dyn Future<Output = Result<OpenIssues, SourceError>> + Send + 'a>>;

/// Reads outside trackers. One adapter per tracker sits behind it; it only
/// ever reads.
pub trait ExternalIssues: Send + Sync {
    fn open_issues(&self, project: &ExternalProject) -> SourceFuture<'_>;
}

/// The wall clock, in milliseconds since the Unix epoch.
pub trait WallClock: Send + Sync {
    fn now_millis(&self) -> i64;
}

/// What a thread asks to do to an issue it may be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadAction {
    /// Post a comment: an update, a plan, a question it asked.
    Post,
    /// Move the issue's status.
    Move,
    /// Open a sub-issue under it, for its owner to hand out.
    Split,
}

/// The facts Cedar decides a thread's write from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadFacts {
    pub action: ThreadAction,
    /// The place the thread holds on the issue now, if any.
    pub role: Option<Role>,
    pub closed: bool,
}

/// Cedar's answer, with the policy ids that decided it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyAnswer {
    Permit { policy_ids: Box<[Box<str>]> },
    Deny { policy_ids: Box<[Box<str>]> },
}

/// The policy could not be evaluated. A write it would decide is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicyUnavailable;

/// May this thread do this to this issue, now?
pub trait IssuePolicyEvaluator: Send + Sync {
    fn evaluate(&self, facts: ThreadFacts) -> Result<PolicyAnswer, PolicyUnavailable>;
}
