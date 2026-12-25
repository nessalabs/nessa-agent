mod changes;
mod leads;
mod linked;
mod listing;
mod naming;
mod opening;
mod reads;
mod refusals;
mod sources;
mod trackers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_auth::domain::Owner;
use nessa_contract_work::methods::{
    IssueProvidersCheck, IssueProvidersCloseIssue, IssuesAddComment, IssuesCallSlot,
    IssuesCloseSlot, IssuesCreate, IssuesGet, IssuesGetGithub, IssuesGetSource, IssuesGetText,
    IssuesList, IssuesListChildren, IssuesOpenSlot, IssuesSetExternalLink, IssuesSetHelper,
    IssuesSetLead, IssuesSetSource, IssuesSetStatus, IssuesSyncSource, IssuesUpdate,
};
use nessa_contract_work::shapes::{IssueErrorCode, IssueStartLead};
use nessa_gateway_frame::{AdmittedAs, Caller, Refused, Routes};
use nessa_issues::application::IssuesService;
use nessa_issues::domain::{Issue, IssueId, ProjectId, ThreadId};
use nessa_product_values::shapes::WorkOwner;
use nessa_product_values::SharedRefusal;

use self::refusals::{refused, Told};
pub use self::trackers::{Selected, Standstill, Trackers};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    pub owner: Owner,
    pub shared: bool,
}

pub type Held = Box<dyn Send>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeadRefused {
    pub code: IssueErrorCode,
    pub may_have_started: bool,
}

#[async_trait]
pub trait IssueDoor: Send + Sync {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        owner: Option<&WorkOwner>,
    ) -> Result<(Board, Held), IssueErrorCode>;

    async fn issue(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &Board,
        issue: &str,
    ) -> Result<Issue, IssueErrorCode>;

    async fn project(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &Board,
        project: &ProjectId,
    ) -> Result<(), IssueErrorCode>;

    async fn thread(&self, caller: &Caller, thread: &str) -> Result<ThreadId, IssueErrorCode>;

    async fn start_lead(
        &self,
        caller: &Caller,
        project: &ProjectId,
        start: &IssueStartLead,
        issue: Option<&IssueId>,
    ) -> Result<ThreadId, LeadRefused>;

    async fn abandon(&self, caller: &Caller, started: ThreadId) -> bool;

    async fn unstopped(&self, caller: &Caller) -> Result<Held, IssueErrorCode>;

    async fn may_use_github(&self, caller: &Caller) -> bool;
}

pub struct IssuesArea {
    pub door: Arc<dyn IssueDoor>,
    pub trackers: Arc<dyn Trackers>,
    pub issues: Option<Arc<IssuesService>>,
    pub moves: OwnerMoves,
}

struct Opened<'a> {
    door: &'a dyn IssueDoor,
    issues: &'a IssuesService,
    caller: &'a Caller,
    method: &'static str,
    board: Board,
}

impl IssuesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<IssuesCreate, _>(&area)
            .on::<IssuesList, _>(&area)
            .on::<IssuesGet, _>(&area)
            .on::<IssuesGetText, _>(&area)
            .on::<IssuesListChildren, _>(&area)
            .on::<IssuesGetGithub, _>(&area)
            .on::<IssuesUpdate, _>(&area)
            .on::<IssuesSetStatus, _>(&area)
            .on::<IssuesSetLead, _>(&area)
            .on::<IssuesSetHelper, _>(&area)
            .on::<IssuesAddComment, _>(&area)
            .on::<IssuesSetExternalLink, _>(&area)
            .on::<IssuesGetSource, _>(&area)
            .on::<IssuesSetSource, _>(&area)
            .on::<IssuesSyncSource, _>(&area)
            .on::<IssuesOpenSlot, _>(&area)
            .on::<IssuesCallSlot, _>(&area)
            .on::<IssuesCloseSlot, _>(&area)
            .on::<IssueProvidersCheck, _>(&area)
            .on::<IssueProvidersCloseIssue, _>(&area)
    }

    async fn open<'a, E: Told>(
        &'a self,
        method: &'static str,
        caller: &'a Caller,
        owner: Option<&WorkOwner>,
    ) -> Result<(Opened<'a>, Held), Refused<E>> {
        match caller.admitted_as() {
            AdmittedAs::Owner | AdmittedAs::Grant { .. } | AdmittedAs::Share { .. } => {
                self.open_board(method, caller, owner).await
            }
            AdmittedAs::App { .. } | AdmittedAs::Visitor { .. } => {
                Err(refused(IssueErrorCode::NotAllowed))
            }
        }
    }

    async fn open_to_apps<'a, E: Told>(
        &'a self,
        method: &'static str,
        caller: &'a Caller,
        owner: Option<&WorkOwner>,
    ) -> Result<(Opened<'a>, Held), Refused<E>> {
        match caller.admitted_as() {
            AdmittedAs::App {
                project: Some(_), ..
            } => self.open_board(method, caller, owner).await,
            AdmittedAs::App { project: None, .. } => {
                Err(Refused::Shared(SharedRefusal::NotAllowed))
            }
            _ => self.open(method, caller, owner).await,
        }
    }

    async fn open_board<'a, E: Told>(
        &'a self,
        method: &'static str,
        caller: &'a Caller,
        owner: Option<&WorkOwner>,
    ) -> Result<(Opened<'a>, Held), Refused<E>> {
        let issues = self
            .issues
            .as_deref()
            .ok_or_else(|| refused(IssueErrorCode::Unavailable))?;
        let (board, held) = self
            .door
            .open(method, caller, owner)
            .await
            .map_err(refused)?;
        let opened = Opened {
            door: self.door.as_ref(),
            issues,
            caller,
            method,
            board,
        };
        Ok((opened, held))
    }
}

impl Opened<'_> {
    async fn issue<E: Told>(&self, named: &str) -> Result<Issue, Refused<E>> {
        self.door
            .issue(self.method, self.caller, &self.board, named)
            .await
            .map_err(refused)
    }

    pub(super) async fn project(&self, project: &ProjectId) -> Result<(), IssueErrorCode> {
        self.door
            .project(self.method, self.caller, &self.board, project)
            .await
    }
}
