//! The `issue.*` methods (nessa-agent#1540): a person's own issues, read and
//! changed through `nessa_issues`' service. This file only turns wire values
//! into the crate's values and back; what a change may do is the crate's.
//! Threads change issues through the `IssueTools` built-in server, not here.
//!
//! The statechart is `docs/state/services/gateway/issue-lifecycle.md`.
use super::{
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::ConversationError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_issues::application::{
    CreateIssue, IssueError, IssueFilter, IssueRef, IssuesService, PersonChange, ProjectSource,
    SourceError,
};
use nessa_issues::domain::{
    Actor, Assignment, CommentBody, Description, Entry, EntryId, EntryKind, ExternalIssue,
    ExternalProject, Intent, Issue, IssueEdit, IssueEvent, IssueId, IssueNumber, IssueRefusal,
    Label, Labels, Owner, PersonMove, Priority, ProjectId, Status, ThreadId, Title,
};
use nessa_protocol::product::generated as wire;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_sdk::application::agent_execution::sessions::NoteDelivery;
use nessa_sdk::domain::agent_execution::executions::Initiator;
use serde::de::DeserializeOwned;

/// Why a request was not carried out, before it is told as a code.
enum Refused {
    Invalid,
    ThreadNotFound,
    Issue(IssueError),
    Unavailable,
}

impl From<IssueError> for Refused {
    fn from(error: IssueError) -> Self {
        Self::Issue(error)
    }
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(service) = state.issues.clone() else {
        return failure(&frame.id, wire::IssueErrorCode::IssuesUnavailable.as_str());
    };
    let context = session.context();
    let owner = Owner::new(
        context.organization_id().clone(),
        context.principal_id().clone(),
    );
    let call = Call {
        state,
        session,
        service: &service,
        author: Actor::Person(context.principal_id().clone()),
        owner,
        frame: &frame,
    };
    let answer = match frame.method.as_str() {
        "issue.create" => call.create().await,
        "issue.list" => call.list().await,
        "issue.read" => call.read().await,
        "issue.update" => call.update().await,
        "issue.setStatus" => call.set_status().await,
        "issue.handOff" => call.hand_off().await,
        "issue.setHelper" => call.set_helper().await,
        "issue.comment" => call.comment().await,
        "issue.linkExternal" => call.link_external().await,
        "issue.readSource" => call.read_source().await,
        "issue.setSource" => call.set_source().await,
        "issue.sync" => call.sync().await,
        _ => Err(Refused::Invalid),
    };
    match answer {
        Ok(value) => success(&frame.id, &value),
        Err(refused) => failure(&frame.id, code(&refused).as_str()),
    }
}

struct Call<'a> {
    state: &'a ProductRouteState,
    session: &'a AuthenticatedSession,
    service: &'a IssuesService,
    owner: Owner,
    author: Actor,
    frame: &'a RequestFrame,
}

type Answer = Result<serde_json::Value, Refused>;

fn json<T: serde::Serialize>(value: &T) -> Answer {
    serde_json::to_value(value).map_err(|_| Refused::Unavailable)
}

