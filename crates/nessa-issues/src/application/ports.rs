use crate::domain::{
    Actor, AskedFor, AssignmentId, AssignmentRecord, Change, Entry, EntryId, Issue, IssueId,
    IssueNumber, ProjectId, Role, Status, ThreadId,
};
use nessa_auth_ports::domain::{OrganizationId, Owner, OwnerRef, PrincipalId};
use std::{future::Future, pin::Pin};

pub type IssueFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, StoreError>> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitRefusal {
    Stale,
    Missing,
    SourcedElsewhere,
    ParentCycle,
    ParentTooDeep,
    ParentOtherProject,
    Reused,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IssueCursor {
    pub incarnation: String,
    pub change_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuePage {
    pub issues: Vec<Issue>,
    pub head: IssueCursor,
    pub more: bool,
    pub restarted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OldClosed {
    pub until: u64,
    pub since: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberPage {
    pub issues: Vec<Issue>,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectCount {
    pub project: ProjectId,
    pub open: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueActivity {
    pub owner: Owner,
    pub actor: Actor,
    pub created: u32,
    pub closed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Appender {
    Person { surface: String },
    Shared,
    Thread(Decided),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IssueFilter {
    pub project: Option<ProjectId>,
    pub include_closed: bool,
    pub status: Option<Status>,
}

#[derive(Debug, Clone)]
pub struct NewIssue {
    pub issue: Issue,
    pub opened: Entry,
    pub only_if: Opening,
    pub asked: Option<AskedFor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    InNessaProject,
    Mirror,
    Split {
        parent: IssueId,
        version: u64,
        decided: Decided,
    },
}

pub trait IssueStore: Send + Sync {
    fn create(&self, owner: Owner, new: NewIssue) -> IssueFuture<'_, Result<Issue, CommitRefusal>>;

    fn made_before(
        &self,
        owner: Owner,
        id: IssueId,
        asked: AskedFor,
    ) -> IssueFuture<'_, Option<Result<Issue, CommitRefusal>>>;

    fn read(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Option<Issue>>;

    fn owner_of(&self, organization: OrganizationId, id: IssueId)
        -> IssueFuture<'_, Option<Owner>>;

    fn read_number(&self, owner: Owner, number: IssueNumber) -> IssueFuture<'_, Option<Issue>>;

    fn list(
        &self,
        owner: Owner,
        filter: IssueFilter,
        before: Option<IssueCursor>,
        limit: usize,
    ) -> IssueFuture<'_, IssuePage>;

    fn head(&self, owner: Owner) -> IssueFuture<'_, IssueCursor>;

    fn changed_since(
        &self,
        owner: Owner,
        project: Option<ProjectId>,
        after: u64,
        closed: OldClosed,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Issue>>;

    fn project_counts(&self, owner: Owner) -> IssueFuture<'_, Vec<ProjectCount>>;

    fn activity(
        &self,
        organization: OrganizationId,
        from_ms: i64,
        to_ms: i64,
    ) -> IssueFuture<'_, Vec<IssueActivity>>;

    fn children(
        &self,
        owner: Owner,
        project: ProjectId,
        parent: IssueId,
        above: u32,
        limit: usize,
    ) -> IssueFuture<'_, Option<NumberPage>>;

    fn page(
        &self,
        owner: Owner,
        id: IssueId,
        before: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Option<(Issue, Vec<Entry>)>>;

    fn entries(
        &self,
        owner: Owner,
        id: IssueId,
        before: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Entry>>;

    fn entry(&self, owner: Owner, id: IssueId, entry: EntryId) -> IssueFuture<'_, Option<Entry>>;

    fn commit(
        &self,
        owner: Owner,
        base: u64,
        change: Change,
        entries: Vec<Entry>,
    ) -> IssueFuture<'_, Result<Issue, CommitRefusal>>;

    fn commit_decided(
        &self,
        owner: Owner,
        base: u64,
        change: Change,
        entries: Vec<Entry>,
        decided: Decided,
    ) -> IssueFuture<'_, Result<Issue, CommitRefusal>>;

    fn append(
        &self,
        owner: Owner,
        entry: Entry,
        by: Appender,
        asked: Option<AskedFor>,
    ) -> IssueFuture<'_, Result<Entry, CommitRefusal>>;

    fn lead_assignment_open(
        &self,
        owner: Owner,
        issue: IssueId,
        assignment: AssignmentId,
    ) -> IssueFuture<'_, bool>;

    fn record_decisions(&self, decisions: Vec<DecisionRecord>) -> IssueFuture<'_, ()>;

    fn decisions(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Vec<DecisionRecord>>;

    fn assigned_to(&self, thread: ThreadId) -> IssueFuture<'_, Vec<(Owner, Issue)>>;

    fn assignments(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Vec<AssignmentRecord>>;
}

pub trait WallClock: Send + Sync {
    fn now_millis(&self) -> i64;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadAction {
    Read,
    Post,
    Move,
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadFacts {
    pub action: ThreadAction,
    pub role: Option<Role>,
    pub closed: bool,
}

impl ThreadFacts {
    pub fn of(action: ThreadAction, issue: &Issue, thread: &ThreadId) -> Self {
        Self {
            action,
            role: issue.role_of(thread),
            closed: issue.status.is_closed(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decided {
    pub thread: ThreadId,
    pub facts: ThreadFacts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyAnswer {
    Permit { policy_ids: Box<[Box<str>]> },
    Deny { policy_ids: Box<[Box<str>]> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicyUnavailable;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRecord {
    pub owner: Owner,
    pub issue: IssueId,
    pub version: u64,
    pub thread: ThreadId,
    pub facts: ThreadFacts,
    pub answer: Result<PolicyAnswer, PolicyUnavailable>,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GithubReader {
    Person {
        organization: OrganizationId,
        principal: PrincipalId,
    },
    Thread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubReadFacts {
    pub reader: GithubReader,
    pub owner: Owner,
    pub holds_sign_in: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardFacts {
    pub organization: OrganizationId,
    pub principal: PrincipalId,
    pub owner: Owner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedAction {
    Read,
    Comment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedFacts {
    pub organization: OrganizationId,
    pub principal: PrincipalId,
    pub owner: Owner,
    pub project: ProjectId,
    pub issue: Option<IssueId>,
    pub action: SharedAction,
}

pub trait IssuePolicyEvaluator: Send + Sync {
    fn evaluate(&self, facts: ThreadFacts) -> Result<PolicyAnswer, PolicyUnavailable>;
    fn read_github(&self, facts: GithubReadFacts) -> Result<PolicyAnswer, PolicyUnavailable>;
    fn provider_action(
        &self,
        _facts: BoardFacts,
        _binding: &super::provider::Binding,
        _action: super::provider::ProviderAction,
    ) -> Result<PolicyAnswer, PolicyUnavailable> {
        Err(PolicyUnavailable)
    }
    fn use_board(&self, facts: BoardFacts) -> Result<PolicyAnswer, PolicyUnavailable>;
    fn use_shared(&self, facts: SharedFacts) -> Result<PolicyAnswer, PolicyUnavailable>;
    fn share(
        &self,
        facts: BoardFacts,
        grantee: Option<&OwnerRef>,
    ) -> Result<PolicyAnswer, PolicyUnavailable>;
}
