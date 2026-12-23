use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::{Context, Wake, Waker};

use nessa_sdk::application::agent_execution::permissions::{
    ActionContext, ReviewNotice, ReviewNotices,
};
use nessa_sdk::domain::agent_execution::executions::ExecutionId;
use nessa_sdk::domain::agent_execution::permissions::PermissionId;

use super::{
    PermissionRuleCatalog, ReviewBoard, RuleCatalogError, RuleChange, RulePrincipal,
    MAX_WAITING_REVIEWS,
};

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

#[derive(Default)]
struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

struct Waiting<'a> {
    wait: Pin<Box<dyn Future<Output = ()> + 'a>>,
    woken: Arc<Woken>,
}

impl<'a> Waiting<'a> {
    fn on(wait: impl Future<Output = ()> + 'a) -> Self {
        Self {
            wait: Box::pin(wait),
            woken: Arc::default(),
        }
    }

    fn done(&mut self) -> bool {
        let waker = Waker::from(self.woken.clone());
        self.wait
            .as_mut()
            .poll(&mut Context::from_waker(&waker))
            .is_ready()
    }

    fn was_woken(&self) -> bool {
        self.woken.0.load(Ordering::SeqCst)
    }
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

    let mut changed = Waiting::on(board.wait_after(empty));
    let mut refiltered = Waiting::on(board.wait_for_visibility(seen));
    assert!(!changed.done(), "nothing has changed yet");
    assert!(!refiltered.done(), "nobody was reshared yet");

    board.waiting(&notice("a", "turn", "review", "Bash"));
    assert!(changed.was_woken(), "a new review wakes a waiter");
    assert!(changed.done());
    assert!(
        !refiltered.done(),
        "a new review does not change who may see one"
    );
    let (first, _) = board.current();
    assert_ne!(first, empty);
    assert!(!board.is_current(empty, seen), "the old snapshot is stale");
    assert!(board.is_current(first, seen));
    assert!(
        Waiting::on(board.wait_after(empty)).done(),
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
    assert!(refiltered.was_woken(), "a reshare wakes a waiter");
    assert!(refiltered.done());
    assert_eq!(board.current().0, settled, "a reshare is not a new review");
    assert!(!board.is_current(settled, seen));
    assert!(board.is_current(settled, board.visibility()));
    assert!(Waiting::on(board.wait_for_visibility(seen)).done());
    assert!(
        !board.is_current(u64::MAX, board.visibility()) && !board.is_current(settled, u64::MAX),
        "a spent version never matches"
    );

    board.clear("b", &execution("turn"), &permission("review"));
    for review in 0..=MAX_WAITING_REVIEWS {
        board.waiting(&notice("a", "turn", &format!("review-{review}"), "Bash"));
    }
    let kept = board.current().1;
    assert_eq!(kept.len(), MAX_WAITING_REVIEWS);
    assert_eq!(kept[0].permission_id, "review-1", "the oldest makes room");
    assert_eq!(
        kept[MAX_WAITING_REVIEWS - 1].permission_id,
        format!("review-{MAX_WAITING_REVIEWS}")
    );
}

pub fn permission_rule_catalog_contract(catalog: &dyn PermissionRuleCatalog, stored: [&str; 3]) {
    let actor = ActionContext::new("owner", "surface", "request").expect("a contract actor");
    let ids = || {
        catalog
            .list(RulePrincipal::Owner)
            .expect("the owner lists")
            .into_iter()
            .map(|rule| rule.id)
            .collect::<Vec<_>>()
    };
    let revoke = |id: &str, principal| catalog.revoke(id, principal, &actor);
    for change in [RuleChange::Grant, RuleChange::Revoke, RuleChange::List] {
        assert_eq!(catalog.authorize(RulePrincipal::Owner, change), Ok(()));
        assert_eq!(
            catalog.authorize(RulePrincipal::Grant, change),
            Err(RuleCatalogError::Refused),
            "a shared user may not {change:?}"
        );
    }
    assert_eq!(ids(), stored, "rules are listed in the order stored");

    assert_eq!(
        catalog.list(RulePrincipal::Grant),
        Err(RuleCatalogError::Refused)
    );
    let [first, second, third] = stored;
    assert_eq!(
        revoke(second, RulePrincipal::Grant),
        Err(RuleCatalogError::Refused)
    );
    assert_eq!(ids(), stored, "a refused revoke deletes nothing");

    assert_eq!(revoke("another", RulePrincipal::Owner), Ok(false));
    assert_eq!(ids(), stored);
    assert_eq!(revoke(second, RulePrincipal::Owner), Ok(true));
    assert_eq!(ids(), [first, third], "only the named rule goes");
    assert_eq!(
        revoke(second, RulePrincipal::Owner),
        Ok(false),
        "a second revoke finds nothing"
    );
}