impl Call<'_> {
    fn params<T: DeserializeOwned>(&self) -> Result<T, Refused> {
        serde_json::from_value(self.frame.params.clone()).map_err(|_| Refused::Invalid)
    }

    /// Whether an optional field was sent as null, which only `parent` on
    /// `issue.update` and `threadId` on `issue.handOff` mean anything by.
    fn sent_null(&self, field: &str) -> bool {
        self.frame
            .params
            .get(field)
            .is_some_and(serde_json::Value::is_null)
    }

    /// A conversation the caller can see, named as a thread on an issue.
    async fn thread(&self, id: &str) -> Result<ThreadId, Refused> {
        let conversations = self
            .state
            .conversation
            .service
            .as_ref()
            .ok_or(Refused::Unavailable)?;
        let conversation =
            super::conversation::conversation_id(id).map_err(|_| Refused::ThreadNotFound)?;
        let caller = super::conversation::caller(self.session, self.frame.id.clone());
        match conversations.admits_viewer(&conversation, &caller).await {
            Ok(()) => ThreadId::new(&conversation.to_string()).map_err(|_| Refused::Invalid),
            Err(ConversationError::Unavailable) => Err(Refused::Unavailable),
            Err(_) => Err(Refused::ThreadNotFound),
        }
    }

    async fn change(&self, issue: &str, version: u64, change: PersonChange) -> Answer {
        let issue = self
            .service
            .person_change(
                self.owner.clone(),
                self.author.clone(),
                issue_ref(issue)?,
                version,
                change,
            )
            .await?;
        json(&wire::IssueUpdateResult {
            issue: wire_issue(&issue),
        })
    }

    async fn create(&self) -> Answer {
        if [
            "description",
            "priority",
            "labels",
            "parent",
            "external",
            "leadThreadId",
        ]
        .iter()
        .any(|field| self.sent_null(field))
        {
            return Err(Refused::Invalid);
        }
        let params: wire::IssueCreateParams = self.params()?;
        let lead = match &params.lead_thread_id {
            Some(thread) => Some(self.thread(thread).await?),
            None => None,
        };
        let create = CreateIssue {
            project: ProjectId::new(&params.project_id).map_err(|_| Refused::Invalid)?,
            title: Title::new(&params.title).map_err(|_| Refused::Invalid)?,
            description: Description::new(params.description.as_deref().unwrap_or(""))
                .map_err(|_| Refused::Invalid)?,
            priority: params.priority.map(priority).unwrap_or_default(),
            labels: labels(params.labels.unwrap_or_default())?,
            parent: params.parent.as_deref().map(issue_ref).transpose()?,
            external: params
                .external
                .unwrap_or_default()
                .iter()
                .map(external)
                .collect::<Result<_, _>>()?,
            lead,
        };
        let issue = self
            .service
            .create(self.owner.clone(), self.author.clone(), create)
            .await?;
        json(&wire::IssueCreateResult {
            issue: wire_issue(&issue),
        })
    }

    async fn list(&self) -> Answer {
        if ["projectId", "status", "includeClosed"]
            .iter()
            .any(|field| self.sent_null(field))
        {
            return Err(Refused::Invalid);
        }
        let params: wire::IssueListParams = self.params()?;
        let filter = IssueFilter {
            project: params
                .project_id
                .as_deref()
                .map(ProjectId::new)
                .transpose()
                .map_err(|_| Refused::Invalid)?,
            include_closed: params.include_closed.unwrap_or(false),
            status: params.status.map(status),
        };
        let issues = self.service.list(self.owner.clone(), filter).await?;
        json(&wire::IssueListResult {
            issues: issues.iter().map(wire_issue).collect(),
        })
    }

    async fn read(&self) -> Answer {
        let params: wire::IssueReadParams = self.params()?;
        let before = match params.before.as_deref() {
            None => None,
            Some(entry) => Some(EntryId::new(entry).map_err(|_| Refused::Invalid)?),
        };
        let read = self
            .service
            .read(self.owner.clone(), issue_ref(&params.issue)?, before)
            .await?;
        json(&wire::IssueReadResult {
            issue: wire_issue(&read.issue),
            entries: read.entries.iter().map(wire_entry).collect(),
            more_entries: read.more,
        })
    }

    async fn update(&self) -> Answer {
        if ["title", "description", "priority", "labels"]
            .iter()
            .any(|field| self.sent_null(field))
        {
            return Err(Refused::Invalid);
        }
        let clear_parent = self.sent_null("parent");
        let params: wire::IssueUpdateParams = self.params()?;
        let parent = match (clear_parent, params.parent.as_deref()) {
            (true, _) => Some(None),
            (false, None) => None,
            (false, Some(parent)) => Some(Some(self.parent_id(parent).await?)),
        };
        let edit = IssueEdit {
            title: params
                .title
                .as_deref()
                .map(Title::new)
                .transpose()
                .map_err(|_| Refused::Invalid)?,
            description: params
                .description
                .as_deref()
                .map(Description::new)
                .transpose()
                .map_err(|_| Refused::Invalid)?,
            priority: params.priority.map(priority),
            labels: params.labels.map(labels).transpose()?,
            parent,
        };
        self.change(&params.issue, params.version, PersonChange::Edit(edit))
            .await
    }

    /// A parent named by number is read to its identity, which is what an
    /// issue keeps.
    async fn parent_id(&self, parent: &str) -> Result<IssueId, Refused> {
        match issue_ref(parent)? {
            IssueRef::Id(id) => Ok(id),
            number => Ok(self
                .service
                .read(self.owner.clone(), number, None)
                .await?
                .issue
                .id),
        }
    }

    async fn set_status(&self) -> Answer {
        let params: wire::IssueSetStatusParams = self.params()?;
        let to = match params.action.as_str() {
            "close" => PersonMove::Close,
            "cancel" => PersonMove::Cancel,
            "reopen" => PersonMove::Reopen,
            "park" => PersonMove::Park,
            "unpark" => PersonMove::Unpark,
            _ => return Err(Refused::Invalid),
        };
        self.change(&params.issue, params.version, PersonChange::Move(to))
            .await
    }

    async fn hand_off(&self) -> Answer {
        let params: wire::IssueHandOffParams = self.params()?;
        let change = match &params.thread_id {
            Some(thread) => PersonChange::HandTo(self.thread(thread).await?),
            None => PersonChange::RemoveLead,
        };
        self.change(&params.issue, params.version, change).await
    }

    async fn set_helper(&self) -> Answer {
        let params: wire::IssueSetHelperParams = self.params()?;
        let change = if params.helping {
            PersonChange::AddHelper(self.thread(&params.thread_id).await?)
        } else {
            // Taking a thread off needs no access to it: it may be gone.
            PersonChange::RemoveHelper(
                ThreadId::new(&params.thread_id).map_err(|_| Refused::Invalid)?,
            )
        };
        self.change(&params.issue, params.version, change).await
    }

    async fn comment(&self) -> Answer {
        if self.sent_null("intent") {
            return Err(Refused::Invalid);
        }
        let params: wire::IssueCommentParams = self.params()?;
        let issue = issue_ref(&params.issue)?;
        let body = CommentBody::new(&params.body).map_err(|_| Refused::Invalid)?;
        let entry = self
            .service
            .comment(
                self.owner.clone(),
                self.author.clone(),
                issue.clone(),
                body.clone(),
                params.intent.map(intent).unwrap_or_default(),
            )
            .await?;
        self.tell_lead(issue, &body).await;
        json(&wire::IssueCommentResult {
            entry: wire_entry(&entry),
        })
    }

    /// Hand the person's comment to the issue's lead thread with its next
    /// turn, as a note: it starts no turn of its own. The timeline already
    /// holds the comment, so a note that cannot be left is only logged.
    async fn tell_lead(&self, issue: IssueRef, body: &CommentBody) {
        let Some(conversations) = self.state.conversation.service.as_ref() else {
            return;
        };
        let Ok(read) = self.service.read(self.owner.clone(), issue, None).await else {
            return;
        };
        let Some(lead) = read.issue.lead.as_ref() else {
            return;
        };
        let Ok(conversation) = super::conversation::conversation_id(lead.thread.as_str()) else {
            return;
        };
        let text = format!(
            "Your person commented on issue #{} \"{}\" ({}):\n\n{}",
            read.issue.number.get(),
            read.issue.title.as_str(),
            read.issue.id.as_str(),
            body.as_str()
        );
        let caller = super::conversation::caller(self.session, self.frame.id.clone());
        if let Err(error) = conversations
            .leave_note(
                conversation,
                caller,
                Initiator::Owner,
                text,
                NoteDelivery::NextTurn,
            )
            .await
        {
            tracing::warn!(?error, "an issue comment did not reach its lead thread");
        }
    }

    async fn link_external(&self) -> Answer {
        let params: wire::IssueLinkExternalParams = self.params()?;
        let link = external(&params.external)?;
        let change = if params.linked {
            PersonChange::Link(link)
        } else {
            PersonChange::Unlink(link)
        };
        self.change(&params.issue, params.version, change).await
    }
}

