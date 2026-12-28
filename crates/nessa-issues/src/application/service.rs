use super::linked_work::{LinkedError, LinkedRead, LinkedWorkReads, Refresh};
use super::ports::{
    Appender, BoardFacts, CommitRefusal, Decided, DecisionRecord, GithubReadFacts, GithubReader,
    IssueCursor, IssueFilter, IssuePage, IssuePolicyEvaluator, IssueStore, NewIssue, NumberPage,
    OldClosed, Opening, PolicyAnswer, PolicyUnavailable, ProjectCount, SharedFacts, StoreError,
    ThreadAction, ThreadFacts, WallClock,
};
use super::sync::IssueSources;
use crate::domain::{
    Actor, AgentMove, Assignment, AssignmentId, AssignmentRecord, Change, CommentBody, DecisionRef,
    Description, Entry, EntryId, EntryKind, ExternalIssue, GithubIssueRef, Intent, Issue,
    IssueEdit, IssueEvent, IssueId, IssueNumber, IssueRefusal, Labels, LinkedWork, Named,
    PersonMove, Priority, ProjectId, Role, Status, Tally, ThreadId, Title,
};
use nessa_auth_ports::application::owner_moves::OwnersSteady;
use nessa_auth_ports::domain::{OrganizationId, Owner, OwnerRef, PrincipalId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::watch;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommentFrom {
    Owner { surface: String },
    Share,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueError {
    NotFound,
    Stale,
    Refused(IssueRefusal),
    NotPermitted { policy_ids: Box<[Box<str>]> },
    PolicyUnavailable,
    Unavailable,
    SourcedElsewhere,
    ParentCycle,
    ParentTooDeep,
    ParentOtherProject,
    Reused,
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
            CommitRefusal::Reused => Self::Reused,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueRef {
    Id(IssueId),
    Number(IssueNumber),
}

#[derive(Debug, Clone)]
pub struct NewComment {
    pub named: Option<Named<EntryId>>,
    pub body: CommentBody,
    pub intent: Intent,
}

#[derive(Debug, Clone)]
pub struct CreateIssue {
    pub named: Option<Named<IssueId>>,
    pub project: ProjectId,
    pub title: Title,
    pub description: Description,
    pub priority: Priority,
    pub labels: Labels,
    pub parent: Option<IssueRef>,
    pub external: Vec<ExternalIssue>,
    pub lead: Option<ThreadId>,
}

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

#[derive(Debug, Clone)]
pub struct IssueRead {
    pub issue: Issue,
    pub entries: Vec<Entry>,
    pub more: bool,
}

pub const MAX_LIST: usize = 256;
pub const MAX_ENTRIES: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    Description,
    Body,
    From,
    To,
}

type WakeKey = (Owner, Option<ProjectId>);

#[derive(Default)]
struct Wakes {
    projects: Mutex<HashMap<WakeKey, watch::Sender<u64>>>,
}

impl Wakes {
    fn key(owner: &Owner, project: Option<&ProjectId>) -> WakeKey {
        (owner.clone(), project.cloned())
    }

    fn watch(&self, owner: &Owner, project: Option<&ProjectId>) -> watch::Receiver<u64> {
        let mut projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        projects.retain(|_, wake| wake.receiver_count() > 0);
        let wake = projects.entry(Self::key(owner, project)).or_default();
        wake.subscribe()
    }

    fn wake(&self, owner: &Owner, project: &ProjectId) {
        let projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        for key in [Self::key(owner, Some(project)), Self::key(owner, None)] {
            if let Some(wake) = projects.get(&key) {
                wake.send_modify(|wakes| *wakes = wakes.wrapping_add(1));
            }
        }
    }
}

#[derive(Clone)]
pub struct IssuesService {
    store: Arc<dyn IssueStore>,
    policy: Arc<dyn IssuePolicyEvaluator>,
    clock: Arc<dyn WallClock>,
    sources: Option<Arc<IssueSources>>,
    linked: Option<Arc<LinkedWorkReads>>,
    wakes: Arc<Wakes>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GithubReadRefused {
    NotPermitted { policy_ids: Box<[Box<str>]> },
    PolicyUnavailable,
    Unavailable,
    Linked(LinkedError),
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
            sources: None,
            linked: None,
            wakes: Arc::new(Wakes::default()),
        }
    }

    pub fn watch(&self, owner: &Owner, project: Option<&ProjectId>) -> watch::Receiver<u64> {
        self.wakes.watch(owner, project)
    }

    pub fn wake(&self, owner: &Owner, project: &ProjectId) {
        self.wakes.wake(owner, project);
    }

    fn woke<T>(&self, owner: &Owner, project: &ProjectId, answer: T) -> T {
        self.wake(owner, project);
        answer
    }

    pub fn with_sources(mut self, sources: Arc<IssueSources>) -> Self {
        self.sources = Some(sources);
        self
    }

    pub fn sources(&self) -> Option<&Arc<IssueSources>> {
        self.sources.as_ref()
    }

    pub fn now_millis(&self) -> i64 {
        self.clock.now_millis()
    }

    pub fn with_linked(mut self, linked: Arc<LinkedWorkReads>) -> Self {
        self.linked = Some(linked);
        self
    }

    pub fn linked(&self) -> Option<&Arc<LinkedWorkReads>> {
        self.linked.as_ref()
    }

    pub fn admits_board(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        owner: &Owner,
    ) -> Result<bool, PolicyUnavailable> {
        Ok(matches!(
            self.policy.use_board(BoardFacts {
                organization: organization.clone(),
                principal: principal.clone(),
                owner: owner.clone(),
            })?,
            PolicyAnswer::Permit { .. }
        ))
    }

    pub fn admits_provider(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        binding: &super::provider::Binding,
        action: super::provider::ProviderAction,
    ) -> Result<bool, PolicyUnavailable> {
        Ok(matches!(
            self.policy.provider_action(
                BoardFacts {
                    organization: organization.clone(),
                    principal: principal.clone(),
                    owner: binding.owner.clone(),
                },
                binding,
                action
            )?,
            PolicyAnswer::Permit { .. }
        ))
    }

    pub fn admits_shared(&self, facts: SharedFacts) -> Result<bool, PolicyUnavailable> {
        Ok(matches!(
            self.policy.use_shared(facts)?,
            PolicyAnswer::Permit { .. }
        ))
    }

    pub async fn shared_issue(
        &self,
        organization: &OrganizationId,
        id: IssueId,
    ) -> Result<Option<(Owner, String)>, IssueError> {
        let Some(owner) = self
            .store
            .owner_of(organization.clone(), id.clone())
            .await?
        else {
            return Ok(None);
        };
        Ok(self
            .store
            .read(owner.clone(), id)
            .await?
            .map(|issue| (owner, issue.title.as_str().to_owned())))
    }

    pub async fn sharing_owner(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        id: IssueId,
        grantee: Option<&OwnerRef>,
    ) -> Result<Owner, IssueError> {
        let owner = self
            .store
            .owner_of(organization.clone(), id)
            .await?
            .ok_or(IssueError::NotFound)?;
        match self.policy.share(
            BoardFacts {
                organization: organization.clone(),
                principal: principal.clone(),
                owner: owner.clone(),
            },
            grantee,
        ) {
            Ok(PolicyAnswer::Permit { .. }) => Ok(owner),
            Ok(PolicyAnswer::Deny { .. }) => Err(IssueError::NotFound),
            Err(PolicyUnavailable) => Err(IssueError::PolicyUnavailable),
        }
    }

    pub async fn read_github(
        &self,
        owner: &Owner,
        reader: GithubReader,
        issue: &Issue,
        holds_sign_in: bool,
        refresh: Refresh,
    ) -> Result<LinkedRead, GithubReadRefused> {
        match self.policy.read_github(GithubReadFacts {
            reader,
            owner: owner.clone(),
            holds_sign_in,
        }) {
            Ok(PolicyAnswer::Permit { .. }) => {}
            Ok(PolicyAnswer::Deny { policy_ids }) => {
                return Err(GithubReadRefused::NotPermitted { policy_ids })
            }
            Err(PolicyUnavailable) => return Err(GithubReadRefused::PolicyUnavailable),
        }
        let links: Vec<GithubIssueRef> = issue
            .external
            .iter()
            .filter_map(|link| match link {
                ExternalIssue::Github(reference) => Some(reference.clone()),
                ExternalIssue::Provider(_) => None,
            })
            .collect();
        if links.is_empty() {
            return Ok(LinkedRead {
                work: LinkedWork::default(),
                read_at: self.clock.now_millis(),
                fresh: true,
                retry_at: None,
            });
        }
        let linked = self.linked.as_ref().ok_or(GithubReadRefused::Unavailable)?;
        linked
            .read(owner, &issue.project, &issue.id, &links, refresh)
            .await
            .map_err(GithubReadRefused::Linked)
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

    pub async fn create(
        &self,
        owner: Owner,
        author: Actor,
        create: CreateIssue,
        _steady: &OwnersSteady,
    ) -> Result<Issue, IssueError> {
        let parent = match &create.parent {
            Some(parent) => Some(self.resolve(&owner, parent.clone()).await?.id),
            None => None,
        };
        self.open(owner, author, create, parent, Opening::InNessaProject)
            .await
    }

    pub async fn made_before(
        &self,
        owner: Owner,
        named: Named<IssueId>,
    ) -> Result<Option<Issue>, IssueError> {
        let before = self.store.made_before(owner, named.id, named.asked).await?;
        Ok(before.transpose()?)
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
        let (id, asked) = match create.named {
            Some(named) => (named.id, Some(named.asked)),
            None => (IssueId::mint(), None),
        };
        let mut external: Vec<ExternalIssue> = Vec::new();
        for link in create.external {
            if !external.contains(&link) {
                external.push(link);
            }
        }
        if external.len() > Issue::MAX_EXTERNAL {
            return Err(IssueError::Refused(IssueRefusal::TooManyLinks));
        }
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
            mirror_of: None,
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
                    asked,
                },
            )
            .await;
        Ok(self.woke(&owner, &project, created)??)
    }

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

    pub async fn issue(&self, owner: Owner, issue: IssueRef) -> Result<Issue, IssueError> {
        self.resolve(&owner, issue).await
    }

    pub async fn list(
        &self,
        owner: Owner,
        filter: IssueFilter,
        before: Option<IssueCursor>,
    ) -> Result<IssuePage, IssueError> {
        Ok(self.store.list(owner, filter, before, MAX_LIST).await?)
    }

    pub async fn head(&self, owner: Owner) -> Result<IssueCursor, IssueError> {
        Ok(self.store.head(owner).await?)
    }

    pub async fn changed_since(
        &self,
        owner: Owner,
        project: Option<ProjectId>,
        after: u64,
        closed: OldClosed,
        limit: usize,
    ) -> Result<Vec<Issue>, IssueError> {
        Ok(self
            .store
            .changed_since(owner, project, after, closed, limit)
            .await?)
    }

    pub async fn project_counts(&self, owner: Owner) -> Result<Vec<ProjectCount>, IssueError> {
        Ok(self.store.project_counts(owner).await?)
    }

    pub async fn children(
        &self,
        owner: Owner,
        project: ProjectId,
        parent: IssueId,
        above: u32,
    ) -> Result<Option<NumberPage>, IssueError> {
        Ok(self
            .store
            .children(owner, project, parent, above, MAX_LIST)
            .await?)
    }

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

    pub async fn person_change(
        &self,
        owner: Owner,
        author: Actor,
        issue: IssueRef,
        base: u64,
        change: PersonChange,
        _steady: &OwnersSteady,
    ) -> Result<Issue, IssueError> {
        let issue = self.resolve(&owner, issue).await?;
        let now = self.clock.now_millis().max(issue.updated_at);
        let change = match change {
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
            PersonChange::Unlink(external) if issue.mirror_of.as_ref() == Some(&external) => {
                Err(IssueRefusal::MirrorField)
            }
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

    pub async fn comment(
        &self,
        owner: Owner,
        author: Actor,
        issue: IssueRef,
        comment: NewComment,
        from: CommentFrom,
    ) -> Result<Entry, IssueError> {
        let issue = self.resolve(&owner, issue).await?;
        let mut entry = self.entry(
            &issue.id,
            &author,
            self.clock.now_millis(),
            EntryKind::Comment {
                body: comment.body,
                intent: comment.intent,
                decision: None,
            },
        );
        let asked = comment.named.map(|named| {
            entry.id = named.id;
            named.asked
        });
        let appended = self
            .store
            .append(
                owner.clone(),
                entry,
                match from {
                    CommentFrom::Owner { surface } => Appender::Person { surface },
                    CommentFrom::Share => Appender::Shared,
                },
                asked,
            )
            .await;
        Ok(self.woke(&owner, &issue.project, appended)??)
    }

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
            .append(owner.clone(), entry, Appender::Thread(decided), None)
            .await;
        Ok(self.woke(&owner, &issue.project, appended)??)
    }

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
                named: None,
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
