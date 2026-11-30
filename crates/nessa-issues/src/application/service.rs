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
    Appender, CommitRefusal, Decided, DecisionRecord, ExternalIssues, IssueCursor, IssueFilter,
    IssuePage, IssuePolicyEvaluator, IssueStore, NewIssue, NumberPage, Opening, OutsideIssue,
    PolicyAnswer, PolicyUnavailable, ProjectSource, SourceError, StoreError, ThreadAction,
    ThreadFacts, WallClock,
};
use crate::domain::{
    Actor, AgentMove, Assignment, AssignmentId, AssignmentRecord, Change, CommentBody, DecisionRef,
    Description, Entry, EntryId, EntryKind, ExternalIssue, ExternalProject, Intent, Issue,
    IssueEdit, IssueEvent, IssueId, IssueNumber, IssueRefusal, Labels, Owner, PersonMove, Priority,
    ProjectId, Role, Status, Tally, ThreadId, Title,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use tokio::sync::Notify;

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
    /// The project takes its issues from an outside tracker, where they are
    /// opened; Nessa does not open one there.
    SourcedElsewhere,
    /// The project takes its issues from Nessa: there is nothing to read.
    NoSource,
    /// The outside tracker could not be read. Nothing was changed.
    Source(SourceError),
    /// The issue would end up under itself.
    ParentCycle,
    /// The issue, with everything under it, would sit deeper than
    /// [`Issue::MAX_DEPTH`] levels.
    ParentTooDeep,
    /// A parent is in the same project.
    ParentOtherProject,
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
            CommitRefusal::SourcedElsewhere => Self::SourcedElsewhere,
            CommitRefusal::ParentCycle => Self::ParentCycle,
            CommitRefusal::ParentTooDeep => Self::ParentTooDeep,
            CommitRefusal::ParentOtherProject => Self::ParentOtherProject,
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

/// An issue with its newest timeline entries, oldest first, read in one
/// transaction. `more` says older entries exist; read them by passing the
/// oldest entry here as `before`. The answer's own byte budget may hold
/// fewer: its writer drops the oldest and says `more`.
#[derive(Debug, Clone)]
pub struct IssueRead {
    pub issue: Issue,
    pub entries: Vec<Entry>,
    pub more: bool,
}

/// At most this many issues in one page of a list or the feed.
pub const MAX_LIST: usize = 256;
/// At most this many entries in one page of a person's read.
pub const MAX_ENTRIES: usize = 100;

/// Which whole text of an issue to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    Description,
    Body,
    From,
    To,
}

/// One wake per project, kept only while someone follows it. A write wakes
/// the project it changed; a follower registers before it reads, so a
/// write during or after the read leaves it woken (`target.rs`, row S7).
#[derive(Default)]
struct Wakes {
    projects: Mutex<HashMap<(String, String, String), Weak<Notify>>>,
}

impl Wakes {
    fn key(owner: &Owner, project: &ProjectId) -> (String, String, String) {
        (
            owner.organization().as_str().to_owned(),
            owner.principal().as_str().to_owned(),
            project.as_str().to_owned(),
        )
    }

    fn watch(&self, owner: &Owner, project: &ProjectId) -> Arc<Notify> {
        let mut projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        projects.retain(|_, wake| wake.strong_count() > 0);
        let key = Self::key(owner, project);
        if let Some(wake) = projects.get(&key).and_then(Weak::upgrade) {
            return wake;
        }
        let wake = Arc::new(Notify::new());
        projects.insert(key, Arc::downgrade(&wake));
        wake
    }

    fn wake(&self, owner: &Owner, project: &ProjectId) {
        let projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(wake) = projects
            .get(&Self::key(owner, project))
            .and_then(Weak::upgrade)
        {
            wake.notify_waiters();
        }
    }
}