impl Call<'_> {
    fn project(&self, id: &str) -> Result<ProjectId, Refused> {
        ProjectId::new(id).map_err(|_| Refused::Invalid)
    }

    async fn read_source(&self) -> Answer {
        let params: wire::IssueReadSourceParams = self.params()?;
        let project = self.project(&params.project_id)?;
        let source = self
            .service
            .source(self.owner.clone(), project.clone())
            .await?;
        json(&wire_source(&project, source.as_ref()))
    }

    async fn set_source(&self) -> Answer {
        let params: wire::IssueSetSourceParams = self.params()?;
        let project = self.project(&params.project_id)?;
        let source = match (
            params.source.kind.as_str(),
            params.source.repository.as_deref(),
        ) {
            ("nessa", None) => None,
            ("github", Some(repository)) => {
                Some(ExternalProject::parse("github", repository).map_err(|_| Refused::Invalid)?)
            }
            _ => return Err(Refused::Invalid),
        };
        let source = self
            .service
            .set_source(self.owner.clone(), project.clone(), source)
            .await?;
        json(&wire_source(&project, source.as_ref()))
    }

    async fn sync(&self) -> Answer {
        let params: wire::IssueSyncParams = self.params()?;
        let report = self
            .service
            .sync(self.owner.clone(), self.project(&params.project_id)?)
            .await?;
        let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        json(&wire::IssueSyncResult {
            created: count(report.created),
            updated: count(report.updated),
            closed: count(report.closed),
            reopened: count(report.reopened),
            skipped: count(report.skipped),
            complete: report.complete,
            synced_at: millis(report.synced_at),
        })
    }
}

