use std::future::Future;
use std::task::{Context, Poll, Waker};

use nessa_sdk::application::agent_execution::permissions::{
    ActionContext, ReviewNotice, ReviewNotices,
};
use nessa_sdk::domain::agent_execution::executions::ExecutionId;
use nessa_sdk::domain::agent_execution::permissions::PermissionId;

use super::{PermissionRuleCatalog, ReviewBoard, RuleCatalogError, RuleChange, RulePrincipal};

fn execution(id: &str) -> ExecutionId {
    ExecutionId::new(id).expect("a contract execution")
}

fn permission(id: &str) -> PermissionId {
    PermissionId::new(id).expect("a contract permission")
}

fn notice(conversation: &str, turn: &str, review: &str, tool: &str) -> ReviewNotice {
    ReviewNotice {
        conversation_id: conversation.to_owned(),
        execution_id: execution(turn),
        permission_id: permission(review),
        tool: tool.to_owned(),
    }
}

fn poll<F: Future<Output = ()>>(wait: &mut std::pin::Pin<&mut F>) -> Poll<()> {
    wait.as_mut().poll(&mut Context::from_waker(Waker::noop()))
}

pub fn review_board_contract<B: ReviewBoard + ReviewNotices>(board: &B) {
    let tools = |board: &B| {
        board
            .current()
            .1
            .into_iter()
            .map(|review| (review.conversation_id, review.tool))
            .collect::<Vec<_>>()
    };
    let of = |rows: &[(&str, &str)]| {
        rows.iter()
            .map(|(conversation, tool)| ((*conversation).to_owned(), (*tool).to_owned()))
            .collect::<Vec<_>>()
    };

    let (empty, reviews) = board.current();
    assert!(reviews.is_empty(), "a new board has no review waiting");
    let seen = board.visibility();
    assert!(board.is_current(empty, seen));

    let mut changed = std::pin::pin!(board.wait_after(empty));
    let mut refiltered = std::pin::pin!(board.wait_for_visibility(seen));
    assert!(poll(&mut changed).is_pending(), "nothing has changed yet");
    assert!(
        poll(&mut refiltered).is_pending(),
        "nobody was reshared yet"
    );

    board.waiting(&notice("a", "turn", "review", "Bash"));
    assert!(poll(&mut changed).is_ready(), "a new review wakes a waiter");
    assert!(
        poll(&mut refiltered).is_pending(),
        "a new review does not change who may see one"
    );
    let (first, _) = board.current();
    assert_ne!(first, empty);
    assert!(!board.is_current(empty, seen), "the old snapshot is stale");
    assert!(board.is_current(first, seen));
    assert!(
        poll(&mut std::pin::pin!(board.wait_after(empty))).is_ready(),
        "a waiter that arrives late is not left waiting"
    );

    board.waiting(&notice("a", "turn", "review", "Bash"));
    assert_eq!(
        board.current().0,
        first,
        "the same review again is no change"
    );
    board.waiting(&notice("b", "turn", "review", "Write"));
    assert_eq!(tools(board), of(&[("a", "Bash"), ("b", "Write")]));
    board.waiting(&notice("a", "turn", "review", "Read"));
    assert_eq!(tools(board), of(&[("a", "Read"), ("b", "Write")]));

    let (before, _) = board.current();
    board.clear("a", &execution("other"), &permission("review"));
    board.clear("a", &execution("turn"), &permission("other"));
    board.clear("c", &execution("turn"), &permission("review"));
    assert_eq!(board.current().0, before, "clearing nothing is no change");
    board.clear("a", &execution("turn"), &permission("review"));
    assert_eq!(tools(board), of(&[("b", "Write")]));
    assert!(!board.is_current(before, seen));

    let (settled, _) = board.current();
    board.recheck_visibility();
    assert!(poll(&mut refiltered).is_ready(), "a reshare wakes a waiter");
    assert_eq!(board.current().0, settled, "a reshare is not a new review");
    assert!(!board.is_current(settled, seen));
    assert!(board.is_current(settled, board.visibility()));
    assert!(poll(&mut std::pin::pin!(board.wait_for_visibility(seen))).is_ready());
}

pub fn permission_rule_catalog_contract(catalog: &dyn PermissionRuleCatalog, stored: &str) {
    let actor = ActionContext::new("owner", "surface", "request").expect("a contract actor");
    let ids = || {
        catalog
            .list(RulePrincipal::Owner)
            .expect("the owner lists")
            .into_iter()
            .map(|rule| rule.id)
            .collect::<Vec<_>>()
    };
    for change in [RuleChange::Grant, RuleChange::Revoke, RuleChange::List] {
        assert_eq!(catalog.authorize(RulePrincipal::Owner, change), Ok(()));
        assert_eq!(
            catalog.authorize(RulePrincipal::Grant, change),
            Err(RuleCatalogError::Refused),
            "a shared user may not {change:?}"
        );
    }
    assert_eq!(ids(), [stored]);

    assert_eq!(
        catalog.list(RulePrincipal::Grant),
        Err(RuleCatalogError::Refused)
    );
    assert_eq!(
        catalog.revoke(stored, RulePrincipal::Grant, &actor),
        Err(RuleCatalogError::Refused)
    );
    assert_eq!(ids(), [stored], "a refused revoke deletes nothing");

    assert_eq!(
        catalog.revoke("another", RulePrincipal::Owner, &actor),
        Ok(false)
    );
    assert_eq!(ids(), [stored]);
    assert_eq!(
        catalog.revoke(stored, RulePrincipal::Owner, &actor),
        Ok(true)
    );
    assert!(ids().is_empty());
    assert_eq!(
        catalog.revoke(stored, RulePrincipal::Owner, &actor),
        Ok(false),
        "a second revoke finds nothing"
    );
}
