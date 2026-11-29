//! The issues service: every way a person or a thread reads or changes an
//! issue, each decided by the issue itself (`domain::Issue`), Cedar for what
//! a thread may do, and the store's versioned commit.
//!
//! ```text
//! product methods ─┐                      ┌─▶ Issue (the move exists?)
//!                  ├─▶ IssuesService ─────┼─▶ IssuePolicyEvaluator (may this thread?)
//! thread tools ────┘                      └─▶ IssueStore (version still current?)
//! ```
//! Arrows are calls.
use super::ports::{
    CommitRefusal, IssueFilter, IssuePolicyEvaluator, IssueStore, NewIssue, PolicyAnswer,
    StoreError, ThreadAction, ThreadFacts, WallClock,
};
use crate::domain::{
    Actor, AgentMove, AssignmentRecord, Change, CommentBody, DecisionRef, Description, Entry,
    EntryId, EntryKind, ExternalIssue, Intent, Issue, IssueEdit, IssueEvent, IssueId, IssueNumber,
    IssueRefusal, Labels, Owner, PersonMove, Priority, ProjectId, Status, ThreadId, Title,
};
use std::sync::Arc;

/// Why a read or a write did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueError {
    /// No such issue for this owner, or none this thread is on.
    NotFound,
    /// The change was based on a version that is no longer current.
    Stale,
    /// The issue does not allow that change from where it stands.
    Refused(IssueRefusal),
    /// Cedar did not permit this thread's write; the ids are the policies that decided.
    NotPermitted { policy_ids: Box<[Box<str>]> },
    /// The policy could not be evaluated, so the write was refused.
    PolicyUnavailable,
    /// The store could not answer. Nothing was written.
    Unavailable,
}

impl From<StoreError> for IssueError {
    fn from(_: StoreError) -> Self {
        Self::Unavailable
    }
}

impl From<IssueRefusal> for IssueError {
    fn from(refusal: IssueRefusal) -> Self {
        match refusal {
            IssueRefusal::Stale => Self::Stale,
            other => Self::Refused(other),
        }
    }
}

impl From<CommitRefusal> for IssueError {
    fn from(refusal: CommitRefusal) -> Self {
        match refusal {
            CommitRefusal::Stale => Self::Stale,
            CommitRefusal::Missing => Self::NotFound,
        }
    }
}

/// How an issue is named in a request: by identity, or by its `#number`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueRef {
    Id(IssueId),
    Number(IssueNumber),
}

/// What a new issue is opened with.
#[derive(Debug, Clone)]
pub struct CreateIssue {
    pub project: ProjectId,
    pub title: Title,
    pub description: Description,
    pub priority: Priority,
    pub labels: Labels,
    pub parent: Option<IssueRef>,
    pub external: Vec<ExternalIssue>,
    /// Hand the lead to this thread as the issue opens.
    pub lead: Option<ThreadId>,
}

/// A change a person makes, by its kind.
#[derive(Debug, Clone)]
pub enum PersonChange {
    Edit(IssueEdit),
    HandTo(ThreadId),
    AddHelper(ThreadId),
    RemoveHelper(ThreadId),
    RemoveLead,
    Move(PersonMove),
    Link(ExternalIssue),
    Unlink(ExternalIssue),
}

/// An issue with its whole timeline, as one read.
#[derive(Debug, Clone)]
pub struct IssueRead {
    pub issue: Issue,
    pub entries: Vec<Entry>,
}

/// Bounds on what one read returns.
pub const MAX_LIST: usize = 500;
pub const MAX_ENTRIES: usize = 1000;

#[derive(Clone)]
pub struct IssuesService {
    store: Arc<dyn IssueStore>,
    policy: Arc<dyn IssuePolicyEvaluator>,
    clock: Arc<dyn WallClock>,
}

impl IssuesService {
    pub fn new(
        store: Arc<dyn IssueStore>,
        policy: Arc<dyn IssuePolicyEvaluator>,
        clock: Arc<dyn WallClock>,
    ) -> Self {
        Self {
            store,
            policy,
            clock,
        }
    }

    async fn resolve(&self, owner: &Owner, issue: IssueRef) -> Result<Issue, IssueError> {
        let found = match issue {
            IssueRef::Id(id) => self.store.read(owner.clone(), id).await?,
            IssueRef::Number(number) => self.store.read_number(owner.clone(), number).await?,
        };
        found.ok_or(IssueError::NotFound)
    }

    fn entry(&self, issue: &IssueId, author: &Actor, at: i64, kind: EntryKind) -> Entry {
        Entry {
            id: EntryId::mint(),
            issue: issue.clone(),
            at,
            author: author.clone(),
            kind,
        }
    }