fn wire_source(project: &ProjectId, source: Option<&ProjectSource>) -> wire::IssueSourceResult {
    let (kind, repository) = match source.map(|source| &source.project) {
        None => ("nessa", None),
        Some(ExternalProject::Github(repo)) => ("github", Some(repo.to_string())),
    };
    wire::IssueSourceResult {
        project_id: project.as_str().to_owned(),
        source: wire::IssueSource {
            kind: kind.to_owned(),
            repository,
        },
        synced_at: source.and_then(|source| source.synced_at).map(millis),
    }
}

/// `iss_…` names an issue by identity; digits name it by number.
fn issue_ref(value: &str) -> Result<IssueRef, Refused> {
    if value.starts_with("iss_") {
        return IssueId::new(value)
            .map(IssueRef::Id)
            .map_err(|_| Refused::Invalid);
    }
    let number = value.parse::<u32>().map_err(|_| Refused::Invalid)?;
    IssueNumber::new(number)
        .map(IssueRef::Number)
        .map_err(|_| Refused::Invalid)
}

fn labels(values: Vec<String>) -> Result<Labels, Refused> {
    let labels = values
        .iter()
        .map(|label| Label::new(label))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| Refused::Invalid)?;
    Labels::new(labels).map_err(|_| Refused::Invalid)
}

fn external(value: &wire::IssueExternal) -> Result<ExternalIssue, Refused> {
    ExternalIssue::parse(&value.source, &value.reference).map_err(|_| Refused::Invalid)
}

fn code(refused: &Refused) -> wire::IssueErrorCode {
    use wire::IssueErrorCode as Code;
    match refused {
        Refused::Invalid => Code::InvalidRequest,
        Refused::ThreadNotFound => Code::IssueThreadNotFound,
        Refused::Unavailable => Code::IssuesUnavailable,
        Refused::Issue(error) => error_code(error),
    }
}

/// How each of the issues service's refusals is told, to a person's method
/// and to a thread's tool alike.
pub fn error_code(error: &IssueError) -> wire::IssueErrorCode {
    use wire::IssueErrorCode as Code;
    match error {
        IssueError::NotFound => Code::IssueNotFound,
        IssueError::Stale => Code::IssueStale,
        IssueError::NotPermitted { .. } => Code::IssueNotPermitted,
        IssueError::PolicyUnavailable | IssueError::Unavailable => Code::IssuesUnavailable,
        IssueError::SourcedElsewhere => Code::IssueProjectExternal,
        IssueError::NoSource => Code::IssueProjectNotExternal,
        IssueError::Source(SourceError::NotConnected) => Code::IssueSourceNotConnected,
        IssueError::Source(SourceError::NotFound) => Code::IssueSourceNotFound,
        IssueError::Source(SourceError::Unauthorized) => Code::IssueSourceUnauthorized,
        IssueError::Source(SourceError::Unreachable) => Code::IssueSourceUnreachable,
        IssueError::Refused(refusal) => match refusal {
            IssueRefusal::Stale => Code::IssueStale,
            IssueRefusal::Closed => Code::IssueClosed,
            IssueRefusal::StatusMove => Code::IssueStatusMove,
            IssueRefusal::AlreadyThere => Code::IssueAlreadyThere,
            IssueRefusal::NotThere => Code::IssueNotThere,
            IssueRefusal::Unchanged => Code::IssueUnchanged,
            IssueRefusal::OwnParent => Code::IssueOwnParent,
            IssueRefusal::TooManyLinks => Code::IssueTooManyLinks,
        },
    }
}

