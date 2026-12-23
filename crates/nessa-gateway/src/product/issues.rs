use super::{
    session_journal::SocketJournal,
    socket::{admit_now, failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::{
    ConversationCaller, ConversationError, ConversationService, RequestedConversation,
};
use crate::conversation::domain::ChannelId;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{AuthenticatedSession, ScopedAppSession};
use nessa_auth::domain::{GroupId, Owner, OwnerRef, PrincipalId};
use nessa_issues::application::{
    CommentFrom, CreateIssue, GithubReader, IssueCursor, IssueError, IssueFilter, IssueRef,
    IssuesService, PersonChange, Refresh, SharedAction, SharedFacts, TextField,
};
use nessa_issues::domain::{
    Actor, Assignment, CommentBody, Description, Entry, EntryId, EntryKind, ExternalIssue, Intent,
    Issue, IssueEdit, IssueEvent, IssueId, IssueNumber, IssueRefusal, Label, Labels, OpenedValues,
    PersonMove, Priority, ProjectId, Status, ThreadId, Title,
};

use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_sdk::application::agent_execution::commands::CreationFailure;
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::domain::ConversationId;
use nessa_types::app_rights::AppRightReach;
use serde::de::DeserializeOwned;

#[path = "issue_slots.rs"]
mod slots;
pub(super) use slots::{attach_slot_pages, end_slot_pages};

pub const BUDGET: usize = nessa_product_values::limits::MAX_PAYLOAD_BYTES as usize - 2048;
pub const PREVIEW_BYTES: usize = 512;

enum Refused {
    Invalid,
    Code(nessa_contract_work::shapes::IssueErrorCode),
    ThreadNotFound,
    ThreadNotStarted,
    Denied,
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
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable.as_str(),
        );
    };
    let context = session.context();
    let named = match frame.params.get("owner") {
        None => None,
        Some(value) => {
            match serde_json::from_value::<nessa_product_values::shapes::WorkOwner>(value.clone()) {
                Ok(owner) => Some((owner.kind, owner.id)),
                Err(_) => {
                    return failure(
                        &frame.id,
                        nessa_contract_work::shapes::IssueErrorCode::InvalidRequest.as_str(),
                    )
                }
            }
        }
    };
    let Some(owner) = requested_owner(session, named.as_ref()) else {
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::InvalidRequest.as_str(),
        );
    };
    let reads = matches!(
        frame.method.as_str(),
        "issue.list"
            | "issue.read"
            | "issue.readText"
            | "issue.children"
            | "issue.readGithub"
            | "issue.slot"
            | "issue.slotClose"
    );
    let held: Result<Option<Box<dyn Send>>, nessa_contract_work::shapes::IssueErrorCode> = if reads
    {
        Ok(None)
    } else if shared_action(frame.method.as_str()).is_some() {
        let moves = frame.method == "issue.comment";
        match state.shared_hold(session, moves).await {
            Ok(held) => Ok(Some(held)),
            Err(AccessError::InvalidCredential) => {
                Err(nessa_contract_work::shapes::IssueErrorCode::IssueNotPermitted)
            }
            Err(_) => Err(nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable),
        }
    } else {
        state
            .group_hold(context.credential_id(), &owner)
            .await
            .map(|hold| hold.map(|hold| Box::new(hold) as Box<dyn Send>))
            .map_err(|_| nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable)
    };
    let _held = match held {
        Ok(held) => held,
        Err(code) => return failure(&frame.id, code.as_str()),
    };
    if frame.method == "issue.slotClose" {
        return slots::close_page(state, &frame);
    }
    let access = match board_access(&service, session, &owner, frame.method.as_str()) {
        Ok(Some(access)) => access,
        Ok(None) => {
            slots::end_named_page(state, &frame);
            return failure(
                &frame.id,
                nessa_contract_work::shapes::IssueErrorCode::IssueNotPermitted.as_str(),
            );
        }
        Err(_) => {
            return failure(
                &frame.id,
                nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable.as_str(),
            )
        }
    };
    let call = Call {
        state,
        session,
        service: &service,
        author: Actor::Person(context.principal_id().clone()),
        owner,
        access,
        app: None,
        frame: &frame,
    };
    if access == BoardAccess::Owner {
        let sources = service.sources().cloned();
        if let Some(answer) =
            super::issue_source::dispatch(state, session, sources, &call.owner, &frame).await
        {
            return answer;
        }
    }
    let answer = match frame.method.as_str() {
        "issue.create" => call.create().await,
        "issue.list" => call.list().await,
        "issue.read" => call.read().await,
        "issue.readText" => call.read_text().await,
        "issue.children" => call.children().await,
        "issue.update" => call.update().await,
        "issue.setStatus" => call.set_status().await,
        "issue.handOff" => call.hand_off().await,
        "issue.setHelper" => call.set_helper().await,
        "issue.comment" => call.comment().await,
        "issue.linkExternal" => call.link_external().await,
        "issue.slot" => call.slot().await,
        "issue.slotCall" => call.slot_call().await,
        "issue.readGithub" => {
            return match call.read_github().await {
                Ok(value) => success(&frame.id, &value),
                Err(code) => failure(&frame.id, code.as_str()),
            }
        }
        _ => Err(Refused::Invalid),
    };
    match answer {
        Ok(value) => success(&frame.id, &value),
        Err(refused) => failure(&frame.id, code(&refused).as_str()),
    }
}