    fn event_entries(&self, author: &Actor, change: &Change) -> Vec<Entry> {
        change
            .events
            .iter()
            .map(|event| {
                self.entry(
                    &change.issue.id,
                    author,
                    change.issue.updated_at,
                    EntryKind::Event(event.clone()),
                )
            })
            .collect()
    }

    /// Open an issue. With a lead, it starts in Working under that thread.
    pub async fn create(
        &self,
        owner: Owner,
        author: Actor,
        create: CreateIssue,
    ) -> Result<Issue, IssueError> {
        let parent = match create.parent {
            Some(parent) => Some(self.resolve(&owner, parent).await?.id),
            None => None,
        };
        let now = self.clock.now_millis();
        let id = IssueId::mint();
        let mut external: Vec<ExternalIssue> = Vec::new();
        for link in create.external {
            if !external.contains(&link) {
                external.push(link);
            }
        }
        if external.len() > Issue::MAX_EXTERNAL {
            return Err(IssueError::Refused(IssueRefusal::TooManyLinks));
        }
        let issue = Issue {
            id: id.clone(),
            number: IssueNumber::new(1).map_err(|_| IssueError::Unavailable)?,
            project: create.project,
            title: create.title,
            description: create.description,
            status: Status::Todo,
            priority: create.priority,
            labels: create.labels,
            parent,
            external,
            created_by: author.clone(),
            created_at: now,
            updated_at: now,
            version: 0,
            lead: None,
            helpers: Vec::new(),
        };
        let opened = self.entry(&id, &author, now, EntryKind::Event(IssueEvent::Opened));
        let created = self
            .store
            .create(owner.clone(), NewIssue { issue, opened })
            .await?;
        match create.lead {
            None => Ok(created),
            Some(lead) => {
                self.person_change(
                    owner,
                    author,
                    IssueRef::Id(created.id),
                    0,
                    PersonChange::HandTo(lead),
                )
                .await
            }
        }
    }

    pub async fn read(&self, owner: Owner, issue: IssueRef) -> Result<IssueRead, IssueError> {
        let issue = self.resolve(&owner, issue).await?;
        let entries = self
            .store
            .entries(owner, issue.id.clone(), None, MAX_ENTRIES)
            .await?;
        Ok(IssueRead { issue, entries })
    }

    pub async fn list(&self, owner: Owner, filter: IssueFilter) -> Result<Vec<Issue>, IssueError> {
        Ok(self.store.list(owner, filter, MAX_LIST).await?)
    }

    /// A change by the issue's owner, based on version `base`.
    pub async fn person_change(
        &self,
        owner: Owner,
        author: Actor,
        issue: IssueRef,
        base: u64,
        change: PersonChange,
    ) -> Result<Issue, IssueError> {
        let issue = self.resolve(&owner, issue).await?;
        let now = self.clock.now_millis().max(issue.updated_at);
        let change = match change {
            PersonChange::Edit(edit) => {
                if let Some(Some(parent)) = &edit.parent {
                    self.resolve(&owner, IssueRef::Id(parent.clone())).await?;
                }
                issue.edit(base, edit, now)
            }
            PersonChange::HandTo(thread) => issue.hand_to(base, thread, now),
            PersonChange::AddHelper(thread) => issue.add_helper(base, thread, now),
            PersonChange::RemoveHelper(thread) => issue.remove_helper(base, &thread, now),
            PersonChange::RemoveLead => issue.remove_lead(base, now),
            PersonChange::Move(to) => issue.person_move(base, to, now),
            PersonChange::Link(external) => issue.link(base, external, now),
            PersonChange::Unlink(external) => issue.unlink(base, &external, now),
        }?;
        let entries = self.event_entries(&author, &change);
        Ok(self.store.commit(owner, base, change, entries).await??)
    }

    /// A comment by the issue's owner.
    pub async fn comment(
        &self,
        owner: Owner,
        author: Actor,
        issue: IssueRef,
        body: CommentBody,
        intent: Intent,
    ) -> Result<Entry, IssueError> {
        let issue = self.resolve(&owner, issue).await?;
        let entry = self.entry(
            &issue.id,
            &author,
            self.clock.now_millis(),
            EntryKind::Comment {
                body,
                intent,
                decision: None,
            },
        );
        self.store.append(owner, entry.clone(), None).await??;
        Ok(entry)
    }

    /// The open issues a thread is on.
    pub async fn thread_issues(&self, thread: ThreadId) -> Result<Vec<Issue>, IssueError> {
        Ok(self
            .store
            .assigned_to(thread)
            .await?
            .into_iter()
            .map(|(_, issue)| issue)
            .collect())
    }

