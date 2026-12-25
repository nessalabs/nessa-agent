use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_work::methods::names;
use nessa_contract_work::shapes::{
    IssueErrorCode, IssueProvidersCheckParams, IssueProvidersCloseIssueParams, IssueSlotName,
    IssueStartLead, IssueSyncStatus, IssuesCallSlotParams, IssuesCallSlotResult,
    IssuesOpenSlotResult, IssuesSyncSourceParams, ProviderCloseOutcome,
};
use nessa_gateway_work::artifacts::{AskedRange, FilesArea, HeldBy, HeldFiles, NoRange};
use nessa_gateway_work::issues::{
    Board, Held, IssueDoor, IssuesArea, LeadRefused as NoLead, Selected, Standstill, Trackers,
};
use nessa_issues::application::SourceView;
use nessa_issues_wire::{ProbeRefused, TrackerRefused};
use nessa_product_values::shapes::WorkOwner;

use super::*;
use crate::product::{FileAccess, TrackerAccess};

struct Door(IssueAccess);

fn at(board: &Board) -> IssueBoard {
    IssueBoard {
        owner: board.owner.clone(),
        shared: board.shared,
    }
}

#[async_trait]
impl IssueDoor for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        owner: Option<&WorkOwner>,
    ) -> Result<(Board, Held), IssueErrorCode> {
        let (IssueBoard { owner, shared }, held) = self.0.open(method, caller, owner).await?;
        Ok((Board { owner, shared }, held))
    }

    async fn issue(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &Board,
        issue: &str,
    ) -> Result<Issue, IssueErrorCode> {
        self.0.issue(method, caller, &at(board), issue).await
    }

    async fn project(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &Board,
        project: &ProjectId,
    ) -> Result<(), IssueErrorCode> {
        self.0.project(method, caller, &at(board), project).await
    }

    async fn thread(&self, caller: &Caller, thread: &str) -> Result<ThreadId, IssueErrorCode> {
        self.0.thread(caller, thread).await
    }

    async fn start_lead(
        &self,
        caller: &Caller,
        project: &ProjectId,
        start: &IssueStartLead,
        issue: Option<&IssueId>,
    ) -> Result<ThreadId, NoLead> {
        let started = self.0.start_lead(caller, project, start, issue).await;
        started.map_err(|refused| NoLead {
            code: refused.code,
            may_have_started: refused.may_have_started,
        })
    }

    async fn abandon(&self, caller: &Caller, started: ThreadId) -> bool {
        self.0.abandon(caller, started).await
    }

    async fn unstopped(&self, caller: &Caller) -> Result<Held, IssueErrorCode> {
        self.0.unstopped(caller).await
    }

    async fn may_use_github(&self, caller: &Caller) -> bool {
        self.0.may_use_github(caller).await
    }
}

struct ToTrackers(TrackerAccess);

#[async_trait]
impl Trackers for ToTrackers {
    async fn on_offer(
        &self,
        caller: &Caller,
        project: &ProjectId,
        view: &SourceView,
    ) -> Option<String> {
        self.0.on_offer(caller, project, view).await
    }

    async fn select(
        &self,
        caller: &Caller,
        project: &str,
        provider: &str,
        version: u64,
    ) -> Result<Selected, TrackerRefused> {
        let selected = self.0.select(caller, project, provider, version).await?;
        Ok(Selected {
            project: selected.project,
            registration: selected.registration,
            standstill: Standstill {
                access: Box::new(selected.access),
                steady: selected.steady,
            },
        })
    }

    async fn release(
        &self,
        caller: &Caller,
        project: &ProjectId,
        version: u64,
    ) -> Result<Standstill, TrackerRefused> {
        let (access, steady) = self.0.release(caller, project, version).await?;
        Ok(Standstill {
            access: Box::new(access),
            steady,
        })
    }

    async fn sync(
        &self,
        caller: &Caller,
        params: &IssuesSyncSourceParams,
    ) -> Result<IssueSyncStatus, TrackerRefused> {
        self.0.sync(caller, params).await
    }

    async fn open_page(
        &self,
        caller: &Caller,
        board: &Board,
        issue: &Issue,
        slot: IssueSlotName,
    ) -> Result<IssuesOpenSlotResult, TrackerRefused> {
        let method = names::ISSUES_OPEN_SLOT;
        self.0
            .open_page(method, caller, &at(board), issue, slot)
            .await
    }

    async fn call_page(
        &self,
        caller: &Caller,
        board: &Board,
        params: IssuesCallSlotParams,
    ) -> Result<IssuesCallSlotResult, TrackerRefused> {
        let method = names::ISSUES_CALL_SLOT;
        self.0.call_page(method, caller, &at(board), params).await
    }

    fn end_page(&self, caller: &Caller, page: &str) {
        self.0.end_page(caller, page);
    }

    async fn probe(
        &self,
        caller: &Caller,
        params: IssueProvidersCheckParams,
    ) -> Result<(), ProbeRefused> {
        self.0.probe(caller, params).await
    }

    async fn close_issue(
        &self,
        caller: &Caller,
        params: IssueProvidersCloseIssueParams,
    ) -> Result<ProviderCloseOutcome, TrackerRefused> {
        self.0.close_issue(caller, params).await
    }
}

struct Files(FileAccess);