pub(super) async fn dispatch_for_app(
    state: &ProductRouteState,
    app_session: &ScopedAppSession,
    journal: &SocketJournal,
    project: &str,
    frame: RequestFrame,
) -> OutgoingMessage {
    let app = app_session.app_identity();
    let Some(service) = state.issues.clone() else {
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable.as_str(),
        );
    };
    let Some(conversations) = state.conversation.service.as_ref() else {
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable.as_str(),
        );
    };
    let (Ok(channel), Ok(scope)) = (ChannelId::new(project), ProjectId::new(project)) else {
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::IssueNotPermitted.as_str(),
        );
    };
    let owner = match conversations.channel_owner(&channel).await {
        Ok(Some(owner)) => owner,
        Ok(None) | Err(_) => {
            return failure(
                &frame.id,
                nessa_contract_work::shapes::IssueErrorCode::IssueNotPermitted.as_str(),
            )
        }
    };
    let call = Call {
        state,
        session: app,
        service: &service,
        author: Actor::App {
            app: app_session.binding().app().clone(),
            person: app_session.binding().person().clone(),
        },
        owner,
        access: BoardAccess::Owner,
        app: Some(AppReach {
            session: app_session,
            own: scope,
        }),
        frame: &frame,
    };
    let gate = super::conversation::caller(app, frame.id.clone());
    let answer = match frame.method.as_str() {
        "issue.create" => call.create_for_app(conversations, &gate).await,
        "issue.list" => unfenced(conversations, &gate, call.list()).await,
        "issue.read" => unfenced(conversations, &gate, call.read()).await,
        _ => Err(Refused::Invalid),
    };
    if matches!(answer, Err(Refused::Denied)) {
        journal.denied(app, &frame.method);
    }
    match answer {
        Ok(value) => success(&frame.id, &value),
        Err(refused) => failure(&frame.id, code(&refused).as_str()),
    }
}

async fn unfenced(
    conversations: &ConversationService,
    gate: &ConversationCaller,
    work: impl std::future::Future<Output = Answer>,
) -> Answer {
    conversations
        .while_unfenced(gate, work)
        .await
        .map_err(|_| Refused::Project)?
}

struct Lead {
    id: ConversationId,
    caller: ConversationCaller,
    requested: RequestedConversation,
}

impl Lead {
    fn thread(&self) -> Result<ThreadId, Refused> {
        ThreadId::new(&self.id.to_string()).map_err(|_| Refused::Invalid)
    }
}

fn lead_refused(failure: CreationFailure<ConversationError>) -> Refused {
    match failure {
        CreationFailure::Target(ConversationError::PrincipalFenced) => Refused::Project,
        CreationFailure::Target(ConversationError::Unavailable | ConversationError::Storage(_))
        | CreationFailure::Storage(_)
        | CreationFailure::TaskFault(_) => Refused::Unavailable,
        _ => Refused::ThreadNotStarted,
    }
}

struct Call<'a> {
    state: &'a ProductRouteState,
    session: &'a AuthenticatedSession,
    service: &'a IssuesService,
    owner: Owner,
    author: Actor,
    access: BoardAccess,
    app: Option<AppReach<'a>>,
    frame: &'a RequestFrame,
}

struct AppReach<'a> {
    session: &'a ScopedAppSession,
    own: ProjectId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BoardAccess {
    Owner,
    Shared(SharedAction),
}

pub(super) fn shared_action(method: &str) -> Option<SharedAction> {
    match method {
        "issue.list" | "issue.read" | "issue.readText" | "issue.children" | "issue.follow" => {
            Some(SharedAction::Read)
        }
        "issue.comment" => Some(SharedAction::Comment),
        _ => None,
    }
}

type Answer = Result<serde_json::Value, Refused>;

fn json<T: serde::Serialize>(value: &T) -> Answer {
    serde_json::to_value(value).map_err(|_| Refused::Unavailable)
}