    async fn thread_issue(
        &self,
        thread: &ThreadId,
        issue: &IssueRef,
    ) -> Result<(Owner, Issue), IssueError> {
        self.store
            .assigned_to(thread.clone())
            .await?
            .into_iter()
            .find(|(_, candidate)| match issue {
                IssueRef::Id(id) => &candidate.id == id,
                IssueRef::Number(number) => &candidate.number == number,
            })
            .ok_or(IssueError::NotFound)
    }

    fn permitted(&self, facts: ThreadFacts) -> Result<(), IssueError> {
        match self.policy.evaluate(facts) {
            Ok(PolicyAnswer::Permit { .. }) => Ok(()),
            Ok(PolicyAnswer::Deny { policy_ids }) => Err(IssueError::NotPermitted { policy_ids }),
            Err(_) => Err(IssueError::PolicyUnavailable),
        }
    }

    /// A thread posts to an issue it is on. Written only while it still is.
    pub async fn thread_post(
        &self,
        thread: ThreadId,
        issue: IssueRef,
        body: CommentBody,
        intent: Intent,
        decision: Option<String>,
    ) -> Result<Entry, IssueError> {
        let (owner, issue) = self.thread_issue(&thread, &issue).await?;
        self.permitted(ThreadFacts {
            action: ThreadAction::Post,
            role: issue.role_of(&thread),
            closed: issue.status.is_closed(),
        })?;
        let entry = self.entry(
            &issue.id,
            &Actor::Thread(thread.clone()),
            self.clock.now_millis(),
            EntryKind::Comment {
                body,
                intent,
                decision: decision.map(|decision| DecisionRef {
                    thread: thread.clone(),
                    decision,
                }),
            },
        );
        self.store
            .append(owner, entry.clone(), Some(thread))
            .await??;
        Ok(entry)
    }

    /// An issue a thread is on, with its newest `limit` entries.
    pub async fn thread_read(
        &self,
        thread: ThreadId,
        issue: IssueRef,
        limit: usize,
    ) -> Result<IssueRead, IssueError> {
        let (owner, issue) = self.thread_issue(&thread, &issue).await?;
        let mut entries = self
            .store
            .entries(owner, issue.id.clone(), None, MAX_ENTRIES)
            .await?;
        let skip = entries.len().saturating_sub(limit);
        entries.drain(..skip);
        Ok(IssueRead { issue, entries })
    }

    /// The lead opens a sub-issue under an issue it leads. It opens in Todo
    /// with nobody on it, in the parent's project, for the owner to hand out.
    pub async fn thread_split(
        &self,
        thread: ThreadId,
        parent: IssueRef,
        title: Title,
        description: Description,
        priority: Priority,
    ) -> Result<Issue, IssueError> {
        let (owner, parent) = self.thread_issue(&thread, &parent).await?;
        self.permitted(ThreadFacts {
            action: ThreadAction::Split,
            role: parent.role_of(&thread),
            closed: parent.status.is_closed(),
        })?;
        self.create(
            owner,
            Actor::Thread(thread),
            CreateIssue {
                project: parent.project.clone(),
                title,
                description,
                priority,
                labels: Labels::default(),
                parent: Some(IssueRef::Id(parent.id)),
                external: Vec::new(),
                lead: None,
            },
        )
        .await
    }

    /// A thread moves an issue's status, based on the version it read.
    pub async fn thread_move(
        &self,
        thread: ThreadId,
        issue: IssueRef,
        base: u64,
        to: AgentMove,
    ) -> Result<Issue, IssueError> {
        let (owner, issue) = self.thread_issue(&thread, &issue).await?;
        self.permitted(ThreadFacts {
            action: ThreadAction::Move,
            role: issue.role_of(&thread),
            closed: issue.status.is_closed(),
        })?;
        let now = self.clock.now_millis().max(issue.updated_at);
        let change = issue.agent_move(base, to, now)?;
        let entries = self.event_entries(&Actor::Thread(thread), &change);
        // Every assignment change moves the version on, so a commit at `base`
        // can only land while the thread still holds the place it was
        // decided on.
        Ok(self.store.commit(owner, base, change, entries).await??)
    }

    /// Who has worked on an issue, ended assignments too.
    pub async fn assignments(
        &self,
        owner: Owner,
        issue: IssueRef,
    ) -> Result<Vec<AssignmentRecord>, IssueError> {
        let issue = self.resolve(&owner, issue).await?;
        Ok(self.store.assignments(owner, issue.id).await?)
    }
}

#[cfg(test)]
#[path = "../../tests/application/service.rs"]
mod tests;
