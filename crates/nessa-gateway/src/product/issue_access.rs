use std::time::Duration;

use nessa_agent_ports::agent_execution::commands::{CreationFailure, CreationStorageError};
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{GroupId, Owner, OwnerRef, PrincipalId};
use nessa_contract_work::shapes::IssueErrorCode;
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_gateway_frame::{AdmittedAs, Caller, Standing};
use nessa_issues::application::{IssueError, IssuesService, SharedAction, SharedFacts};
use nessa_issues::domain::{Issue, IssueId, ProjectId, ThreadId};
use nessa_issues_wire::{error_code, issue_ref, Malformed};
use nessa_product_values::Applied;

use nessa_session_view::domain::{ConversationApprovalMode, ConversationId};
use sha2::{Digest, Sha256};

use super::{socket::admit_now, state::ProductRouteState};
use crate::conversation::application::{
    ConversationCaller, ConversationError, ConversationService, RequestedConversation,
};
use crate::conversation::domain::ChannelId;

pub(super) enum Refused {
    Invalid,
    Code(IssueErrorCode),
    ThreadNotFound,
    ThreadNotStarted,
    Denied,
    Project,
    Issue(IssueError),
    Unavailable,
}

impl From<Malformed> for Refused {
    fn from(_: Malformed) -> Self {
        Self::Invalid
    }
}

impl From<IssueError> for Refused {
    fn from(error: IssueError) -> Self {
        Self::Issue(error)
    }
}

pub(super) struct Lead {
    pub(super) id: ConversationId,
    pub(super) caller: ConversationCaller,
    pub(super) requested: RequestedConversation,
}

impl Lead {
    pub(super) fn thread(&self) -> Result<ThreadId, Refused> {
        ThreadId::new(&self.id.to_string()).map_err(|_| Refused::Invalid)
    }
}

pub struct LeadRefused {
    pub code: IssueErrorCode,
    pub may_have_started: bool,
}

impl From<Refused> for LeadRefused {
    fn from(refused: Refused) -> Self {
        Self {
            code: code(&refused),
            may_have_started: false,
        }
    }
}

impl From<LeadRefused> for Refused {
    fn from(refused: LeadRefused) -> Self {
        Self::Code(refused.code)
    }
}

fn is_busy(failure: &CreationFailure<ConversationError>) -> bool {
    matches!(
        failure,
        CreationFailure::Storage(CreationStorageError::Storage(StorageError::Busy))
    )
}

pub(super) fn may_have_started(failure: &CreationFailure<ConversationError>) -> bool {
    match failure {
        CreationFailure::Conflict => false,
        CreationFailure::Storage(_)
        | CreationFailure::TaskFault(_)
        | CreationFailure::Interrupted(_) => true,
        CreationFailure::Target(error) => applied(ChatCommand::Other, error) == Applied::Unknown,
    }
}

pub(super) fn lead_refused(failure: CreationFailure<ConversationError>) -> Refused {
    match failure {
        CreationFailure::Target(ConversationError::PrincipalFenced) => Refused::Project,
        CreationFailure::Target(ConversationError::Unavailable | ConversationError::Storage(_))
        | CreationFailure::Storage(_)
        | CreationFailure::TaskFault(_) => Refused::Unavailable,
        _ => Refused::ThreadNotStarted,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardAccess {
    Owner,
    Shared(SharedAction),
}

pub(super) fn shared_action(method: &str) -> Option<SharedAction> {
    match method {
        "issues.list"
        | "issues.get"
        | "issues.getText"
        | "issues.listChildren"
        | "issues.follow" => Some(SharedAction::Read),
        "issues.addComment" => Some(SharedAction::Comment),
        _ => None,
    }
}

pub(super) fn missing_is_refused(access: BoardAccess, app: bool) -> bool {
    access != BoardAccess::Owner || app
}

pub(super) fn code(refused: &Refused) -> IssueErrorCode {
    use IssueErrorCode as Code;
    match refused {
        Refused::Invalid => Code::InvalidRequest,
        Refused::Code(code) => *code,
        Refused::ThreadNotFound => Code::SessionNotFound,
        Refused::ThreadNotStarted => Code::SessionNotStarted,
        Refused::Denied | Refused::Project => Code::NotAllowed,
        Refused::Unavailable => Code::Unavailable,
        Refused::Issue(error) => error_code(error),
    }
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
            Err(ConversationError::ChannelNotFound) => false,
            Err(_) => return Err(Refused::Unavailable),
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
) -> Result<bool, IssueErrorCode> {
    match reached(state, session, request, board, access, project, None).await {
        Ok(()) => Ok(true),
        Err(Refused::Project) => Ok(false),
        Err(other) => Err(code(&other)),
    }
}

pub(super) struct Asking<'a> {
    pub(super) state: &'a ProductRouteState,
    pub(super) session: &'a AuthenticatedSession,
    pub(super) service: &'a IssuesService,
    pub(super) owner: Owner,
    pub(super) access: BoardAccess,
    pub(super) app: Option<Standing>,
    pub(super) method: &'static str,
    pub(super) request: &'a str,
}

pub(super) struct Threads<'a> {
    pub(super) state: &'a ProductRouteState,
    pub(super) session: &'a AuthenticatedSession,
    pub(super) app: bool,
    pub(super) request: &'a str,
}