impl Call<'_> {
    fn params<T: DeserializeOwned>(&self) -> Result<T, Refused> {
        serde_json::from_value(self.frame.params.clone()).map_err(|_| Refused::Invalid)
    }

    fn sent_null(&self, field: &str) -> bool {
        self.frame
            .params
            .get(field)
            .is_some_and(serde_json::Value::is_null)
    }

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

    async fn start_lead(
        &self,
        project: &ProjectId,
        start: &nessa_contract_work::shapes::IssueStartLead,
    ) -> Result<ThreadId, Refused> {
        let conversations = self
            .state
            .conversation
            .service
            .as_ref()
            .ok_or(Refused::Unavailable)?;
        let lead = self.lead(project, start).await?;
        let thread = lead.thread()?;
        let store = conversations.commands().ok_or(Refused::Unavailable)?;
        conversations
            .create_command(store, lead.id, lead.caller, lead.requested)
            .await
            .map_err(lead_refused)?;
        Ok(thread)
    }

    async fn lead(
        &self,
        project: &ProjectId,
        start: &nessa_contract_work::shapes::IssueStartLead,
    ) -> Result<Lead, Refused> {
        let conversations = self
            .state
            .conversation
            .service
            .as_ref()
            .ok_or(Refused::Unavailable)?;
        if self.app.is_none() {
            admit_now(
                self.state,
                self.session,
                nessa_contract_sessions::methods::names::CONVERSATION_CREATE,
            )
            .await
            .map_err(|_| Refused::Project)?;
        }
        let channel = (project.as_str() != ChannelId::DEFAULT)
            .then(|| ChannelId::new(project.as_str()))
            .transpose()
            .map_err(|_| Refused::Invalid)?;
        let id = ConversationId::new(&uuid::Uuid::new_v4().to_string())
            .map_err(|_| Refused::Unavailable)?;
        let caller = self.lead_caller("start", &id);
        let default_mode = conversations
            .creation_default_mode(&caller, channel.as_ref())
            .await
            .map_err(|_| Refused::Unavailable)?;
        let approval_mode = self.app.as_ref().map(|_| ConversationApprovalMode::Auto);
        super::owner_phone::admit_creation(
            self.state,
            self.session,
            approval_mode.map(ConversationApprovalMode::as_str),
            default_mode.as_str(),
        )
        .await
        .map_err(|_| Refused::Project)?;
        Ok(Lead {
            id,
            caller,
            requested: RequestedConversation {
                agent: super::conversation::requested_agent(start.agent.as_deref()),
                model: start.model.clone(),
                approval_mode,
                environment: None,
                channel,
                fork: false,
            },
        })
    }

    fn lead_caller(&self, step: &str, thread: &ConversationId) -> ConversationCaller {
        super::conversation::caller(self.session, format!("issue-lead-{step}-{thread}"))
    }

    async fn abandon(&self, started: Option<ThreadId>) {
        let Some(thread) = started else {
            return;
        };
        if self.app.is_some() {
            return;
        }
        let (Some(conversations), Ok(id)) = (
            self.state.conversation.service.as_ref(),
            ConversationId::new(thread.as_str()),
        ) else {
            return;
        };
        let caller = self.lead_caller("delete", &id);
        if conversations
            .delete_with(id, caller, ChatArtifacts::Delete)
            .await
            .is_err()
        {
            tracing::warn!(
                thread = thread.as_str(),
                "a thread started for an issue that was refused could not be deleted"
            );
        }
    }

    async fn app_reaches(&self, project: &ProjectId) -> Result<(), Refused> {
        let Some(app) = &self.app else {
            return Ok(());
        };
        let reach = if *project == app.own {
            AppRightReach::Own
        } else {
            AppRightReach::Everywhere
        };
        match super::app_session::still_reaches(self.state, app.session, &self.frame.method, reach)
            .await
        {
            Ok(true) => Ok(()),
            Ok(false) => Err(Refused::Denied),
            Err(AccessError::Unavailable) => Err(Refused::Unavailable),
            Err(_) => Err(Refused::Project),
        }
    }

    async fn project_allowed(&self, project: &ProjectId) -> Result<(), Refused> {
        if self.app.is_some() {
            self.app_reaches(project).await?;
            return on_board(self.state, &self.owner, project).await;
        }
        reached(
            self.state,
            self.session,
            &self.frame.id,
            &self.owner,
            self.access,
            project,
            None,
        )
        .await
    }

    async fn allowed_issue(&self, issue: &str) -> Result<Issue, Refused> {
        let found = match self
            .service
            .issue(self.owner.clone(), issue_ref(issue)?)
            .await
        {
            Err(IssueError::NotFound) if missing_is_refused(self.access, self.app.is_some()) => {
                return Err(Refused::Project)
            }
            found => found?,
        };
        if self.app.is_some() {
            self.app_reaches(&found.project).await?;
            on_board(self.state, &self.owner, &found.project).await?;
            return Ok(found);
        }
        reached(
            self.state,
            self.session,
            &self.frame.id,
            &self.owner,
            self.access,
            &found.project,
            Some(&found.id),
        )
        .await?;
        Ok(found)
    }

    async fn read_github(
        &self,
    ) -> Result<serde_json::Value, nessa_contract_work::shapes::IssueErrorCode> {
        let params: nessa_contract_work::shapes::IssueReadGithubParams =
            self.params().map_err(|refused| code(&refused))?;
        let issue = self
            .allowed_issue(&params.issue)
            .await
            .map_err(|refused| code(&refused))?;
        let holds_sign_in = self.state.accounts.github.is_some()
            && admit_now(
                self.state,
                self.session,
                nessa_contract_work::methods::names::GITHUB_STATUS,
            )
            .await
            .is_ok();
        let refresh = match params.refresh {
            nessa_contract_work::shapes::IssueGithubRefresh::Cached => Refresh::Cached,
            nessa_contract_work::shapes::IssueGithubRefresh::Now => Refresh::Now,
        };
        let read = self
            .service
            .read_github(
                &self.owner,
                GithubReader::Person {
                    organization: self.session.context().organization_id().clone(),
                    principal: self.session.context().principal_id().clone(),
                },
                &issue,
                holds_sign_in,
                refresh,
            )
            .await
            .map_err(|refused| super::issue_github::refused(&refused))?;
        serde_json::to_value(super::issue_github::result(&issue.id, &read))
            .map_err(|_| nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable)
    }

    async fn change(&self, issue: &str, version: u64, change: PersonChange) -> Answer {
        let steady = self.state.owner_moves().steady().await;
        let id = self.allowed_issue(issue).await?.id;
        let issue = self
            .service
            .person_change(
                self.owner.clone(),
                self.author.clone(),
                IssueRef::Id(id),
                version,
                change,
                &steady,
            )
            .await?;
        json(&nessa_contract_work::shapes::IssueUpdateResult {
            issue: wire_issue(&issue),
        })
    }

    async fn create(&self) -> Answer {
        let (mut create, lead) = self.prepared_create().await?;
        let started = match lead {
            Some(start) => {
                let thread = self.start_lead(&create.project, &start).await?;
                create.lead = Some(thread.clone());
                Some(thread)
            }
            None => None,
        };
        self.land_create(create, started).await
    }

    async fn create_for_app(
        &self,
        conversations: &ConversationService,
        gate: &ConversationCaller,
    ) -> Answer {
        let (mut create, start) = self.prepared_create().await?;
        let Some(start) = start else {
            return unfenced(conversations, gate, self.land_create(create, None)).await;
        };
        let lead = self.lead(&create.project, &start).await?;
        let thread = lead.thread()?;
        create.lead = Some(thread.clone());
        conversations
            .create_then_while_unfenced(
                lead.id,
                lead.caller,
                lead.requested,
                gate,
                self.land_create(create, Some(thread)),
            )
            .await
            .map_err(lead_refused)?
            .map_err(|_| Refused::Project)?
    }

    async fn prepared_create(
        &self,
    ) -> Result<
        (
            CreateIssue,
            Option<nessa_contract_work::shapes::IssueStartLead>,
        ),
        Refused,
    > {
        if [
            "description",
            "priority",
            "labels",
            "parent",
            "external",
            "leadThreadId",
            "startLead",
        ]
        .iter()
        .any(|field| self.sent_null(field))
        {
            return Err(Refused::Invalid);
        }
        let params: nessa_contract_work::shapes::IssueCreateParams = self.params()?;
        let project = ProjectId::new(&params.project_id).map_err(|_| Refused::Invalid)?;
        let title = Title::new(&params.title).map_err(|_| Refused::Invalid)?;
        self.project_allowed(&project).await?;
        if let (Some(_), Some(parent)) = (&self.app, params.parent.as_deref()) {
            self.allowed_issue(parent).await?;
        }
        let mut create = CreateIssue {
            project,
            title,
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
            lead: None,
        };
        match (params.lead_thread_id, params.start_lead) {
            (Some(_), Some(_)) => Err(Refused::Invalid),
            (Some(thread), None) => {
                create.lead = Some(self.thread(&thread).await?);
                Ok((create, None))
            }
            (None, start) => Ok((create, start)),
        }
    }

    async fn land_create(&self, create: CreateIssue, started: Option<ThreadId>) -> Answer {
        let project = create.project.clone();
        let steady = self.state.owner_moves().steady().await;
        if let Err(refused) = self.project_allowed(&project).await {
            drop(steady);
            self.abandon(started).await;
            return Err(refused);
        }
        let created = self
            .service
            .create(self.owner.clone(), self.author.clone(), create, &steady)
            .await;
        drop(steady);
        let issue = match created {
            Ok(issue) => issue,
            Err(error) => {
                self.abandon(started).await;
                return Err(error.into());
            }
        };
        json(&nessa_contract_work::shapes::IssueCreateResult {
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
        let params: nessa_contract_work::shapes::IssueListParams = self.params()?;
        let project = params
            .project_id
            .as_deref()
            .map(ProjectId::new)
            .transpose()
            .map_err(|_| Refused::Invalid)?
            .or_else(|| self.app.as_ref().map(|app| app.own.clone()));
        match (&project, self.access) {
            (Some(project), _) => self.project_allowed(project).await?,
            (None, BoardAccess::Owner) => {}
            (None, BoardAccess::Shared(_)) => return Err(Refused::Project),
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
        let mut asked: Vec<(ProjectId, bool)> = Vec::new();
        let mut cards = Vec::with_capacity(page.issues.len());
        for issue in &page.issues {
            let shown = match asked.iter().find(|(seen, _)| seen == &issue.project) {
                Some((_, shown)) => *shown,
                None => {
                    let shown = match self.project_allowed(&issue.project).await {
                        Ok(()) => true,
                        Err(Refused::Denied | Refused::Project) => false,
                        Err(other) => return Err(other),
                    };
                    asked.push((issue.project.clone(), shown));
                    shown
                }
            };
            cards.push((issue.change_seq, shown.then(|| wire_card(issue))));
        }
        let head = listed_head(
            &page.head,
            self.app.is_some(),
            cards.iter().map(|(seq, _)| *seq),
        );
        let mut result = nessa_contract_work::shapes::IssueListResult {
            provider_board: None,
            issues: Vec::new(),
            before: None,
            head: wire_cursor(&head),
            more: page.more,
            restarted: page.restarted.then_some(true),
        };
        let kept = fit(&result, &cards, |(_, card)| card.as_ref());
        if kept < cards.len() {
            result.more = true;
        }
        result.before = kept
            .checked_sub(1)
            .map(|last| nessa_contract_work::shapes::IssueCursor {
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
        let params: nessa_contract_work::shapes::IssueReadParams = self.params()?;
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
        let params: nessa_contract_work::shapes::IssueReadTextParams = self.params()?;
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
        json(&nessa_contract_work::shapes::IssueReadTextResult {
            bytes: bytes(&text),
            text,
        })
    }

    async fn children(&self) -> Answer {
        let params: nessa_contract_work::shapes::IssueChildrenParams = self.params()?;
        let above = params.cursor.map_or(Ok(0), |cursor| {
            u32::try_from(cursor.number).map_err(|_| Refused::Invalid)
        })?;
        let parent = self.allowed_issue(&params.issue).await?;
        self.project_allowed(&parent.project).await?;
        let page = self
            .service
            .children(self.owner.clone(), parent.project, parent.id, above)
            .await?
            .ok_or(IssueError::NotFound)?;
        let cards: Vec<_> = page.issues.iter().map(wire_card).collect();
        let mut result = nessa_contract_work::shapes::IssueChildrenResult {
            issues: Vec::new(),
            complete: page.complete,
            cursor: None,
        };
        let kept = fit(&result, &cards, |card| Some(card));
        result.complete = page.complete && kept == cards.len();
        result.issues = cards.into_iter().take(kept).collect();
        let last = result.issues.last().map(|card| card.number);
        result.cursor = last
            .filter(|_| !result.complete)
            .map(|number| nessa_contract_work::shapes::IssueChildrenCursor { number });
        json(&result)
    }

    async fn update(&self) -> Answer {
        if ["title", "description", "priority", "labels"]
            .iter()
            .any(|field| self.sent_null(field))
        {
            return Err(Refused::Invalid);
        }
        let clear_parent = self.sent_null("parent");
        let params: nessa_contract_work::shapes::IssueUpdateParams = self.params()?;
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

    async fn parent_id(&self, parent: &str) -> Result<IssueId, Refused> {
        match issue_ref(parent)? {
            IssueRef::Id(id) => Ok(id),
            number => Ok(self.service.issue(self.owner.clone(), number).await?.id),
        }
    }

    async fn set_status(&self) -> Answer {
        let params: nessa_contract_work::shapes::IssueSetStatusParams = self.params()?;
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
        if self.sent_null("startLead") {
            return Err(Refused::Invalid);
        }
        let params: nessa_contract_work::shapes::IssueHandOffParams = self.params()?;
        let named = self.frame.params.get("threadId").is_some();
        let change = match (named, &params.thread_id, &params.start_lead) {
            (true, Some(thread), None) => PersonChange::HandTo(self.thread(thread).await?),
            (true, None, None) => PersonChange::RemoveLead,
            (false, None, Some(start)) => {
                let issue = self.allowed_issue(&params.issue).await?;
                if issue.version != params.version {
                    return Err(Refused::Issue(IssueError::Stale));
                }
                if issue.status.is_closed() {
                    return Err(Refused::Issue(IssueError::Refused(IssueRefusal::Closed)));
                }
                let thread = self.start_lead(&issue.project, start).await?;
                let answer = self
                    .change(
                        &params.issue,
                        params.version,
                        PersonChange::HandTo(thread.clone()),
                    )
                    .await;
                if answer.is_err() {
                    self.abandon(Some(thread)).await;
                }
                return answer;
            }
            _ => return Err(Refused::Invalid),
        };
        self.change(&params.issue, params.version, change).await
    }

    async fn set_helper(&self) -> Answer {
        let params: nessa_contract_work::shapes::IssueSetHelperParams = self.params()?;
        let change = if params.helping {
            PersonChange::AddHelper(self.thread(&params.thread_id).await?)
        } else {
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
        let params: nessa_contract_work::shapes::IssueCommentParams = self.params()?;
        let body = CommentBody::new(&params.body).map_err(|_| Refused::Invalid)?;
        let issue = IssueRef::Id(self.allowed_issue(&params.issue).await?.id);
        let from = match self.access {
            BoardAccess::Owner => CommentFrom::Owner {
                surface: self.session.context().credential_id().as_str().to_owned(),
            },
            BoardAccess::Shared(_) => CommentFrom::Share,
        };
        let entry = self
            .service
            .comment(
                self.owner.clone(),
                self.author.clone(),
                issue,
                body,
                params.intent.map(intent).unwrap_or_default(),
                from,
            )
            .await?;
        json(&nessa_contract_work::shapes::IssueCommentResult {
            entry_id: entry.id.as_str().to_owned(),
            issue_id: entry.issue.as_str().to_owned(),
            at: millis(entry.at),
        })
    }

    async fn link_external(&self) -> Answer {
        let params: nessa_contract_work::shapes::IssueLinkExternalParams = self.params()?;
        let link = external(&params.external)?;
        let change = if params.linked {
            PersonChange::Link(link)
        } else {
            PersonChange::Unlink(link)
        };
        self.change(&params.issue, params.version, change).await
    }
}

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

fn missing_is_refused(access: BoardAccess, app: bool) -> bool {
    access != BoardAccess::Owner || app
}

fn listed_head(board: &IssueCursor, app: bool, shown: impl Iterator<Item = u64>) -> IssueCursor {
    if !app {
        return board.clone();
    }
    IssueCursor {
        incarnation: board.incarnation.clone(),
        change_seq: shown.max().unwrap_or(0),
    }
}

fn external(value: &nessa_contract_work::shapes::IssueExternal) -> Result<ExternalIssue, Refused> {
    ExternalIssue::parse(&value.source, &value.reference).map_err(|_| Refused::Invalid)
}

fn code(refused: &Refused) -> nessa_contract_work::shapes::IssueErrorCode {
    use nessa_contract_work::shapes::IssueErrorCode as Code;
    match refused {
        Refused::Invalid => Code::InvalidRequest,
        Refused::Code(code) => *code,
        Refused::ThreadNotFound => Code::IssueThreadNotFound,
        Refused::ThreadNotStarted => Code::IssueThreadNotStarted,
        Refused::Denied | Refused::Project => Code::IssueNotPermitted,
        Refused::Unavailable => Code::IssuesUnavailable,
        Refused::Issue(error) => error_code(error),
    }
}

pub fn error_code(error: &IssueError) -> nessa_contract_work::shapes::IssueErrorCode {
    use nessa_contract_work::shapes::IssueErrorCode as Code;
    match error {
        IssueError::NotFound => Code::IssueNotFound,
        IssueError::Stale => Code::IssueStale,
        IssueError::NotPermitted { .. } => Code::IssueNotPermitted,
        IssueError::PolicyUnavailable | IssueError::Unavailable => Code::IssuesUnavailable,
        IssueError::SourcedElsewhere => Code::IssueProjectExternal,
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

fn status(value: nessa_contract_work::shapes::IssueStatus) -> Status {
    match value {
        nessa_contract_work::shapes::IssueStatus::Backlog => Status::Backlog,
        nessa_contract_work::shapes::IssueStatus::Todo => Status::Todo,
        nessa_contract_work::shapes::IssueStatus::Working => Status::Working,
        nessa_contract_work::shapes::IssueStatus::Review => Status::Review,
        nessa_contract_work::shapes::IssueStatus::Done => Status::Done,
        nessa_contract_work::shapes::IssueStatus::Canceled => Status::Canceled,
    }
}

pub(super) fn wire_status(value: Status) -> nessa_contract_work::shapes::IssueStatus {
    match value {
        Status::Backlog => nessa_contract_work::shapes::IssueStatus::Backlog,
        Status::Todo => nessa_contract_work::shapes::IssueStatus::Todo,
        Status::Working => nessa_contract_work::shapes::IssueStatus::Working,
        Status::Review => nessa_contract_work::shapes::IssueStatus::Review,
        Status::Done => nessa_contract_work::shapes::IssueStatus::Done,
        Status::Canceled => nessa_contract_work::shapes::IssueStatus::Canceled,
    }
}

fn priority(value: nessa_contract_work::shapes::IssuePriority) -> Priority {
    match value {
        nessa_contract_work::shapes::IssuePriority::None => Priority::None,
        nessa_contract_work::shapes::IssuePriority::Urgent => Priority::Urgent,
        nessa_contract_work::shapes::IssuePriority::High => Priority::High,
        nessa_contract_work::shapes::IssuePriority::Medium => Priority::Medium,
        nessa_contract_work::shapes::IssuePriority::Low => Priority::Low,
    }
}

fn wire_priority(value: Priority) -> nessa_contract_work::shapes::IssuePriority {
    match value {
        Priority::None => nessa_contract_work::shapes::IssuePriority::None,
        Priority::Urgent => nessa_contract_work::shapes::IssuePriority::Urgent,
        Priority::High => nessa_contract_work::shapes::IssuePriority::High,
        Priority::Medium => nessa_contract_work::shapes::IssuePriority::Medium,
        Priority::Low => nessa_contract_work::shapes::IssuePriority::Low,
    }
}

fn intent(value: nessa_contract_work::shapes::IssueIntent) -> Intent {
    match value {
        nessa_contract_work::shapes::IssueIntent::Note => Intent::Note,
        nessa_contract_work::shapes::IssueIntent::Plan => Intent::Plan,
        nessa_contract_work::shapes::IssueIntent::Update => Intent::Update,
        nessa_contract_work::shapes::IssueIntent::Question => Intent::Question,
        nessa_contract_work::shapes::IssueIntent::Review => Intent::Review,
        nessa_contract_work::shapes::IssueIntent::Done => Intent::Done,
    }
}

fn wire_intent(value: Intent) -> nessa_contract_work::shapes::IssueIntent {
    match value {
        Intent::Note => nessa_contract_work::shapes::IssueIntent::Note,
        Intent::Plan => nessa_contract_work::shapes::IssueIntent::Plan,
        Intent::Update => nessa_contract_work::shapes::IssueIntent::Update,
        Intent::Question => nessa_contract_work::shapes::IssueIntent::Question,
        Intent::Review => nessa_contract_work::shapes::IssueIntent::Review,
        Intent::Done => nessa_contract_work::shapes::IssueIntent::Done,
    }
}

fn millis(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn wire_actor(actor: &Actor) -> nessa_contract_work::shapes::IssueActor {
    match actor {
        Actor::Person(person) => nessa_contract_work::shapes::IssueActor {
            kind: "person".to_owned(),
            id: person.as_str().to_owned(),
            person: None,
        },
        Actor::App { app, person } => nessa_contract_work::shapes::IssueActor {
            kind: "app".to_owned(),
            id: app.as_str().to_owned(),
            person: Some(person.as_str().to_owned()),
        },
        Actor::Thread(thread) => nessa_contract_work::shapes::IssueActor {
            kind: "thread".to_owned(),
            id: thread.as_str().to_owned(),
            person: None,
        },
        Actor::Tracker(source) => nessa_contract_work::shapes::IssueActor {
            kind: "tracker".to_owned(),
            id: source.as_str().to_owned(),
            person: None,
        },
    }
}

fn wire_external(link: &ExternalIssue) -> nessa_contract_work::shapes::IssueExternal {
    nessa_contract_work::shapes::IssueExternal {
        source: link.source().as_str().to_owned(),
        reference: link.reference(),
    }
}

fn wire_assignment(assignment: &Assignment) -> nessa_contract_work::shapes::IssueAssignment {
    nessa_contract_work::shapes::IssueAssignment {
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

pub fn wire_issue(issue: &Issue) -> nessa_contract_work::shapes::Issue {
    nessa_contract_work::shapes::Issue {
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
        mirror_of: issue.mirror_of.as_ref().map(wire_external),
        created_by: wire_actor(&issue.created_by),
        created_at: millis(issue.created_at),
        updated_at: millis(issue.updated_at),
        version: issue.version,
        change_seq: issue.change_seq,
        lead: issue.lead.as_ref().map(wire_assignment),
        helpers: issue.helpers.iter().map(wire_assignment).collect(),
        child_count: issue.tally.children,
        done_children: issue.tally.done_children,
        entry_count: issue.tally.entries,
        last_entry_at: millis(issue.tally.last_entry_at),
    }
}

pub fn wire_card(issue: &Issue) -> nessa_contract_work::shapes::IssueCard {
    nessa_contract_work::shapes::IssueCard {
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
        mirror_of: issue.mirror_of.as_ref().map(wire_external),
        created_by: wire_actor(&issue.created_by),
        created_at: millis(issue.created_at),
        updated_at: millis(issue.updated_at),
        version: issue.version,
        change_seq: issue.change_seq,
        lead: issue.lead.as_ref().map(wire_assignment),
        helpers: issue.helpers.iter().map(wire_assignment).collect(),
        child_count: issue.tally.children,
        done_children: issue.tally.done_children,
        helper_count: u64::try_from(issue.helpers.len()).unwrap_or(u64::MAX),
        entry_count: issue.tally.entries,
        last_entry_at: millis(issue.tally.last_entry_at),
    }
}

pub fn wire_cursor(cursor: &IssueCursor) -> nessa_contract_work::shapes::IssueCursor {
    nessa_contract_work::shapes::IssueCursor {
        incarnation: cursor.incarnation.clone(),
        change_seq: cursor.change_seq,
    }
}

pub fn cursor_from(cursor: &nessa_contract_work::shapes::IssueCursor) -> IssueCursor {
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

async fn allowed(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request: &str,
    board: &Owner,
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
    match conversations.channel_use_owner(&caller, &channel).await {
        Ok(None) => Ok(()),
        Ok(Some(owner)) if &owner == board => Ok(()),
        Ok(Some(_)) => Err(Refused::Project),
        Err(ConversationError::Unavailable) => Err(Refused::Unavailable),
        Err(_) => Err(Refused::Project),
    }
}

pub(super) fn requested_owner(
    session: &AuthenticatedSession,
    named: Option<&(String, String)>,
) -> Option<Owner> {
    let context = session.context();
    let subject = match named {
        None if super::socket::is_guest(session) => return None,
        None => OwnerRef::Person(context.principal_id().clone()),
        Some((kind, id)) => match kind.as_str() {
            "person" => OwnerRef::Person(PrincipalId::new(id.clone()).ok()?),
            "group" => OwnerRef::Group(GroupId::new(id.clone()).ok()?),
            _ => return None,
        },
    };
    Some(Owner::new(context.organization_id().clone(), subject))
}

pub(super) fn board_access(
    service: &IssuesService,
    session: &AuthenticatedSession,
    owner: &Owner,
    method: &str,
) -> Result<Option<BoardAccess>, nessa_issues::application::PolicyUnavailable> {
    let context = session.context();
    if !super::socket::is_guest(session)
        && service.admits_board(context.organization_id(), context.principal_id(), owner)?
    {
        return Ok(Some(BoardAccess::Owner));
    }
    Ok(shared_action(method).map(BoardAccess::Shared))
}

async fn on_board(
    state: &ProductRouteState,
    board: &Owner,
    project: &ProjectId,
) -> Result<(), Refused> {
    let channel = ChannelId::new(project.as_str()).map_err(|_| Refused::Project)?;
    let on_board = match state.conversation.service.as_ref() {
        None => channel.is_default(),
        Some(conversations) => match conversations.channel_owner(&channel).await {
            Ok(None) => true,
            Ok(Some(owner)) => &owner == board,
            Err(ConversationError::Unavailable | ConversationError::Storage(_)) => {
                return Err(Refused::Unavailable)
            }
            Err(_) => false,
        },
    };
    if on_board {
        Ok(())
    } else {
        Err(Refused::Project)
    }
}

async fn reached(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request: &str,
    board: &Owner,
    access: BoardAccess,
    project: &ProjectId,
    issue: Option<&IssueId>,
) -> Result<(), Refused> {
    let BoardAccess::Shared(action) = access else {
        return allowed(state, session, request, board, project).await;
    };
    on_board(state, board, project).await?;
    let Some(service) = state.issues.as_ref() else {
        return Err(Refused::Unavailable);
    };
    let context = session.context();
    match service.admits_shared(SharedFacts {
        organization: context.organization_id().clone(),
        principal: context.principal_id().clone(),
        owner: board.clone(),
        project: project.clone(),
        issue: issue.cloned(),
        action,
    }) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Refused::Project),
        Err(_) => Err(Refused::Unavailable),
    }
}

pub(super) async fn project_allowed(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request: &str,
    board: &Owner,
    access: BoardAccess,
    project: &ProjectId,
) -> Result<bool, nessa_contract_work::shapes::IssueErrorCode> {
    match reached(state, session, request, board, access, project, None).await {
        Ok(()) => Ok(true),
        Err(Refused::Project) => Ok(false),
        Err(other) => Err(code(&other)),
    }
}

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

fn shown(text: &str, cut: bool) -> (String, Option<u64>, Option<bool>) {
    if cut && text.len() > PREVIEW_BYTES {
        (preview(text).to_owned(), Some(bytes(text)), Some(true))
    } else {
        (text.to_owned(), None, None)
    }
}

fn wire_opened(values: &OpenedValues, cut: bool) -> nessa_contract_work::shapes::IssueOpenedValues {
    let (description, _, description_cut) = shown(values.description.as_str(), cut);
    nessa_contract_work::shapes::IssueOpenedValues {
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

fn wire_event(event: &IssueEvent, cut: bool) -> nessa_contract_work::shapes::IssueEvent {
    let mut out = nessa_contract_work::shapes::IssueEvent {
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

pub fn wire_entry(entry: &Entry) -> nessa_contract_work::shapes::IssueEntry {
    shaped_entry(entry, false)
}

pub fn entry_preview(entry: &Entry) -> nessa_contract_work::shapes::IssueEntry {
    shaped_entry(entry, true)
}

fn shaped_entry(entry: &Entry, cut: bool) -> nessa_contract_work::shapes::IssueEntry {
    let mut out = nessa_contract_work::shapes::IssueEntry {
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
            out.decision =
                decision
                    .as_ref()
                    .map(|decision| nessa_contract_work::shapes::IssueDecision {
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

pub fn read_page(
    issue: &Issue,
    entries: &[Entry],
    more: bool,
) -> nessa_contract_work::shapes::IssueReadResult {
    let mut page = nessa_contract_work::shapes::IssueReadResult {
        issue: wire_issue(issue),
        entries: Vec::new(),
        more_entries: more,
    };
    let mut size = json_len(&page);
    let mut kept: Vec<nessa_contract_work::shapes::IssueEntry> = Vec::new();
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
