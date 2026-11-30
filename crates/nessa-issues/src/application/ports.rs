//! What the issues service needs from outside: where issues are kept, the
//! wall clock, and Cedar's answer on what a thread may do to an issue.
use crate::domain::{
    AssignmentId, AssignmentRecord, Change, Entry, EntryId, ExternalIssue, ExternalProject, Issue,
    IssueId, IssueNumber, Owner, ProjectId, Role, Status, ThreadId,
};
use std::{future::Future, pin::Pin};

pub type IssueFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, StoreError>> + Send + 'a>>;

/// The store could not answer. Nothing was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    Unavailable,
}

/// A write the store refused, decided in the transaction that would have
/// written it. Nothing was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitRefusal {
    /// The issue moved on, or a thread's assignment the write depended on
    /// ended, since it was read.
    Stale,
    /// No such issue (or parent) for this owner.
    Missing,
    /// The project takes its issues from an outside tracker, and the issue
    /// would be a top-level one of Nessa's own.
    SourcedElsewhere,
    /// The issue would end up under itself.
    ParentCycle,
    /// The issue, with everything under it, would sit deeper than
    /// [`Issue::MAX_DEPTH`] levels.
    ParentTooDeep,
    /// A parent is in the same project.
    ParentOtherProject,
}

/// A place in an owner's issue changes: the store's incarnation and a
/// change number in it. Numbers come from one counter per owner, taken in
/// the transaction that writes, one per changed issue, so they follow the
/// order writes land (`IssueTimeline.tla`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IssueCursor {
    pub incarnation: String,
    pub change_seq: u64,
}

/// One page of an owner's issues, newest change first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuePage {
    pub issues: Vec<Issue>,
    /// The store's newest number, read with the page.
    pub head: IssueCursor,
    /// Issues with older changes than the last one here exist.
    pub more: bool,
    /// The `before` asked for was from another incarnation, or past the
    /// head, so this is the newest page.
    pub restarted: bool,
}

/// One page of a project's issues by number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberPage {
    pub issues: Vec<Issue>,
    /// No issue above the last one here is left.
    pub complete: bool,
}

/// Who appends an entry that changes no field, and what the store does
/// with it in the same transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Appender {
    /// The owner, from `surface`. When the issue has an open lead, the
    /// comment is owed to that lead's assignment (`issue_note_outbox`).
    Person { surface: String },
    /// A thread: written only while the facts Cedar permitted it on still
    /// hold.
    Thread(Decided),
}

/// Which issues to list. Closed issues are left out unless asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IssueFilter {
    pub project: Option<ProjectId>,
    pub include_closed: bool,
    pub status: Option<Status>,
}

/// What a new issue starts with: its fields, its lead when it opens with
/// one, and its `opened` entry. The store gives it its number and change
/// number, keeps the lead's assignment in the same transaction, and when
/// it opens under a parent, appends `subIssueOpened` to the parent.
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
    /// A person opens an issue: a top-level one only in a project that
    /// takes its issues from Nessa. Under a parent it opens anywhere.
    InNessaProject,
    /// The sync opens the one mirror of the outside issue `of` in a tracked
    /// project. The store keeps `of` as the issue's mirror identity, apart
    /// from the reference links a person adds.
    Mirror { of: ExternalIssue },
    /// A thread splits a sub-issue off `parent`: only while the parent is
    /// still at `version` and the facts Cedar permitted the split on still
    /// hold.
    Split {
        parent: IssueId,
        version: u64,
        decided: Decided,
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

    /// Up to `limit` issues, most recently changed first, below `before`
    /// (from the newest when `None`, or when `before` is from another
    /// incarnation or past the head, which the page says), with the head
    /// read in the same transaction.
    fn list(
        &self,
        owner: Owner,
        filter: IssueFilter,
        before: Option<IssueCursor>,
        limit: usize,
    ) -> IssueFuture<'_, IssuePage>;

    /// The store's incarnation and its newest change number for `owner`.
    fn head(&self, owner: Owner) -> IssueFuture<'_, IssueCursor>;

    /// Up to `limit` of `project`'s issues whose change number is above
    /// `after`, lowest first, each as it stands.
    fn changed_since(
        &self,
        owner: Owner,
        project: ProjectId,
        after: u64,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Issue>>;

    /// Up to `limit` of `project`'s issues numbered above `above`, by
    /// number: the open ones, and closed ones that changed in any way a
    /// reader sees (a field, an entry, a child moving in or out) at or
    /// after `closed_since` when it is given.
    fn by_number(
        &self,
        owner: Owner,
        project: ProjectId,
        above: u32,
        closed_since: Option<i64>,
        limit: usize,
    ) -> IssueFuture<'_, NumberPage>;

    /// An issue and its newest `limit` entries older than `before`, oldest
    /// first, read in one transaction.
    fn page(
        &self,
        owner: Owner,
        id: IssueId,
        before: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Option<(Issue, Vec<Entry>)>>;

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
    /// the assignments it ends; comments owed to an ended lead assignment
    /// are recalled. Refused, and nothing written, when the stored version
    /// is no longer `base`, or a new parent would break the tree rules
    /// (`issue-tree.md`).
    fn commit(
        &self,
        owner: Owner,
        base: u64,
        change: Change,
        entries: Vec<Entry>,
    ) -> IssueFuture<'_, Result<Issue, CommitRefusal>>;

    /// [`Self::commit`] for a thread's write: only while the facts Cedar
    /// permitted it on still hold, in the same transaction.
    fn commit_decided(
        &self,
        owner: Owner,
        base: u64,
        change: Change,
        entries: Vec<Entry>,
        decided: Decided,
    ) -> IssueFuture<'_, Result<Issue, CommitRefusal>>;

    /// Append an entry that changes no field; the issue's change number
    /// moves. A thread's entry is written only while the facts Cedar
    /// permitted it on still hold, and a person's comment is owed to the open lead's
    /// assignment, both decided in the same transaction.
    fn append(
        &self,
        owner: Owner,
        entry: Entry,
        by: Appender,
    ) -> IssueFuture<'_, Result<(), CommitRefusal>>;

    /// Whether `assignment` is still the issue's open lead assignment.
    fn lead_assignment_open(
        &self,
        owner: Owner,
        issue: IssueId,
        assignment: AssignmentId,
    ) -> IssueFuture<'_, bool>;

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

impl ThreadFacts {
    /// The facts of `thread` taking `action` on `issue` as it stands. The
    /// one way they are read: by the service before it asks Cedar, and by
    /// the store again in the transaction that writes, so the two compare.
    pub fn of(action: ThreadAction, issue: &Issue, thread: &ThreadId) -> Self {
        Self {
            action,
            role: issue.role_of(thread),
            closed: issue.status.is_closed(),
        }
    }
}

/// A thread's write and the facts Cedar permitted it on. The store reads
/// the facts again in the write's transaction and refuses the write as
/// stale when they differ, so the decision and the write are about one
/// state, whatever a policy reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decided {
    pub thread: ThreadId,
    pub facts: ThreadFacts,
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
