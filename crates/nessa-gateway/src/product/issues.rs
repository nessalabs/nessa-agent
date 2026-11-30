//! The `issue.*` methods (nessa-agent#1540): a person's own issues, read and
//! changed through `nessa_issues`' service. This file only turns wire values
//! into the crate's values and back; what a change may do is the crate's.
//! Threads change issues through the `IssueTools` built-in server, not here.
//!
//! Every method checks that the caller may use the project the issue is in,
//! as the channel itself is checked (decision 3). Every answer fits one
//! frame: a list or a timeline page is cut to [`BUDGET`] at an item, and an
//! entry that does not fit whole comes with its texts cut to previews, so a
//! page always holds one item and a write that landed is never answered as
//! a failure (`issue-timeline.md`, "What a page carries").
//!
//! The statecharts are `docs/state/services/gateway/issue-lifecycle.md`,
//! `issue-timeline.md` and `issue-tree.md`.
use super::{
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::ConversationError;
use crate::conversation::domain::ChannelId;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_issues::application::{
    CreateIssue, IssueCursor, IssueError, IssueFilter, IssueRef, IssuesService, PersonChange,
    ProjectSource, SourceError, TextField,
};
use nessa_issues::domain::{
    Actor, Assignment, CommentBody, Description, Entry, EntryId, EntryKind, ExternalIssue,
    ExternalProject, Intent, Issue, IssueEdit, IssueEvent, IssueId, IssueNumber, IssueRefusal,
    Label, Labels, OpenedValues, Owner, PersonMove, Priority, ProjectId, Status, ThreadId, Title,
};
use nessa_protocol::product::generated as wire;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_sdk::application::agent_execution::sessions::NoteDelivery;
use nessa_sdk::domain::agent_execution::executions::Initiator;
use serde::de::DeserializeOwned;

/// What one answer may hold: a frame, less room for its envelope.
pub const BUDGET: usize = wire::MAX_PAYLOAD_BYTES as usize - 2048;
/// How much of a long text a page shows when the whole would not fit.
pub const PREVIEW_BYTES: usize = 512;

/// Why a request was not carried out, before it is told as a code.
enum Refused {
    Invalid,
    ThreadNotFound,
    /// The caller may not use this project (decision 3).
    Project,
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
        "issue.readText" => call.read_text().await,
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

    /// Whether the caller may use `project`, asked as the channel's own
    /// methods ask it. Without conversations only the default project is
    /// there.
    async fn project_allowed(&self, project: &ProjectId) -> Result<(), Refused> {
        allowed(self.state, self.session, &self.frame.id, project).await
    }

    /// The issue `issue` names, in a project the caller may use. An issue
    /// never moves project, so the check holds for the write that follows.
    async fn allowed_issue(&self, issue: &str) -> Result<Issue, Refused> {
        let found = self
            .service
            .issue(self.owner.clone(), issue_ref(issue)?)
            .await?;
        self.project_allowed(&found.project).await?;
        Ok(found)
    }

    async fn change(&self, issue: &str, version: u64, change: PersonChange) -> Answer {
        let id = self.allowed_issue(issue).await?.id;
        let issue = self
            .service
            .person_change(
                self.owner.clone(),
                self.author.clone(),
                IssueRef::Id(id),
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
        let project = ProjectId::new(&params.project_id).map_err(|_| Refused::Invalid)?;
        self.project_allowed(&project).await?;
        let lead = match &params.lead_thread_id {
            Some(thread) => Some(self.thread(thread).await?),
            None => None,
        };
        let create = CreateIssue {
            project,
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
        if ["projectId", "status", "includeClosed", "before"]
            .iter()
            .any(|field| self.sent_null(field))
        {
            return Err(Refused::Invalid);
        }
        let params: wire::IssueListParams = self.params()?;
        let project = params
            .project_id
            .as_deref()
            .map(ProjectId::new)
            .transpose()
            .map_err(|_| Refused::Invalid)?;
        if let Some(project) = &project {
            self.project_allowed(project).await?;
        }
        let filter = IssueFilter {
            project,
            include_closed: params.include_closed.unwrap_or(false),
            status: params.status.map(status),
        };
        let page = self
            .service
            .list(
                self.owner.clone(),
                filter,
                params.before.as_ref().map(cursor_from),
            )
            .await?;
        // Across projects, a card of a project the caller may not use is
        // left out; the cursors still count past it.
        let mut asked: Vec<(ProjectId, bool)> = Vec::new();
        let mut cards = Vec::with_capacity(page.issues.len());
        for issue in &page.issues {
            let shown = match asked.iter().find(|(seen, _)| seen == &issue.project) {
                Some((_, shown)) => *shown,
                None => {
                    let shown = match self.project_allowed(&issue.project).await {
                        Ok(()) => true,
                        Err(Refused::Project) => false,
                        Err(other) => return Err(other),
                    };
                    asked.push((issue.project.clone(), shown));
                    shown
                }
            };
            cards.push((issue.change_seq, shown.then(|| wire_card(issue))));
        }
        let mut result = wire::IssueListResult {
            issues: Vec::new(),
            before: None,
            head: wire_cursor(&page.head),
            more: page.more,
            restarted: page.restarted.then_some(true),
        };
        let kept = fit(&result, &cards, |(_, card)| card.as_ref());
        if kept < cards.len() {
            result.more = true;
        }
        result.before = kept.checked_sub(1).map(|last| wire::IssueCursor {
            incarnation: page.head.incarnation.clone(),
            change_seq: cards[last].0,
        });
        result.issues = cards
            .into_iter()
            .take(kept)
            .filter_map(|(_, card)| card)
            .collect();
        json(&result)
    }

    async fn read(&self) -> Answer {
        let params: wire::IssueReadParams = self.params()?;
        let before = match params.before.as_deref() {
            None => None,
            Some(entry) => Some(EntryId::new(entry).map_err(|_| Refused::Invalid)?),
        };
        let id = self.allowed_issue(&params.issue).await?.id;
        let read = self
            .service
            .read(self.owner.clone(), IssueRef::Id(id), before)
            .await?;
        json(&read_page(&read.issue, &read.entries, read.more))
    }

    async fn read_text(&self) -> Answer {
        let params: wire::IssueReadTextParams = self.params()?;
        let entry = params
            .entry_id
            .as_deref()
            .map(EntryId::new)
            .transpose()
            .map_err(|_| Refused::Invalid)?;
        let field = params.field.as_deref().map(text_field).transpose()?;
        let id = self.allowed_issue(&params.issue).await?.id;
        let text = self
            .service
            .read_text(self.owner.clone(), IssueRef::Id(id), entry, field)
            .await?;
        json(&wire::IssueReadTextResult {
            bytes: bytes(&text),
            text,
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
            number => Ok(self.service.issue(self.owner.clone(), number).await?.id),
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
        let body = CommentBody::new(&params.body).map_err(|_| Refused::Invalid)?;
        let issue = IssueRef::Id(self.allowed_issue(&params.issue).await?.id);
        let surface = self.session.context().credential_id().as_str().to_owned();
        let entry = self
            .service
            .comment(
                self.owner.clone(),
                self.author.clone(),
                issue.clone(),
                body.clone(),
                params.intent.map(intent).unwrap_or_default(),
                surface,
            )
            .await?;
        self.tell_lead(issue, &body).await;
        json(&wire::IssueCommentResult {
            entry_id: entry.id.as_str().to_owned(),
            issue_id: entry.issue.as_str().to_owned(),
            at: millis(entry.at),
        })
    }

    /// Hand the person's comment to the issue's lead thread with its next
    /// turn, as a note: it starts no turn of its own. The timeline already
    /// holds the comment, so a note that cannot be left is only logged.
    async fn tell_lead(&self, issue: IssueRef, body: &CommentBody) {
        let Some(conversations) = self.state.conversation.service.as_ref() else {
            return;
        };
        let Ok(issue) = self.service.issue(self.owner.clone(), issue).await else {
            return;
        };
        let Some(lead) = issue.lead.as_ref() else {
            return;
        };
        let Ok(conversation) = super::conversation::conversation_id(lead.thread.as_str()) else {
            return;
        };
        let text = format!(
            "Your person commented on issue #{} \"{}\" ({}):\n\n{}",
            issue.number.get(),
            issue.title.as_str(),
            issue.id.as_str(),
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
    /// A project the caller may use.
    async fn project(&self, id: &str) -> Result<ProjectId, Refused> {
        let project = ProjectId::new(id).map_err(|_| Refused::Invalid)?;
        self.project_allowed(&project).await?;
        Ok(project)
    }

    async fn read_source(&self) -> Answer {
        let params: wire::IssueReadSourceParams = self.params()?;
        let project = self.project(&params.project_id).await?;
        let source = self
            .service
            .source(self.owner.clone(), project.clone())
            .await?;
        json(&wire_source(&project, source.as_ref()))
    }

    async fn set_source(&self) -> Answer {
        let params: wire::IssueSetSourceParams = self.params()?;
        let project = self.project(&params.project_id).await?;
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
            .sync(self.owner.clone(), self.project(&params.project_id).await?)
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
        Refused::Project => Code::IssueNotPermitted,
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
        IssueError::ParentCycle => Code::IssueParentCycle,
        IssueError::ParentTooDeep => Code::IssueParentTooDeep,
        IssueError::ParentOtherProject => Code::IssueParentOtherProject,
        IssueError::Refused(refusal) => match refusal {
            IssueRefusal::Stale => Code::IssueStale,
            IssueRefusal::Closed => Code::IssueClosed,
            IssueRefusal::StatusMove => Code::IssueStatusMove,
            IssueRefusal::AlreadyThere => Code::IssueAlreadyThere,
            IssueRefusal::NotThere => Code::IssueNotThere,
            IssueRefusal::Unchanged => Code::IssueUnchanged,
            IssueRefusal::OwnParent => Code::IssueOwnParent,
            IssueRefusal::TooManyLinks => Code::IssueTooManyLinks,
            IssueRefusal::TooManyHelpers => Code::IssueTooManyHelpers,
            IssueRefusal::MirrorField => Code::IssueMirrorField,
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

fn names(labels: &Labels) -> Vec<String> {
    labels
        .as_slice()
        .iter()
        .map(|label| label.as_str().to_owned())
        .collect()
}

fn bytes(text: &str) -> u64 {
    u64::try_from(text.len()).unwrap_or(u64::MAX)
}

pub fn wire_issue(issue: &Issue) -> wire::Issue {
    wire::Issue {
        issue_id: issue.id.as_str().to_owned(),
        number: u64::from(issue.number.get()),
        project_id: issue.project.as_str().to_owned(),
        title: issue.title.as_str().to_owned(),
        description: issue.description.as_str().to_owned(),
        description_cut: issue.description_source_bytes.map(|_| true),
        description_source_bytes: issue.description_source_bytes,
        status: wire_status(issue.status),
        priority: wire_priority(issue.priority),
        labels: names(&issue.labels),
        parent_id: issue.parent.as_ref().map(|id| id.as_str().to_owned()),
        external: issue.external.iter().map(wire_external).collect(),
        created_by: wire_actor(&issue.created_by),
        created_at: millis(issue.created_at),
        updated_at: millis(issue.updated_at),
        version: issue.version,
        change_seq: issue.change_seq,
        lead: issue.lead.as_ref().map(wire_assignment),
        helpers: issue.helpers.iter().map(wire_assignment).collect(),
        child_count: issue.tally.children,
        entry_count: issue.tally.entries,
        last_entry_at: millis(issue.tally.last_entry_at),
    }
}

/// An issue as a list or the feed shows it: everything but its description.
pub fn wire_card(issue: &Issue) -> wire::IssueCard {
    wire::IssueCard {
        issue_id: issue.id.as_str().to_owned(),
        number: u64::from(issue.number.get()),
        project_id: issue.project.as_str().to_owned(),
        title: issue.title.as_str().to_owned(),
        description_bytes: bytes(issue.description.as_str()),
        status: wire_status(issue.status),
        priority: wire_priority(issue.priority),
        labels: names(&issue.labels),
        parent_id: issue.parent.as_ref().map(|id| id.as_str().to_owned()),
        external: issue.external.iter().map(wire_external).collect(),
        created_by: wire_actor(&issue.created_by),
        created_at: millis(issue.created_at),
        updated_at: millis(issue.updated_at),
        version: issue.version,
        change_seq: issue.change_seq,
        lead: issue.lead.as_ref().map(wire_assignment),
        helpers: issue.helpers.iter().map(wire_assignment).collect(),
        child_count: issue.tally.children,
        helper_count: u64::try_from(issue.helpers.len()).unwrap_or(u64::MAX),
        entry_count: issue.tally.entries,
        last_entry_at: millis(issue.tally.last_entry_at),
    }
}

pub fn wire_cursor(cursor: &IssueCursor) -> wire::IssueCursor {
    wire::IssueCursor {
        incarnation: cursor.incarnation.clone(),
        change_seq: cursor.change_seq,
    }
}

pub fn cursor_from(cursor: &wire::IssueCursor) -> IssueCursor {
    IssueCursor {
        incarnation: cursor.incarnation.clone(),
        change_seq: cursor.change_seq,
    }
}

fn text_field(value: &str) -> Result<TextField, Refused> {
    Ok(match value {
        "description" => TextField::Description,
        "body" => TextField::Body,
        "from" => TextField::From,
        "to" => TextField::To,
        _ => return Err(Refused::Invalid),
    })
}

/// Whether the caller of `request` may use `project`, asked as the channel's
/// own methods ask it. Without conversations only the default project is
/// there.
async fn allowed(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request: &str,
    project: &ProjectId,
) -> Result<(), Refused> {
    let channel = ChannelId::new(project.as_str()).map_err(|_| Refused::Project)?;
    let Some(conversations) = state.conversation.service.as_ref() else {
        return if channel.is_default() {
            Ok(())
        } else {
            Err(Refused::Project)
        };
    };
    let caller = super::conversation::caller(session, request.to_owned());
    match conversations.admits_channel_use(&caller, &channel).await {
        Ok(()) => Ok(()),
        Err(ConversationError::Unavailable) => Err(Refused::Unavailable),
        Err(_) => Err(Refused::Project),
    }
}

/// Whether the caller may use `project`: `Ok(false)` when not, `Err` with
/// the code to tell when that could not be decided.
pub(super) async fn project_allowed(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request: &str,
    project: &ProjectId,
) -> Result<bool, wire::IssueErrorCode> {
    match allowed(state, session, request, project).await {
        Ok(()) => Ok(true),
        Err(Refused::Project) => Ok(false),
        Err(other) => Err(code(&other)),
    }
}

/// The start of `text`, at most [`PREVIEW_BYTES`], cut on a character.
fn preview(text: &str) -> &str {
    if text.len() <= PREVIEW_BYTES {
        return text;
    }
    let mut end = PREVIEW_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// A text as a page shows it: whole, or with `cut` its preview, the
/// whole's size and a cut mark when it is longer.
fn shown(text: &str, cut: bool) -> (String, Option<u64>, Option<bool>) {
    if cut && text.len() > PREVIEW_BYTES {
        (preview(text).to_owned(), Some(bytes(text)), Some(true))
    } else {
        (text.to_owned(), None, None)
    }
}

fn wire_opened(values: &OpenedValues, cut: bool) -> wire::IssueOpenedValues {
    let (description, _, description_cut) = shown(values.description.as_str(), cut);
    wire::IssueOpenedValues {
        title: values.title.as_str().to_owned(),
        description,
        description_bytes: bytes(values.description.as_str()),
        description_cut,
        status: wire_status(values.status),
        priority: wire_priority(values.priority),
        labels: names(&values.labels),
        parent_id: values.parent.as_ref().map(|id| id.as_str().to_owned()),
        external: values.external.iter().map(wire_external).collect(),
        lead_thread_id: values.lead.as_ref().map(|lead| lead.as_str().to_owned()),
    }
}

/// An event as the wire tells it; with `cut`, its long texts as previews.
fn wire_event(event: &IssueEvent, cut: bool) -> wire::IssueEvent {
    let mut out = wire::IssueEvent {
        change: String::new(),
        from: None,
        to: None,
        from_bytes: None,
        to_bytes: None,
        from_cut: None,
        to_cut: None,
        from_labels: None,
        to_labels: None,
        thread_id: None,
        source: None,
        reference: None,
        child_id: None,
        child_number: None,
        opened: None,
    };
    let change = match event {
        IssueEvent::Opened(values) => {
            out.opened = Some(wire_opened(values, cut));
            "opened"
        }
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
            let (from, from_bytes, from_cut) = shown(from.as_str(), cut);
            let (to, to_bytes, to_cut) = shown(to.as_str(), cut);
            out.from = Some(from);
            out.to = Some(to);
            out.from_bytes = from_bytes;
            out.to_bytes = to_bytes;
            out.from_cut = from_cut;
            out.to_cut = to_cut;
            "descriptionChanged"
        }
        IssueEvent::LabelsChanged { from, to } => {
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
        IssueEvent::SubIssueOpened { child, number } => {
            out.child_id = Some(child.as_str().to_owned());
            out.child_number = Some(u64::from(number.get()));
            "subIssueOpened"
        }
    };
    out.change = change.to_owned();
    out
}

/// One entry as the wire tells it, whole.
pub fn wire_entry(entry: &Entry) -> wire::IssueEntry {
    shaped_entry(entry, false)
}

/// One entry with its long texts as previews, each with its whole size: the
/// one cut shape, for every reader with less room than a whole entry.
pub fn entry_preview(entry: &Entry) -> wire::IssueEntry {
    shaped_entry(entry, true)
}

/// One entry, with `cut` its long texts as previews.
fn shaped_entry(entry: &Entry, cut: bool) -> wire::IssueEntry {
    let mut out = wire::IssueEntry {
        entry_id: entry.id.as_str().to_owned(),
        at: millis(entry.at),
        author: wire_actor(&entry.author),
        kind: String::new(),
        body: None,
        body_bytes: None,
        body_cut: None,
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
            let (body, body_bytes, body_cut) = shown(body.as_str(), cut);
            out.kind = "comment".to_owned();
            out.body = Some(body);
            out.body_bytes = body_bytes;
            out.body_cut = body_cut;
            out.intent = Some(wire_intent(*intent));
            out.decision = decision.as_ref().map(|decision| wire::IssueDecision {
                thread_id: decision.thread.as_str().to_owned(),
                decision_id: decision.decision.clone(),
            });
        }
        EntryKind::Event(event) => {
            out.kind = "event".to_owned();
            out.event = Some(wire_event(event, cut));
        }
    }
    out
}

fn json_len<T: serde::Serialize>(value: &T) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |text| text.len())
}

/// How many of `items` fit [`BUDGET`] beside `around` (the answer with an
/// empty list), counting each item's text and a comma. At least one is
/// always kept. An item `shown` leaves out still counts as kept, at no
/// cost, so a cursor past it stays right.
pub(super) fn fit<A: serde::Serialize, I, T: serde::Serialize>(
    around: &A,
    items: &[I],
    shown: impl Fn(&I) -> Option<&T>,
) -> usize {
    let mut size = json_len(around);
    let mut kept = 0;
    for item in items {
        let extra = shown(item).map_or(0, |value| json_len(value).saturating_add(1));
        if kept > 0 && size.saturating_add(extra) > BUDGET {
            break;
        }
        size = size.saturating_add(extra);
        kept += 1;
    }
    kept
}

/// `issue.read`'s answer: the issue and the newest of `entries` (oldest
/// first) that fit [`BUDGET`]. An entry that does not fit whole is tried
/// with its texts cut to previews; the run of newest entries ends at the
/// first that does not fit either way, except that one is always kept.
/// `more` is the store's, and true when the budget left some out.
pub fn read_page(issue: &Issue, entries: &[Entry], more: bool) -> wire::IssueReadResult {
    let mut page = wire::IssueReadResult {
        issue: wire_issue(issue),
        entries: Vec::new(),
        more_entries: more,
    };
    let mut size = json_len(&page);
    let mut kept: Vec<wire::IssueEntry> = Vec::new();
    for entry in entries.iter().rev() {
        let whole = shaped_entry(entry, false);
        let whole_len = json_len(&whole).saturating_add(1);
        if size.saturating_add(whole_len) <= BUDGET {
            size = size.saturating_add(whole_len);
            kept.push(whole);
            continue;
        }
        let cut = shaped_entry(entry, true);
        let cut_len = json_len(&cut).saturating_add(1);
        if kept.is_empty() || size.saturating_add(cut_len) <= BUDGET {
            size = size.saturating_add(cut_len);
            kept.push(cut);
            continue;
        }
        break;
    }
    if kept.len() < entries.len() {
        page.more_entries = true;
    }
    kept.reverse();
    page.entries = kept;
    page
}

#[cfg(test)]
#[path = "../../tests/product/issues.rs"]
mod tests;