/// What one read of a project's outside tracker changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncReport {
    pub created: usize,
    pub updated: usize,
    pub closed: usize,
    pub reopened: usize,
    /// Changes that lost a race with another write; the next read retries them.
    pub skipped: usize,
    /// Whether every open issue was read. When not, none was closed.
    pub complete: bool,
    pub synced_at: i64,
}

#[derive(Clone)]
pub struct IssuesService {
    store: Arc<dyn IssueStore>,
    policy: Arc<dyn IssuePolicyEvaluator>,
    clock: Arc<dyn WallClock>,
    external: Option<Arc<dyn ExternalIssues>>,
    /// One read of an outside tracker at a time, so two cannot both open the
    /// same outside issue.
    syncing: Arc<tokio::sync::Mutex<()>>,
    wakes: Arc<Wakes>,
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
            external: None,
            syncing: Arc::new(tokio::sync::Mutex::new(())),
            wakes: Arc::new(Wakes::default()),
        }
    }

    /// The wake of `project`'s issues: notified after every write that may
    /// have changed one. Hold it while following the project.
    pub fn watch(&self, owner: &Owner, project: &ProjectId) -> Arc<Notify> {
        self.wakes.watch(owner, project)
    }

    /// Wake whoever follows `project`. Every write here calls it; a write
    /// made elsewhere (a source's state) calls it too.
    pub fn wake(&self, owner: &Owner, project: &ProjectId) {
        self.wakes.wake(owner, project);
    }

    /// Wake `project`'s followers after a write, whatever its answer: a
    /// write whose answer was lost may still have landed.
    fn woke<T>(&self, owner: &Owner, project: &ProjectId, answer: T) -> T {
        self.wake(owner, project);
        answer
    }

    /// Read outside trackers through `external`.
    pub fn with_external(mut self, external: Arc<dyn ExternalIssues>) -> Self {
        self.external = Some(external);
        self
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
    /// A project that takes its issues from an outside tracker opens them
    /// there, not here; the store checks that in the inserting transaction.
    pub async fn create(
        &self,
        owner: Owner,
        author: Actor,
        create: CreateIssue,
    ) -> Result<Issue, IssueError> {
        let parent = match &create.parent {
            Some(parent) => Some(self.resolve(&owner, parent.clone()).await?.id),
            None => None,
        };
        self.open(owner, author, create, parent, Opening::InNessaProject)
            .await
    }

    async fn open(
        &self,
        owner: Owner,
        author: Actor,
        create: CreateIssue,
        parent: Option<IssueId>,
        only_if: Opening,
    ) -> Result<Issue, IssueError> {
        self.open_with(owner, author, create, parent, only_if, None)
            .await
    }

    /// Open an issue, its description cut from a longer tracker text of
    /// `source_bytes` when given.
    async fn open_with(
        &self,
        owner: Owner,
        author: Actor,
        create: CreateIssue,
        parent: Option<IssueId>,
        only_if: Opening,
        source_bytes: Option<u64>,
    ) -> Result<Issue, IssueError> {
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
        // With a lead it opens Working under that thread, in the same
        // transaction: never opened first and handed over in a second write.
        let lead = create.lead.map(|thread| Assignment {
            id: None,
            thread,
            role: Role::Lead,
            started_at: now,
        });
        let issue = Issue {
            id: id.clone(),
            number: IssueNumber::new(1).map_err(|_| IssueError::Unavailable)?,
            project: create.project,
            title: create.title,
            description: create.description,
            status: if lead.is_some() {
                Status::Working
            } else {
                Status::Todo
            },
            priority: create.priority,
            labels: create.labels,
            parent,
            external,
            created_by: author.clone(),
            created_at: now,
            updated_at: now,
            version: 0,
            change_seq: 0,
            description_source_bytes: source_bytes,
            lead,
            helpers: Vec::new(),
            tally: Tally::default(),
        };
        let opened = self.entry(
            &id,
            &author,
            now,
            EntryKind::Event(IssueEvent::Opened(Box::new(issue.opened()))),
        );
        let project = issue.project.clone();
        let created = self
            .store
            .create(
                owner.clone(),
                NewIssue {
                    issue,
                    opened,
                    only_if,
                },
            )
            .await;
        Ok(self.woke(&owner, &project, created)??)
    }

    /// An issue and the newest of its entries older than `before` that fit
    /// one page.
    pub async fn read(
        &self,
        owner: Owner,
        issue: IssueRef,
        before: Option<EntryId>,
    ) -> Result<IssueRead, IssueError> {
        let id = match issue {
            IssueRef::Id(id) => id,
            number => self.resolve(&owner, number).await?.id,
        };
        let (issue, mut entries) = self
            .store
            .page(owner, id, before, MAX_ENTRIES + 1)
            .await?
            .ok_or(IssueError::NotFound)?;
        let more = entries.len() > MAX_ENTRIES;
        if more {
            entries.remove(0);
        }
        Ok(IssueRead {
            issue,
            entries,
            more,
        })
    }

    /// The issue `issue` names, as it stands.
    pub async fn issue(&self, owner: Owner, issue: IssueRef) -> Result<Issue, IssueError> {
        self.resolve(&owner, issue).await
    }

    /// One page of the owner's issues, most recently changed first, below
    /// `before`.
    pub async fn list(
        &self,
        owner: Owner,
        filter: IssueFilter,
        before: Option<IssueCursor>,
    ) -> Result<IssuePage, IssueError> {
        Ok(self.store.list(owner, filter, before, MAX_LIST).await?)
    }

    /// The store's incarnation and its newest change number for `owner`.
    pub async fn head(&self, owner: Owner) -> Result<IssueCursor, IssueError> {
        Ok(self.store.head(owner).await?)
    }

    /// Up to `limit` of `project`'s issues changed after `after`, lowest
    /// change number first.
    pub async fn changed_since(
        &self,
        owner: Owner,
        project: ProjectId,
        after: u64,
        limit: usize,
    ) -> Result<Vec<Issue>, IssueError> {
        Ok(self
            .store
            .changed_since(owner, project, after, limit)
            .await?)
    }

    /// One page of `project`'s issues by number, above `above`.
    pub async fn by_number(
        &self,
        owner: Owner,
        project: ProjectId,
        above: u32,
        closed_since: Option<i64>,
    ) -> Result<NumberPage, IssueError> {
        Ok(self
            .store
            .by_number(owner, project, above, closed_since, MAX_LIST)
            .await?)
    }

    /// One whole text of an issue: its description, or one entry's body,
    /// or a description edit's `from` or `to` (an `opened` entry's
    /// description is its `to`).
    pub async fn read_text(
        &self,
        owner: Owner,
        issue: IssueRef,
        entry: Option<EntryId>,
        field: Option<TextField>,
    ) -> Result<String, IssueError> {
        let issue = self.resolve(&owner, issue).await?;
        let Some(entry) = entry else {
            return match field {
                None | Some(TextField::Description) => Ok(issue.description.as_str().to_owned()),
                Some(_) => Err(IssueError::NotFound),
            };
        };
        let entry = self
            .store
            .entry(owner, issue.id, entry)
            .await?
            .ok_or(IssueError::NotFound)?;
        entry_text(&entry, field).ok_or(IssueError::NotFound)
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
            // A mirror's title and description are its tracker's: only the
            // tracker changes them (decision 4).
            PersonChange::Edit(edit)
                if issue.is_mirror()
                    && !matches!(author, Actor::Tracker(_))
                    && (edit.title.as_ref().is_some_and(|t| t != &issue.title)
                        || edit
                            .description
                            .as_ref()
                            .is_some_and(|d| d != &issue.description)) =>
            {
                Err(IssueRefusal::MirrorField)
            }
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
        let project = issue.project.clone();
        let committed = self
            .store
            .commit(owner.clone(), base, change, entries)
            .await;
        Ok(self.woke(&owner, &project, committed)??)
    }

    /// A comment by the issue's owner, from `surface`. When the issue has
    /// a lead, the comment is owed to that lead's assignment in the same
    /// transaction (the agents phase's relay delivers it).
    pub async fn comment(
        &self,
        owner: Owner,
        author: Actor,
        issue: IssueRef,
        body: CommentBody,
        intent: Intent,
        surface: String,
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
        let appended = self
            .store
            .append(owner.clone(), entry.clone(), Appender::Person { surface })
            .await;
        self.woke(&owner, &issue.project, appended)??;
        Ok(entry)
    }

    /// Whether `assignment` is still `issue`'s open lead assignment.
    pub async fn lead_assignment_open(
        &self,
        owner: Owner,
        issue: IssueId,
        assignment: AssignmentId,
    ) -> Result<bool, IssueError> {
        Ok(self
            .store
            .lead_assignment_open(owner, issue, assignment)
            .await?)
    }

    /// End lead `assignment` of `issue` because its thread is gone, only
    /// while it is still the open lead: `leadRemoved`, and Working or
    /// Review goes back to Todo. `None` when it had already ended. A write
    /// that lands between the read and the commit is read again.
    pub async fn end_dead_lead(
        &self,
        owner: Owner,
        issue: IssueId,
        assignment: AssignmentId,
    ) -> Result<Option<Issue>, IssueError> {
        const ATTEMPTS: usize = 4;
        for _ in 0..ATTEMPTS {
            let current = self.resolve(&owner, IssueRef::Id(issue.clone())).await?;
            let Some(lead) = current
                .lead
                .as_ref()
                .filter(|lead| lead.id == Some(assignment))
            else {
                return Ok(None);
            };
            let author = Actor::Thread(lead.thread.clone());
            let now = self.clock.now_millis().max(current.updated_at);
            let change = current.remove_lead(current.version, now)?;
            let entries = self.event_entries(&author, &change);
            let committed = self
                .store
                .commit(owner.clone(), current.version, change, entries)
                .await;
            match self.woke(&owner, &current.project, committed)? {
                Ok(ended) => return Ok(Some(ended)),
                Err(CommitRefusal::Stale) => continue,
                Err(refusal) => return Err(refusal.into()),
            }
        }
        Err(IssueError::Stale)
    }

    /// The open issues a thread is on, each one Cedar lets it read.
    pub async fn thread_issues(&self, thread: ThreadId) -> Result<Vec<Issue>, IssueError> {
        let on = self.store.assigned_to(thread.clone()).await?;
        let at = self.clock.now_millis();
        let decided: Vec<_> = on
            .into_iter()
            .map(|(owner, issue)| {
                let facts = ThreadFacts::of(ThreadAction::Read, &issue, &thread);
                let answer = self.policy.evaluate(facts);
                let record = DecisionRecord {
                    owner,
                    issue: issue.id.clone(),
                    version: issue.version,
                    thread: thread.clone(),
                    facts,
                    answer,
                    at,
                };
                (record, issue)
            })
            .collect();
        self.store
            .record_decisions(decided.iter().map(|(record, _)| record.clone()).collect())
            .await?;
        let mut readable = Vec::with_capacity(decided.len());
        for (record, issue) in decided {
            match record.answer {
                Ok(PolicyAnswer::Permit { .. }) => readable.push(issue),
                Ok(PolicyAnswer::Deny { .. }) => {}
                Err(PolicyUnavailable) => return Err(IssueError::PolicyUnavailable),
            }
        }
        Ok(readable)
    }

    /// The issue `issue` names among those `thread` is on, once Cedar has
    /// decided the thread may take `action` on it, with the facts it was
    /// permitted on for the write to carry. The decision is stored before
    /// this answers, permit or not.
    async fn thread_issue(
        &self,
        thread: &ThreadId,
        issue: &IssueRef,
        action: ThreadAction,
    ) -> Result<(Owner, Issue, Decided), IssueError> {
        let (owner, issue) = self
            .store
            .assigned_to(thread.clone())
            .await?
            .into_iter()
            .find(|(_, candidate)| match issue {
                IssueRef::Id(id) => &candidate.id == id,
                IssueRef::Number(number) => &candidate.number == number,
            })
            .ok_or(IssueError::NotFound)?;
        let facts = ThreadFacts::of(action, &issue, thread);
        let answer = self.policy.evaluate(facts);
        let record = DecisionRecord {
            owner: owner.clone(),
            issue: issue.id.clone(),
            version: issue.version,
            thread: thread.clone(),
            facts,
            answer: answer.clone(),
            at: self.clock.now_millis(),
        };
        self.store.record_decisions(vec![record]).await?;
        match answer {
            Ok(PolicyAnswer::Permit { .. }) => Ok((
                owner,
                issue,
                Decided {
                    thread: thread.clone(),
                    facts,
                },
            )),
            Ok(PolicyAnswer::Deny { policy_ids }) => Err(IssueError::NotPermitted { policy_ids }),
            Err(PolicyUnavailable) => Err(IssueError::PolicyUnavailable),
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
        let (owner, issue, decided) = self
            .thread_issue(&thread, &issue, ThreadAction::Post)
            .await?;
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
        let appended = self
            .store
            .append(owner.clone(), entry.clone(), Appender::Thread(decided))
            .await;
        self.woke(&owner, &issue.project, appended)??;
        Ok(entry)
    }

    /// An issue a thread is on, with its newest `limit` entries, or the
    /// newest `limit` older than `before` (an entry of the issue) to page
    /// back.
    pub async fn thread_read(
        &self,
        thread: ThreadId,
        issue: IssueRef,
        before: Option<EntryId>,
        limit: usize,
    ) -> Result<IssueRead, IssueError> {
        let (owner, issue, _) = self
            .thread_issue(&thread, &issue, ThreadAction::Read)
            .await?;
        let mut entries = self
            .store
            .entries(owner, issue.id.clone(), before, limit + 1)
            .await?;
        let more = entries.len() > limit;
        if more {
            entries.remove(0);
        }
        Ok(IssueRead {
            issue,
            entries,
            more,
        })
    }

    /// One whole text of an issue a thread is on: its description, or one
    /// comment.
    pub async fn thread_text(
        &self,
        thread: ThreadId,
        issue: IssueRef,
        entry: Option<EntryId>,
    ) -> Result<String, IssueError> {
        let (owner, issue, _) = self
            .thread_issue(&thread, &issue, ThreadAction::Read)
            .await?;
        let Some(entry) = entry else {
            return Ok(issue.description.as_str().to_owned());
        };
        match self.store.entry(owner, issue.id, entry).await? {
            Some(Entry {
                kind: EntryKind::Comment { body, .. },
                ..
            }) => Ok(body.as_str().to_owned()),
            _ => Err(IssueError::NotFound),
        }
    }

    /// The lead opens a sub-issue under an issue it leads, decided on the
    /// parent at version `base`. It opens in Todo with nobody on it, in the
    /// parent's project, for the owner to hand out. The store opens it only
    /// while the parent is still at `base` and the facts Cedar permitted the
    /// split on still hold, so a hand-off or close between the decision and
    /// the insert refuses it. In a
    /// project that takes its issues from an outside tracker the sub-issue
    /// is Nessa's own, under the parent mirror.
    pub async fn thread_split(
        &self,
        thread: ThreadId,
        parent: IssueRef,
        base: u64,
        title: Title,
        description: Description,
        priority: Priority,
    ) -> Result<Issue, IssueError> {
        let (owner, parent, decided) = self
            .thread_issue(&thread, &parent, ThreadAction::Split)
            .await?;
        if parent.version != base {
            return Err(IssueError::Stale);
        }
        let guard = Opening::Split {
            parent: parent.id.clone(),
            version: base,
            decided,
        };
        self.open(
            owner,
            Actor::Thread(thread),
            CreateIssue {
                project: parent.project.clone(),
                title,
                description,
                priority,
                labels: Labels::default(),
                parent: Some(IssueRef::Id(parent.id.clone())),
                external: Vec::new(),
                lead: None,
            },
            Some(parent.id),
            guard,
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
        let (owner, issue, decided) = self
            .thread_issue(&thread, &issue, ThreadAction::Move)
            .await?;
        let now = self.clock.now_millis().max(issue.updated_at);
        let change = issue.agent_move(base, to, now)?;
        let entries = self.event_entries(&Actor::Thread(thread), &change);
        let project = issue.project.clone();
        let committed = self
            .store
            .commit_decided(owner.clone(), base, change, entries, decided)
            .await;
        Ok(self.woke(&owner, &project, committed)??)
    }

    /// Where `project` takes its issues from: `None` for Nessa itself.
    pub async fn source(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> Result<Option<ProjectSource>, IssueError> {
        Ok(self.store.source(owner, project).await?)
    }

    /// Take `project`'s issues from `source`, or from Nessa when `None`.
    /// Issues already in the project stay; read the source to bring its own.
    pub async fn set_source(
        &self,
        owner: Owner,
        project: ProjectId,
        source: Option<ExternalProject>,
    ) -> Result<Option<ProjectSource>, IssueError> {
        let _sync = self.syncing.lock().await;
        self.store
            .set_source(owner.clone(), project.clone(), source)
            .await?;
        Ok(self.store.source(owner, project).await?)
    }

    /// Read `project`'s outside tracker and bring its issues in step: each
    /// open outside issue has one Nessa issue linked to it, with the
    /// tracker's title; one closed there is closed here, and one open again
    /// there is reopened. Only reads the tracker.
    pub async fn sync(&self, owner: Owner, project: ProjectId) -> Result<SyncReport, IssueError> {
        let _sync = self.syncing.lock().await;
        let source = self
            .store
            .source(owner.clone(), project.clone())
            .await?
            .ok_or(IssueError::NoSource)?
            .project;
        let external = self
            .external
            .as_ref()
            .ok_or(IssueError::Source(SourceError::NotConnected))?;
        let open = external
            .open_issues(&source)
            .await
            .map_err(IssueError::Source)?;
        let author = Actor::Tracker(source.source());
        let mut report = SyncReport {
            complete: open.complete,
            ..SyncReport::default()
        };
        for outside in open.issues.iter().filter(|o| source.holds(&o.issue)) {
            let title = outside_title(outside);
            let mirror = self
                .store
                .mirror_of(owner.clone(), project.clone(), outside.issue.clone())
                .await?;
            match mirror {
                None => {
                    let (description, source_bytes) = outside_body(outside);
                    let create = CreateIssue {
                        project: project.clone(),
                        title,
                        description,
                        priority: Priority::None,
                        labels: Labels::default(),
                        parent: None,
                        external: vec![outside.issue.clone()],
                        lead: None,
                    };
                    let only_if = Opening::Mirror {
                        of: outside.issue.clone(),
                    };
                    self.open_with(
                        owner.clone(),
                        author.clone(),
                        create,
                        None,
                        only_if,
                        source_bytes,
                    )
                    .await?;
                    report.created += 1;
                }
                Some(issue) => {
                    let mut version = issue.version;
                    if issue.status.is_closed() {
                        match self
                            .tracked(
                                &owner,
                                &author,
                                &issue,
                                version,
                                PersonChange::Move(PersonMove::Reopen),
                            )
                            .await?
                        {
                            Some(next) => {
                                version = next.version;
                                report.reopened += 1;
                            }
                            None => {
                                report.skipped += 1;
                                continue;
                            }
                        }
                    }
                    if issue.title != title {
                        let edit = PersonChange::Edit(IssueEdit {
                            title: Some(title),
                            ..IssueEdit::default()
                        });
                        match self.tracked(&owner, &author, &issue, version, edit).await? {
                            Some(_) => report.updated += 1,
                            None => report.skipped += 1,
                        }
                    }
                }
            }
        }
        // An issue missing from a cut-short read may still be open there.
        if open.complete {
            let mirrors = self
                .store
                .open_mirrors(owner.clone(), project.clone())
                .await?;
            for (of, issue) in &mirrors {
                let closed_there = source.holds(of) && !open.issues.iter().any(|o| &o.issue == of);
                if closed_there {
                    let close = PersonChange::Move(PersonMove::Close);
                    match self
                        .tracked(&owner, &author, issue, issue.version, close)
                        .await?
                    {
                        Some(_) => report.closed += 1,
                        None => report.skipped += 1,
                    }
                }
            }
        }
        report.synced_at = self.clock.now_millis();
        self.store
            .mark_synced(owner, project, source, report.synced_at)
            .await?;
        Ok(report)
    }

    /// A change the tracker made, from `base`. `None` when another write
    /// got there first; the next read of the tracker tries again.
    async fn tracked(
        &self,
        owner: &Owner,
        author: &Actor,
        issue: &Issue,
        base: u64,
        change: PersonChange,
    ) -> Result<Option<Issue>, IssueError> {
        match self
            .person_change(
                owner.clone(),
                author.clone(),
                IssueRef::Id(issue.id.clone()),
                base,
                change,
            )
            .await
        {
            Ok(issue) => Ok(Some(issue)),
            Err(IssueError::Stale | IssueError::Refused(_)) => Ok(None),
            Err(error) => Err(error),
        }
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

/// One whole text an entry holds.
fn entry_text(entry: &Entry, field: Option<TextField>) -> Option<String> {
    match (&entry.kind, field) {
        (EntryKind::Comment { body, .. }, None | Some(TextField::Body)) => {
            Some(body.as_str().to_owned())
        }
        (EntryKind::Event(IssueEvent::DescriptionChanged { from, .. }), Some(TextField::From)) => {
            Some(from.as_str().to_owned())
        }
        (
            EntryKind::Event(IssueEvent::DescriptionChanged { to, .. }),
            None | Some(TextField::To),
        ) => Some(to.as_str().to_owned()),
        (EntryKind::Event(IssueEvent::Opened(values)), None | Some(TextField::To)) => {
            Some(values.description.as_str().to_owned())
        }
        _ => None,
    }
}

/// The tracker's title as an issue title: one line, within bounds.
fn outside_title(outside: &OutsideIssue) -> Title {
    let line: String = outside
        .title
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    Title::new(&cut(&line, Title::MAX_BYTES))
        .unwrap_or_else(|_| Title::new("Untitled").expect("a fixed title is valid"))
}

/// The tracker's text as a description: line ends made `\n`, other
/// control characters but tabs dropped, then cut to fit. With the tracker
/// text's size when it was cut, so a reader knows part of it is missing.
fn outside_body(outside: &OutsideIssue) -> (Description, Option<u64>) {
    let text: String = outside
        .body
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|&c| !c.is_control() || c == '\n' || c == '\t')
        .collect();
    let kept = cut(&text, Description::MAX_BYTES);
    let source_bytes = (kept.len() < text.trim().len())
        .then(|| u64::try_from(outside.body.len()).unwrap_or(u64::MAX));
    (Description::new(&kept).unwrap_or_default(), source_bytes)
}

fn cut(value: &str, max: usize) -> String {
    let value = value.trim();
    if value.len() <= max {
        return value.to_owned();
    }
    let mut end = max;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_owned()
}
