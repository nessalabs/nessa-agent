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
    CommitRefusal, DecisionRecord, ExternalIssues, IssueFilter, IssuePolicyEvaluator, IssueStore,
    NewIssue, Opening, OutsideIssue, PolicyAnswer, PolicyUnavailable, ProjectSource, SourceError,
    StoreError, ThreadAction, ThreadFacts, WallClock,
};
use crate::domain::{
    Actor, AgentMove, AssignmentRecord, Change, CommentBody, DecisionRef, Description, Entry,
    EntryId, EntryKind, ExternalIssue, ExternalProject, Intent, Issue, IssueEdit, IssueEvent,
    IssueId, IssueNumber, IssueRefusal, Labels, Owner, PersonMove, Priority, ProjectId, Status,
    ThreadId, Title,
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
    /// The project takes its issues from an outside tracker, where they are
    /// opened; Nessa does not open one there.
    SourcedElsewhere,
    /// The project takes its issues from Nessa: there is nothing to read.
    NoSource,
    /// The outside tracker could not be read. Nothing was changed.
    Source(SourceError),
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

/// An issue with its newest timeline entries, oldest first. `more` says
/// older entries exist; read them by passing the oldest entry here as
/// `before`.
#[derive(Debug, Clone)]
pub struct IssueRead {
    pub issue: Issue,
    pub entries: Vec<Entry>,
    pub more: bool,
}

/// Bounds on what one read returns.
pub const MAX_LIST: usize = 500;
/// At most this many entries in one page of a person's read.
pub const MAX_ENTRIES: usize = 100;
/// The text one page of a person's read may carry, description included.
/// With the largest description and the largest entry (an edit of the
/// largest description, before and after) one page still fits a frame,
/// and always holds at least one entry.
pub const PAGE_TEXT_BYTES: usize = 40 * 1024;

/// About how much text an entry carries.
fn text_bytes(entry: &Entry) -> usize {
    const OVERHEAD: usize = 256;
    OVERHEAD
        + match &entry.kind {
            EntryKind::Comment { body, .. } => body.as_str().len(),
            EntryKind::Event(IssueEvent::DescriptionChanged { from, to }) => {
                from.as_str().len() + to.as_str().len()
            }
            EntryKind::Event(_) => 0,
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
        }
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
            .create(
                owner.clone(),
                NewIssue {
                    issue,
                    opened,
                    only_if,
                },
            )
            .await??;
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

    /// An issue and the newest of its entries older than `before` that fit
    /// one page.
    pub async fn read(
        &self,
        owner: Owner,
        issue: IssueRef,
        before: Option<EntryId>,
    ) -> Result<IssueRead, IssueError> {
        let issue = self.resolve(&owner, issue).await?;
        let mut entries = self
            .store
            .entries(owner, issue.id.clone(), before, MAX_ENTRIES + 1)
            .await?;
        let mut budget = PAGE_TEXT_BYTES.saturating_sub(issue.description.as_str().len());
        let mut keep = 0;
        for entry in entries.iter().rev() {
            let bytes = text_bytes(entry);
            if keep == MAX_ENTRIES || (keep > 0 && bytes > budget) {
                break;
            }
            budget = budget.saturating_sub(bytes);
            keep += 1;
        }
        let more = entries.len() > keep;
        entries.drain(..entries.len() - keep);
        Ok(IssueRead {
            issue,
            entries,
            more,
        })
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

    /// The open issues a thread is on, each one Cedar lets it read.
    pub async fn thread_issues(&self, thread: ThreadId) -> Result<Vec<Issue>, IssueError> {
        let on = self.store.assigned_to(thread.clone()).await?;
        let at = self.clock.now_millis();
        let decided: Vec<_> = on
            .into_iter()
            .map(|(owner, issue)| {
                let facts = ThreadFacts {
                    action: ThreadAction::Read,
                    role: issue.role_of(&thread),
                    closed: issue.status.is_closed(),
                };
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
    /// decided the thread may take `action` on it. The decision is stored
    /// before this answers, permit or not.
    async fn thread_issue(
        &self,
        thread: &ThreadId,
        issue: &IssueRef,
        action: ThreadAction,
    ) -> Result<(Owner, Issue), IssueError> {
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
        let facts = ThreadFacts {
            action,
            role: issue.role_of(thread),
            closed: issue.status.is_closed(),
        };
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
            Ok(PolicyAnswer::Permit { .. }) => Ok((owner, issue)),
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
        let (owner, issue) = self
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
        let (owner, issue) = self
            .thread_issue(&thread, &issue, ThreadAction::Read)
            .await?;
        let mut entries = self
            .store
            .entries(owner, issue.id.clone(), None, limit + 1)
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
        let (owner, issue) = self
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
    /// while the parent is still at `base`, open, and led by this thread, so
    /// a hand-off or close between the check and the insert refuses it. In a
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
        let (owner, parent) = self
            .thread_issue(&thread, &parent, ThreadAction::Split)
            .await?;
        if parent.version != base {
            return Err(IssueError::Stale);
        }
        let guard = Opening::Split {
            parent: parent.id.clone(),
            version: base,
            lead: thread.clone(),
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
        let (owner, issue) = self
            .thread_issue(&thread, &issue, ThreadAction::Move)
            .await?;
        let now = self.clock.now_millis().max(issue.updated_at);
        let change = issue.agent_move(base, to, now)?;
        let entries = self.event_entries(&Actor::Thread(thread), &change);
        // Every assignment change moves the version on, so a commit at `base`
        // can only land while the thread still holds the place it was
        // decided on.
        Ok(self.store.commit(owner, base, change, entries).await??)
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
                    let create = CreateIssue {
                        project: project.clone(),
                        title,
                        description: outside_body(outside),
                        priority: Priority::None,
                        labels: Labels::default(),
                        parent: None,
                        external: vec![outside.issue.clone()],
                        lead: None,
                    };
                    let only_if = Opening::Mirror {
                        of: outside.issue.clone(),
                    };
                    self.open(owner.clone(), author.clone(), create, None, only_if)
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

/// The tracker's text as a description, cut to fit.
fn outside_body(outside: &OutsideIssue) -> Description {
    Description::new(&cut(&outside.body, Description::MAX_BYTES)).unwrap_or_default()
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