fn status(value: wire::IssueStatus) -> Status {
    match value {
        wire::IssueStatus::Backlog => Status::Backlog,
        wire::IssueStatus::Todo => Status::Todo,
        wire::IssueStatus::Working => Status::Working,
        wire::IssueStatus::Review => Status::Review,
        wire::IssueStatus::Done => Status::Done,
        wire::IssueStatus::Canceled => Status::Canceled,
    }
}

fn wire_status(value: Status) -> wire::IssueStatus {
    match value {
        Status::Backlog => wire::IssueStatus::Backlog,
        Status::Todo => wire::IssueStatus::Todo,
        Status::Working => wire::IssueStatus::Working,
        Status::Review => wire::IssueStatus::Review,
        Status::Done => wire::IssueStatus::Done,
        Status::Canceled => wire::IssueStatus::Canceled,
    }
}

fn priority(value: wire::IssuePriority) -> Priority {
    match value {
        wire::IssuePriority::None => Priority::None,
        wire::IssuePriority::Urgent => Priority::Urgent,
        wire::IssuePriority::High => Priority::High,
        wire::IssuePriority::Medium => Priority::Medium,
        wire::IssuePriority::Low => Priority::Low,
    }
}

fn wire_priority(value: Priority) -> wire::IssuePriority {
    match value {
        Priority::None => wire::IssuePriority::None,
        Priority::Urgent => wire::IssuePriority::Urgent,
        Priority::High => wire::IssuePriority::High,
        Priority::Medium => wire::IssuePriority::Medium,
        Priority::Low => wire::IssuePriority::Low,
    }
}

fn intent(value: wire::IssueIntent) -> Intent {
    match value {
        wire::IssueIntent::Note => Intent::Note,
        wire::IssueIntent::Plan => Intent::Plan,
        wire::IssueIntent::Update => Intent::Update,
        wire::IssueIntent::Question => Intent::Question,
        wire::IssueIntent::Review => Intent::Review,
        wire::IssueIntent::Done => Intent::Done,
    }
}

fn wire_intent(value: Intent) -> wire::IssueIntent {
    match value {
        Intent::Note => wire::IssueIntent::Note,
        Intent::Plan => wire::IssueIntent::Plan,
        Intent::Update => wire::IssueIntent::Update,
        Intent::Question => wire::IssueIntent::Question,
        Intent::Review => wire::IssueIntent::Review,
        Intent::Done => wire::IssueIntent::Done,
    }
}