const NO_PROJECT: &str = "";
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(200);
const ASK_AGAIN_TIMES: u32 = 100;

fn lead_id(issue: &IssueId) -> uuid::Uuid {
    let digest = Sha256::digest(format!("nessa.issue.lead\0{issue}"));
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&digest[..16]);
    uuid::Builder::from_random_bytes(bytes).into_uuid()
}

impl Threads<'_> {
    pub(super) async fn thread(&self, id: &str) -> Result<ThreadId, Refused> {
        let conversations = self
            .state
            .conversation
            .service
            .as_ref()
            .ok_or(Refused::Unavailable)?;
        let conversation =
            super::conversation::conversation_id(id).map_err(|_| Refused::ThreadNotFound)?;
        let caller = super::conversation::caller(self.session, self.request.to_owned());
        match conversations.admits_viewer(&conversation, &caller).await {
            Ok(()) => ThreadId::new(&conversation.to_string()).map_err(|_| Refused::Invalid),
            Err(
                ConversationError::Unavailable
                | ConversationError::Metadata
                | ConversationError::Storage(_),
            ) => Err(Refused::Unavailable),
            Err(_) => Err(Refused::ThreadNotFound),
        }
    }

    pub(super) async fn start_lead(
        &self,
        project: &ProjectId,
        start: &nessa_contract_work::shapes::IssueStartLead,
        issue: Option<&IssueId>,
    ) -> Result<ThreadId, LeadRefused> {
        let conversations = self
            .state
            .conversation
            .service
            .as_ref()
            .ok_or(Refused::Unavailable)?;
        let store = conversations.commands().ok_or(Refused::Unavailable)?;
        let mut again = if issue.is_some() { ASK_AGAIN_TIMES } else { 0 };
        let (thread, made) = loop {
            let lead = self.lead(project, start, issue).await?;
            let thread = lead.thread()?;
            let made = conversations
                .create_command(store.clone(), lead.id, lead.caller, lead.requested)
                .await;
            if again == 0 || !matches!(&made, Err(failure) if is_busy(failure)) {
                break (thread, made);
            }
            again -= 1;
            crate::timer::clock::sleep(ASK_AGAIN_AFTER).await;
        };
        let failure = match made {
            Ok(_) if issue.is_none() || self.is_there(&thread).await? => return Ok(thread),
            Ok(_) => return Err(Refused::ThreadNotStarted.into()),
            Err(CreationFailure::Conflict) if issue.is_some() => {
                return Err(Refused::Code(IssueErrorCode::RequestReused).into())
            }
            Err(failure) => failure,
        };
        tracing::warn!(
            conversation = thread.as_str(),
            ?failure,
            "a lead chat did not start"
        );
        let broke_off = matches!(failure, CreationFailure::Interrupted(_));
        let mut may_have_started = may_have_started(&failure);
        if broke_off || may_have_started && issue.is_none() {
            self.abandon(thread.clone()).await;
        }
        if broke_off {
            may_have_started = self.is_there(&thread).await?;
        }
        Err(LeadRefused {
            code: code(&lead_refused(failure)),
            may_have_started,
        })
    }

    async fn is_there(&self, thread: &ThreadId) -> Result<bool, LeadRefused> {
        match self.thread(thread.as_str()).await {
            Ok(_) => Ok(true),
            Err(Refused::ThreadNotFound) => Ok(false),
            Err(_) => Err(LeadRefused {
                code: IssueErrorCode::Unavailable,
                may_have_started: true,
            }),
        }
    }

    pub(super) async fn lead(
        &self,
        project: &ProjectId,
        start: &nessa_contract_work::shapes::IssueStartLead,
        issue: Option<&IssueId>,
    ) -> Result<Lead, Refused> {
        let conversations = self
            .state
            .conversation
            .service
            .as_ref()
            .ok_or(Refused::Unavailable)?;
        if !self.app {
            admit_now(
                self.state,
                self.session,
                nessa_contract_sessions::methods::names::SESSIONS_CREATE,
            )
            .await
            .map_err(|_| Refused::Project)?;
        }
        let channel = (project.as_str() != ChannelId::DEFAULT)
            .then(|| ChannelId::new(project.as_str()))
            .transpose()
            .map_err(|_| Refused::Invalid)?;
        let id = ConversationId::new(&issue.map_or_else(uuid::Uuid::new_v4, lead_id).to_string())
            .map_err(|_| Refused::Unavailable)?;
        let caller = self.lead_caller("start", &id);
        let default_mode = conversations
            .creation_default_mode(&caller, channel.as_ref())
            .await
            .map_err(|_| Refused::Unavailable)?;
        let approval_mode = self.app.then_some(ConversationApprovalMode::Auto);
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
                begun_by: None,
                fork: false,
                effort: None,
            },
        })
    }

    fn lead_caller(&self, step: &str, thread: &ConversationId) -> ConversationCaller {
        super::conversation::caller(self.session, format!("issue-lead-{step}-{thread}"))
    }

    pub(super) async fn abandon(&self, thread: ThreadId) -> bool {
        if self.app {
            return false;
        }
        let (Some(conversations), Ok(id)) = (
            self.state.conversation.service.as_ref(),
            ConversationId::new(thread.as_str()),
        ) else {
            return false;
        };
        let caller = self.lead_caller("delete", &id);
        let deleted = conversations
            .delete_with(id, caller, ChatArtifacts::Delete)
            .await;
        if deleted.is_err() {
            tracing::warn!(
                thread = thread.as_str(),
                "a thread started for an issue that was refused could not be deleted"
            );
        }
        deleted.is_ok()
    }
}

