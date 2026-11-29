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
    /// The project takes its issues from an outside tracker.
    SourcedElsewhere,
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
    /// What must still hold in the same transaction for the issue to open.
    pub only_if: Opening,
}

/// The facts a new issue was decided on, checked again by the store in the
/// transaction that inserts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    /// A person opens a top-level issue: only in a project that takes its
    /// issues from Nessa.
    InNessaProject,
    /// The sync opens the one mirror of the outside issue `of` in a tracked
    /// project. The store keeps `of` as the issue's mirror identity, apart
    /// from the reference links a person adds.
    Mirror { of: ExternalIssue },
    /// A thread splits a sub-issue off `parent`: only while the parent is
    /// still at `version`, still open, and `lead` still leads it.
    Split {
        parent: IssueId,
        version: u64,
        lead: ThreadId,
    },
}

/// The one place issues, their assignments and their timeline are kept.
/// Each write is one transaction.
pub trait IssueStore: Send + Sync {
    /// Keep a new issue under the next number of its owner's, with its
    /// opening entry, while `new.only_if` still holds. The issue's own
    /// number is replaced. Refused, and nothing written, otherwise.
    fn create(&self, owner: Owner, new: NewIssue) -> IssueFuture<'_, Result<Issue, CommitRefusal>>;

    fn read(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Option<Issue>>;

    fn read_number(&self, owner: Owner, number: IssueNumber) -> IssueFuture<'_, Option<Issue>>;

    /// Issues, most recently changed first.
    fn list(&self, owner: Owner, filter: IssueFilter, limit: usize) -> IssueFuture<'_, Vec<Issue>>;

    /// The newest `limit` entries older than `before` (the newest of all
    /// when `None`), oldest first.
    fn entries(
        &self,
        owner: Owner,
        id: IssueId,
        before: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Entry>>;

    /// One entry of the issue.
    fn entry(&self, owner: Owner, id: IssueId, entry: EntryId) -> IssueFuture<'_, Option<Entry>>;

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
    /// The issue in `project` that mirrors `of`, open or closed.
    fn mirror_of(
        &self,
        owner: Owner,
        project: ProjectId,
        of: ExternalIssue,
    ) -> IssueFuture<'_, Option<Issue>>;

    /// Every open mirror in `project`, with the outside issue it mirrors.
    /// Not cut to a page: the sync reconciles all of them.
    fn open_mirrors(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> IssueFuture<'_, Vec<(ExternalIssue, Issue)>>;

    /// Keep Cedar's decisions, all in one transaction. Answers only once
    /// they are stored; the store task finishes even if the caller has gone.
    fn record_decisions(&self, decisions: Vec<DecisionRecord>) -> IssueFuture<'_, ()>;

    /// Every decision kept on one of the owner's issues, oldest first.
    fn decisions(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Vec<DecisionRecord>>;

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
    /// Read the issue: its description and timeline.
    Read,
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

/// One Cedar decision on a thread's read or write, as it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRecord {
    pub owner: Owner,
    pub issue: IssueId,
    /// The issue's version the facts were read at.
    pub version: u64,
    pub thread: ThreadId,
    pub facts: ThreadFacts,
    /// Cedar's answer, or `Err` when it could not be evaluated.
    pub answer: Result<PolicyAnswer, PolicyUnavailable>,
    /// When the decision was made, by the service's clock.
    pub at: i64,
}

/// May this thread do this to this issue, now?
pub trait IssuePolicyEvaluator: Send + Sync {
    fn evaluate(&self, facts: ThreadFacts) -> Result<PolicyAnswer, PolicyUnavailable>;
}