/// Milliseconds before 1970 never occur; a clock that said so reads as 0.
fn millis(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn wire_actor(actor: &Actor) -> wire::IssueActor {
    match actor {
        Actor::Person(person) => wire::IssueActor {
            kind: "person".to_owned(),
            id: person.as_str().to_owned(),
        },
        Actor::Thread(thread) => wire::IssueActor {
            kind: "thread".to_owned(),
            id: thread.as_str().to_owned(),
        },
        Actor::Tracker(source) => wire::IssueActor {
            kind: "tracker".to_owned(),
            id: source.as_str().to_owned(),
        },
    }
}

fn wire_external(link: &ExternalIssue) -> wire::IssueExternal {
    wire::IssueExternal {
        source: link.source().as_str().to_owned(),
        reference: link.reference(),
    }
}

fn wire_assignment(assignment: &Assignment) -> wire::IssueAssignment {
    wire::IssueAssignment {
        thread_id: assignment.thread.as_str().to_owned(),
        started_at: millis(assignment.started_at),
    }
}

pub fn wire_issue(issue: &Issue) -> wire::Issue {
    wire::Issue {
        issue_id: issue.id.as_str().to_owned(),
        number: u64::from(issue.number.get()),
        project_id: issue.project.as_str().to_owned(),
        title: issue.title.as_str().to_owned(),
        description: issue.description.as_str().to_owned(),
        status: wire_status(issue.status),
        priority: wire_priority(issue.priority),
        labels: issue
            .labels
            .as_slice()
            .iter()
            .map(|label| label.as_str().to_owned())
            .collect(),
        parent_id: issue.parent.as_ref().map(|id| id.as_str().to_owned()),
        external: issue.external.iter().map(wire_external).collect(),
        created_by: wire_actor(&issue.created_by),
        created_at: millis(issue.created_at),
        updated_at: millis(issue.updated_at),
        version: issue.version,
        lead: issue.lead.as_ref().map(wire_assignment),
        helpers: issue.helpers.iter().map(wire_assignment).collect(),
    }
}

fn wire_event(event: &IssueEvent) -> wire::IssueEvent {
    let mut out = wire::IssueEvent {
        change: String::new(),
        from: None,
        to: None,
        from_text: None,
        to_text: None,
        from_labels: None,
        to_labels: None,
        thread_id: None,
        source: None,
        reference: None,
    };
    let change = match event {
        IssueEvent::Opened => "opened",
        IssueEvent::StatusChanged { from, to } => {
            out.from = Some(from.as_str().to_owned());
            out.to = Some(to.as_str().to_owned());
            "statusChanged"
        }
        IssueEvent::PriorityChanged { from, to } => {
            out.from = Some(from.as_str().to_owned());
            out.to = Some(to.as_str().to_owned());
            "priorityChanged"
        }
        IssueEvent::TitleChanged { from, to } => {
            out.from = Some(from.as_str().to_owned());
            out.to = Some(to.as_str().to_owned());
            "titleChanged"
        }
        IssueEvent::DescriptionChanged { from, to } => {
            out.from_text = Some(from.as_str().to_owned());
            out.to_text = Some(to.as_str().to_owned());
            "descriptionChanged"
        }
        IssueEvent::LabelsChanged { from, to } => {
            let names = |labels: &Labels| {
                labels
                    .as_slice()
                    .iter()
                    .map(|label| label.as_str().to_owned())
                    .collect()
            };
            out.from_labels = Some(names(from));
            out.to_labels = Some(names(to));
            "labelsChanged"
        }
        IssueEvent::ParentChanged { from, to } => {
            out.from = from.as_ref().map(|id| id.as_str().to_owned());
            out.to = to.as_ref().map(|id| id.as_str().to_owned());
            "parentChanged"
        }
        IssueEvent::HandedTo { thread, from } => {
            out.thread_id = Some(thread.as_str().to_owned());
            out.from = from.as_ref().map(|from| from.as_str().to_owned());
            "handedTo"
        }
        IssueEvent::LeadRemoved { thread } => {
            out.thread_id = Some(thread.as_str().to_owned());
            "leadRemoved"
        }
        IssueEvent::HelperAdded { thread } => {
            out.thread_id = Some(thread.as_str().to_owned());
            "helperAdded"
        }
        IssueEvent::HelperRemoved { thread } => {
            out.thread_id = Some(thread.as_str().to_owned());
            "helperRemoved"
        }
        IssueEvent::Linked { external } => {
            out.source = Some(external.source().as_str().to_owned());
            out.reference = Some(external.reference());
            "linked"
        }
        IssueEvent::Unlinked { external } => {
            out.source = Some(external.source().as_str().to_owned());
            out.reference = Some(external.reference());
            "unlinked"
        }
    };
    out.change = change.to_owned();
    out
}

pub fn wire_entry(entry: &Entry) -> wire::IssueEntry {
    let mut out = wire::IssueEntry {
        entry_id: entry.id.as_str().to_owned(),
        at: millis(entry.at),
        author: wire_actor(&entry.author),
        kind: String::new(),
        body: None,
        intent: None,
        decision: None,
        event: None,
    };
    match &entry.kind {
        EntryKind::Comment {
            body,
            intent,
            decision,
        } => {
            out.kind = "comment".to_owned();
            out.body = Some(body.as_str().to_owned());
            out.intent = Some(wire_intent(*intent));
            out.decision = decision.as_ref().map(|decision| wire::IssueDecision {
                thread_id: decision.thread.as_str().to_owned(),
                decision_id: decision.decision.clone(),
            });
        }
        EntryKind::Event(event) => {
            out.kind = "event".to_owned();
            out.event = Some(wire_event(event));
        }
    }
    out
}

#[cfg(test)]
#[path = "../../tests/product/issues.rs"]
mod tests;