impl Asking<'_> {
    async fn app_reaches(&self, project: &str) -> Result<(), Refused> {
        let Some(app) = &self.app else {
            return Ok(());
        };
        match app.may_reach(self.method, project).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(Refused::Denied),
            Err(AccessError::Unavailable) => Err(Refused::Unavailable),
            Err(_) => Err(Refused::Project),
        }
    }

    pub(super) async fn project_allowed(&self, project: &ProjectId) -> Result<(), Refused> {
        if self.app.is_some() {
            self.app_reaches(project.as_str()).await?;
            return on_board(self.state, &self.owner, project).await;
        }
        reached(
            self.state,
            self.session,
            self.request,
            &self.owner,
            self.access,
            project,
            None,
        )
        .await
    }

    pub(super) async fn allowed_issue(&self, issue: &str) -> Result<Issue, Refused> {
        let found = match self
            .service
            .issue(self.owner.clone(), issue_ref(issue)?)
            .await
        {
            Err(IssueError::NotFound) if missing_is_refused(self.access, self.app.is_some()) => {
                self.app_reaches(NO_PROJECT).await?;
                return Err(Refused::Project);
            }
            found => found?,
        };
        if self.app.is_some() {
            self.app_reaches(found.project.as_str()).await?;
            on_board(self.state, &self.owner, &found.project).await?;
            return Ok(found);
        }
        reached(
            self.state,
            self.session,
            self.request,
            &self.owner,
            self.access,
            &found.project,
            Some(&found.id),
        )
        .await?;
        Ok(found)
    }
}

pub(super) async fn hold(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    owner: &Owner,
    method: &str,
) -> Result<Option<Box<dyn Send>>, IssueErrorCode> {
    let reads = matches!(
        method,
        "issues.list"
            | "issues.get"
            | "issues.getText"
            | "issues.listChildren"
            | "issues.getGithub"
            | "issues.openSlot"
    );
    if reads {
        return Ok(None);
    }
    if shared_action(method).is_some() {
        let moves = method == "issues.addComment";
        return match state.shared_hold(session, moves).await {
            Ok(held) => Ok(Some(held)),
            Err(AccessError::InvalidCredential) => Err(IssueErrorCode::NotAllowed),
            Err(_) => Err(IssueErrorCode::Unavailable),
        };
    }
    state
        .group_hold(session.context().credential_id(), owner)
        .await
        .map(|hold| hold.map(|hold| Box::new(hold) as Box<dyn Send>))
        .map_err(|_| IssueErrorCode::Unavailable)
}

