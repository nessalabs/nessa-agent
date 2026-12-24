mod changes;
mod linked;
mod reads;
mod refusals;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_auth::domain::Owner;
use nessa_contract_work::methods::{
    IssueChildren, IssueComment, IssueHandOff, IssueLinkExternal, IssueReadGithub, IssueReadText,
    IssueSetHelper, IssueSetStatus, IssueUpdate,
};
use nessa_contract_work::shapes::{IssueErrorCode, IssueStartLead};
use nessa_gateway_frame::{AdmittedAs, Caller, Refused, Routes};
use nessa_issues::application::IssuesService;
use nessa_issues::domain::{Issue, ProjectId, ThreadId};
use nessa_product_values::shapes::WorkOwner;

use self::refusals::{refused, Told};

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
    ) -> Result<ThreadId, LeadRefused>;

    async fn abandon(&self, caller: &Caller, started: ThreadId);

    async fn may_use_github(&self, caller: &Caller) -> bool;
}

pub struct IssuesArea {
    pub door: Arc<dyn IssueDoor>,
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
            .on::<IssueReadText, _>(&area)
            .on::<IssueChildren, _>(&area)
            .on::<IssueReadGithub, _>(&area)
            .on::<IssueUpdate, _>(&area)
            .on::<IssueSetStatus, _>(&area)
            .on::<IssueHandOff, _>(&area)
            .on::<IssueSetHelper, _>(&area)
            .on::<IssueComment, _>(&area)
            .on::<IssueLinkExternal, _>(&area)
    }

    async fn open<'a, E: Told>(
        &'a self,
        method: &'static str,
        caller: &'a Caller,
        owner: Option<&WorkOwner>,
    ) -> Result<(Opened<'a>, Held), Refused<E>> {
        match caller.admitted_as() {
            AdmittedAs::Owner | AdmittedAs::Grant { .. } | AdmittedAs::Share { .. } => {}
            AdmittedAs::App { .. } | AdmittedAs::Visitor { .. } => {
                return Err(refused(IssueErrorCode::IssueNotPermitted))
            }
        }
        let issues = self
            .issues
            .as_deref()
            .ok_or_else(|| refused(IssueErrorCode::IssuesUnavailable))?;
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
}
