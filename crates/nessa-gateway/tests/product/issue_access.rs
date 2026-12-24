use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_work::shapes::{IssueErrorCode, IssueStartLead};
use nessa_gateway_work::issues::{Board, Held, IssueDoor, IssuesArea, LeadRefused as NoLead};
use nessa_product_values::shapes::WorkOwner;

use super::*;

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
    ) -> Result<ThreadId, NoLead> {
        let started = self.0.start_lead(caller, project, start).await;
        started.map_err(|refused| NoLead {
            code: refused.code,
            may_have_started: refused.may_have_started,
        })
    }

    async fn abandon(&self, caller: &Caller, started: ThreadId) {
        self.0.abandon(caller, started).await;
    }

    async fn may_use_github(&self, caller: &Caller) -> bool {
        self.0.may_use_github(caller).await
    }
}

pub(crate) fn with_issues_area(state: ProductRouteState) -> ProductRouteState {
    if !state.methods_not_set_up().contains(&"issue.update") {
        return state;
    }
    let area = IssuesArea {
        door: Arc::new(Door(IssueAccess::over(state.clone()))),
        issues: state.issues.clone(),
        moves: state.owner_moves(),
    };
    state.with_areas(area.routes())
}

#[test]
fn a_refusal_of_a_thread_or_the_params_has_its_own_code() {
    for (refused, expected) in [
        (Refused::ThreadNotFound, "issue_thread_not_found"),
        (Refused::ThreadNotStarted, "issue_thread_not_started"),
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
        .filter(|method| method.starts_with("issue."))
        .filter_map(|method| shared_action(method).map(|action| (method, action)))
        .collect();
    assert_eq!(
        shared,
        vec![
            ("issue.list", SharedAction::Read),
            ("issue.read", SharedAction::Read),
            ("issue.readText", SharedAction::Read),
            ("issue.comment", SharedAction::Comment),
            ("issue.follow", SharedAction::Read),
            ("issue.children", SharedAction::Read),
        ]
    );
}

#[test]
fn a_guest_calls_exactly_the_issue_methods_a_share_reaches() {
    use crate::product::method_list::ProductMethod;
    for method in ProductMethod::ALL
        .iter()
        .filter(|method| method.as_str().starts_with("issue."))
    {
        let reached = shared_action(method.as_str()).is_some();
        assert_eq!(method.guest(), reached, "{}", method.as_str());
    }
}

#[test]
fn a_guest_calls_only_the_methods_listed_here() {
    use crate::product::method_list::ProductMethod;
    let listed = [
        "artifact.comment",
        "artifact.comments",
        "artifact.get",
        "artifact.read",
        "artifact.replies",
        "artifact.reply",
        "artifact.resolve",
        "artifact.versions",
        "conversation.answer",
        "conversation.answerQuestion",
        "conversation.decisions",
        "conversation.message",
        "conversation.messageStatus",
        "conversation.observe",
        "conversation.peek",
        "conversation.permissionReview",
        "conversation.questionReview",
        "conversation.read",
        "conversation.readEarlier",
        "conversation.receipt",
        "conversation.send",
        "conversation.steer",
        "conversation.stop",
        "conversation.subscribe",
        "conversation.subscribeEvents",
        "conversation.unsubscribe",
        "follows.stop",
        "guest.refresh",
        "issue.children",
        "issue.comment",
        "issue.follow",
        "issue.list",
        "issue.read",
        "issue.readText",
        "share.chats",
        "share.received",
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