#[derive(Clone, Debug)]
pub struct IssueBoard {
    pub owner: Owner,
    pub shared: bool,
}

pub struct IssueAccess(ProductRouteState);

type Told<T> = Result<T, IssueErrorCode>;

fn conversations(state: &ProductRouteState) -> Told<&ConversationService> {
    let service = state.conversation.service.as_deref();
    service.ok_or(IssueErrorCode::Unavailable)
}

pub(super) async fn plugins_owner(
    state: &ProductRouteState,
    own_project: Option<&str>,
) -> Told<Owner> {
    let own = own_project.and_then(|project| ChannelId::new(project).ok());
    let own = own.ok_or(IssueErrorCode::NotAllowed)?;
    match conversations(state)?.channel_owner(&own).await {
        Ok(Some(owner)) => Ok(owner),
        Ok(None) | Err(ConversationError::ChannelNotFound) => Err(IssueErrorCode::NotAllowed),
        Err(_) => Err(IssueErrorCode::Unavailable),
    }
}

pub(super) async fn plugin_reads(
    state: &ProductRouteState,
    board: &Owner,
    project: &ProjectId,
) -> Told<()> {
    on_board(state, board, project).await.map_err(told)
}

fn told(refused: Refused) -> IssueErrorCode {
    code(&refused)
}

fn is_plugin(caller: &Caller) -> bool {
    matches!(caller.admitted_as(), AdmittedAs::App { .. })
}

impl IssueAccess {
    pub fn over(state: ProductRouteState) -> Self {
        Self(state)
    }