#[async_trait]
impl HeldFiles for Files {
    async fn range(&self, caller: &Caller, asked: AskedRange) -> Result<Vec<u8>, NoRange> {
        let (file, offset, most) = (&asked.file, asked.offset, asked.max_bytes);
        let read = match asked.held_by {
            HeldBy::Chat(chat) => self.0.of_a_chat(caller, &chat, file, offset, most).await,
            HeldBy::Artifact(id) => self.0.of_an_artifact(caller, id, file, offset, most).await,
        };
        read.map_err(NoRange::told)
    }
}

pub(crate) fn issues_area(state: &ProductRouteState) -> IssuesArea {
    IssuesArea {
        door: Arc::new(Door(IssueAccess::over(state.clone()))),
        trackers: Arc::new(ToTrackers(TrackerAccess::over(state.clone()))),
        issues: state.issues.clone(),
        moves: state.owner_moves(),
    }
}

pub(crate) fn with_work_areas(state: ProductRouteState) -> ProductRouteState {
    if !state.methods_not_set_up().contains(&"issues.update") {
        return state;
    }
    let files = FilesArea {
        files: Arc::new(Files(FileAccess::over(state.clone()))),
    };
    let routes = issues_area(&state).routes().join(files.routes());
    state.with_areas(routes)
}

#[test]
fn a_refusal_of_a_thread_or_the_params_has_its_own_code() {
    for (refused, expected) in [
        (Refused::ThreadNotFound, "session_not_found"),
        (Refused::ThreadNotStarted, "session_not_started"),
        (Refused::Issue(IssueError::NotFound), "issue_not_found"),
        (Refused::Invalid, "invalid_request"),
    ] {
        assert_eq!(code(&refused).as_str(), expected);
    }
}

#[test]
fn a_share_reaches_only_the_issue_methods_that_read_or_comment() {
    use crate::product::method_list::ProductMethod;
    use nessa_issues::application::SharedAction;
    let shared: Vec<(&str, SharedAction)> = ProductMethod::ALL
        .iter()
        .map(|method| method.as_str())
        .filter(|method| method.starts_with("issues."))
        .filter_map(|method| shared_action(method).map(|action| (method, action)))
        .collect();
    assert_eq!(
        shared,
        vec![
            ("issues.list", SharedAction::Read),
            ("issues.get", SharedAction::Read),
            ("issues.getText", SharedAction::Read),
            ("issues.addComment", SharedAction::Comment),
            ("issues.follow", SharedAction::Read),
            ("issues.listChildren", SharedAction::Read),
        ]
    );
}

#[test]
fn a_guest_calls_exactly_the_issue_methods_a_share_reaches() {
    use crate::product::method_list::ProductMethod;
    for method in ProductMethod::ALL
        .iter()
        .filter(|method| method.as_str().starts_with("issues."))
    {
        let reached = shared_action(method.as_str()).is_some();
        assert_eq!(method.guest(), reached, "{}", method.as_str());
    }
}

#[test]
fn a_guest_calls_only_the_methods_listed_here() {
    use crate::product::method_list::ProductMethod;
    let listed = [
        "artifacts.addComment",
        "artifacts.addReply",
        "artifacts.follow",
        "artifacts.get",
        "artifacts.listComments",
        "artifacts.listReplies",
        "artifacts.listVersions",
        "artifacts.read",
        "artifacts.resolveComment",
        "follows.stop",
        "guests.refresh",
        "issues.addComment",
        "issues.follow",
        "issues.get",
        "issues.getText",
        "issues.list",
        "issues.listChildren",
        "questions.answer",
        "questions.read",
        "reviews.answer",
        "reviews.read",
        "sessions.addNote",
        "sessions.follow",
        "sessions.followView",
        "sessions.get",
        "sessions.getActiveTurn",
        "sessions.getEarlier",
        "sessions.getNote",
        "sessions.getReceipt",
        "sessions.listAll",
        "sessions.listDecisions",
        "sessions.send",
        "sessions.steer",
        "shares.listReceived",
        "shares.listSessions",
        "turns.stop",
    ];
    let guest: Vec<&str> = ProductMethod::ALL
        .iter()
        .filter(|method| method.guest())
        .map(|method| method.as_str())
        .collect();
    let mut sorted = guest.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, listed);
}

#[test]
fn spec_plugin_009_an_app_is_not_told_that_a_task_is_missing() {
    assert!(missing_is_refused(BoardAccess::Owner, true));
    assert!(!missing_is_refused(BoardAccess::Owner, false));
}

#[test]
fn a_lead_may_have_started_unless_the_refusal_comes_before_the_chat_is_saved() {
    use nessa_agent_ports::agent_execution::commands::{CreationStorageError, CreationTaskFault};
    for (failure, may) in [
        (CreationFailure::Conflict, false),
        (CreationFailure::Target(ConversationError::Capacity), false),
        (CreationFailure::Target(ConversationError::Audit), true),
        (
            CreationFailure::Target(ConversationError::Unavailable),
            true,
        ),
        (
            CreationFailure::Storage(CreationStorageError::UnsupportedObservation),
            true,
        ),
        (
            CreationFailure::TaskFault(CreationTaskFault::Panicked),
            true,
        ),
    ] {
        assert_eq!(may_have_started(&failure), may, "{failure:?}");
    }
}