    pub(super) fn asking<'a>(
        &'a self,
        method: &'static str,
        caller: &'a Caller,
        board: &IssueBoard,
    ) -> Told<Asking<'a>> {
        let access = if board.shared {
            let action = shared_action(method).ok_or(IssueErrorCode::NotAllowed)?;
            BoardAccess::Shared(action)
        } else {
            BoardAccess::Owner
        };
        Ok(Asking {
            state: &self.0,
            session: caller.session(),
            service: self.service()?,
            owner: board.owner.clone(),
            access,
            app: is_plugin(caller).then(|| caller.standing()),
            method,
            request: caller.frame(),
        })
    }

    fn service(&self) -> Told<&IssuesService> {
        self.0.issues.as_deref().ok_or(IssueErrorCode::Unavailable)
    }

    pub async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        named: Option<&nessa_product_values::shapes::WorkOwner>,
    ) -> Told<(IssueBoard, Box<dyn Send>)> {
        let service = self.service()?;
        if let AdmittedAs::App { project, .. } = caller.admitted_as() {
            return self
                .open_plugins_own(method, caller, project.as_deref())
                .await;
        }
        let named = named.map(|owner| (owner.kind.clone(), owner.id.clone()));
        let owner = requested_owner(caller.session(), named.as_ref())
            .ok_or(IssueErrorCode::InvalidRequest)?;
        let held = hold(&self.0, caller.session(), &owner, method).await?;
        let shared = match board_access(service, caller.session(), &owner, method) {
            Ok(Some(access)) => access != BoardAccess::Owner,
            Ok(None) => return Err(IssueErrorCode::NotAllowed),
            Err(_) => return Err(IssueErrorCode::Unavailable),
        };
        Ok((IssueBoard { owner, shared }, Box::new(held)))
    }

    async fn open_plugins_own(
        &self,
        method: &'static str,
        caller: &Caller,
        project: Option<&str>,
    ) -> Told<(IssueBoard, Box<dyn Send>)> {
        let board = IssueBoard {
            owner: plugins_owner(&self.0, project).await?,
            shared: false,
        };
        let held = if shared_action(method) == Some(SharedAction::Read) {
            self.unstopped(caller).await?
        } else {
            Box::new(())
        };
        Ok((board, held))
    }

    pub async fn unstopped(&self, caller: &Caller) -> Told<Box<dyn Send>> {
        if !is_plugin(caller) {
            return Ok(Box::new(()));
        }
        let gate = super::conversation::caller(caller.session(), caller.frame().to_owned());
        match conversations(&self.0)?.unfenced(&gate).await {
            Ok(unfenced) => Ok(Box::new(unfenced)),
            Err(_) => Err(IssueErrorCode::NotAllowed),
        }
    }

    pub async fn issue(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &IssueBoard,
        named: &str,
    ) -> Told<Issue> {
        let asking = self.asking(method, caller, board)?;
        asking.allowed_issue(named).await.map_err(told)
    }

    pub async fn project(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &IssueBoard,
        project: &ProjectId,
    ) -> Told<()> {
        let asking = self.asking(method, caller, board)?;
        asking.project_allowed(project).await.map_err(told)
    }

    fn threads<'a>(&'a self, caller: &'a Caller) -> Threads<'a> {
        Threads {
            state: &self.0,
            session: caller.session(),
            app: is_plugin(caller),
            request: caller.frame(),
        }
    }

    pub async fn thread(&self, caller: &Caller, named: &str) -> Told<ThreadId> {
        let thread = self.threads(caller).thread(named).await.map_err(told)?;
        if is_plugin(caller) {
            self.may_send(caller, &thread).await?;
        }
        Ok(thread)
    }

    async fn may_send(&self, caller: &Caller, thread: &ThreadId) -> Told<()> {
        let id = ConversationId::new(thread.as_str()).map_err(|_| IssueErrorCode::NotAllowed)?;
        let sender = super::conversation::caller(caller.session(), caller.frame().to_owned());
        match conversations(&self.0)?.may_submit(&id, &sender).await {
            Ok(()) => Ok(()),
            Err(
                ConversationError::Unavailable
                | ConversationError::Metadata
                | ConversationError::Storage(_),
            ) => Err(IssueErrorCode::Unavailable),
            Err(_) => Err(IssueErrorCode::NotAllowed),
        }
    }

    pub async fn start_lead(
        &self,
        caller: &Caller,
        project: &ProjectId,
        start: &nessa_contract_work::shapes::IssueStartLead,
        issue: Option<&IssueId>,
    ) -> Result<ThreadId, LeadRefused> {
        let here = Self(self.0.on(caller));
        here.threads(caller).start_lead(project, start, issue).await
    }

    pub async fn abandon(&self, caller: &Caller, started: ThreadId) -> bool {
        self.threads(caller).abandon(started).await
    }

    pub async fn may_use_github(&self, caller: &Caller) -> bool {
        self.0.accounts.github.is_some()
            && admit_now(
                &self.0.on(caller),
                caller.session(),
                nessa_contract_work::methods::names::GITHUB_GET_STATUS,
            )
            .await
            .is_ok()
    }

    pub fn requested_owner(
        &self,
        session: &AuthenticatedSession,
        named: Option<&(String, String)>,
    ) -> Option<Owner> {
        requested_owner(session, named)
    }

    pub fn board_access(
        &self,
        service: &IssuesService,
        session: &AuthenticatedSession,
        owner: &Owner,
        method: &str,
    ) -> Result<Option<BoardAccess>, nessa_issues::application::PolicyUnavailable> {
        board_access(service, session, owner, method)
    }

    pub async fn plugin_reads(&self, owner: &Owner, project: &ProjectId) -> Told<()> {
        plugin_reads(&self.0, owner, project).await
    }

    pub async fn project_allowed(
        &self,
        session: &AuthenticatedSession,
        follow_id: &str,
        owner: &Owner,
        access: BoardAccess,
        project: &ProjectId,
    ) -> Told<bool> {
        project_allowed(&self.0, session, follow_id, owner, access, project).await
    }

    pub async fn available_provider(
        &self,
        session: &AuthenticatedSession,
        follow_id: &str,
        project: &ProjectId,
        view: &nessa_issues::application::SourceView,
    ) -> Told<Option<String>> {
        super::provider_probe::available(&self.0, session, follow_id, project, view)
            .await
            .map_err(|_| IssueErrorCode::Unavailable)
    }

    pub async fn admit_method(
        &self,
        session: &AuthenticatedSession,
        method: &str,
    ) -> Told<bool> {
        use nessa_product_values::{ErrorCode, SharedRefusal};
        match admit_now(&self.0, session, method).await {
            Ok(_) => Ok(true),
            Err(code) if code == SharedRefusal::NotAllowed.code() => Ok(false),
            Err(_) => Err(IssueErrorCode::Unavailable),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/product/issue_access.rs"]
pub(super) mod tests;
