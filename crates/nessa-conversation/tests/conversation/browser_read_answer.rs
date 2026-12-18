use nessa_auth::domain::PrincipalId;

use super::card_answer;
use crate::application::app_reviews::{ReviewAnswerer, ReviewEnd};
use crate::application::{BrowserCardAnswer, McpAppWithdrawal};

fn answerer(principal: &str, owner: bool) -> ReviewAnswerer {
    ReviewAnswerer {
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "surface".into(),
        request_id: "answer".into(),
        owner,
    }
}

#[test]
fn spec_bread_005_card_answers_keep_who_answered_and_why_it_ended() {
    match card_answer(ReviewEnd::AllowedForApp(answerer("peer", false))) {
        BrowserCardAnswer::AllowSite { by } => {
            assert_eq!(by.by.principal_id(), "peer");
            assert!(!by.owner, "a peer's always is passed on as a peer's");
        }
        other => panic!("always became {other:?}"),
    }
    assert!(matches!(
        card_answer(ReviewEnd::Allowed(answerer("owner", true))),
        BrowserCardAnswer::Allow { by } if by.owner
    ));
    assert!(matches!(
        card_answer(ReviewEnd::Denied(answerer("owner", true))),
        BrowserCardAnswer::Deny { .. }
    ));
    assert_eq!(
        card_answer(ReviewEnd::Expired),
        BrowserCardAnswer::Ended { cause: "expired" }
    );
    assert_eq!(
        card_answer(ReviewEnd::Withdrawn {
            cause: McpAppWithdrawal::RequestCancelled,
            by: None
        }),
        BrowserCardAnswer::Ended { cause: "withdrawn" }
    );
}

struct NoDrops;

impl crate::application::mcp_apps::DroppedContexts for NoDrops {
    fn context_dropped(&self, _: crate::application::mcp_apps::McpAppAuditRecord) {}
}

#[tokio::test]
async fn spec_bread_005_a_stopped_turn_closes_its_card() {
    use super::{ask_browser_card, BrowserCard};
    use crate::application::app_reviews::{AppReviews, ReviewAsk};
    use std::sync::Arc;

    let apps = Arc::new(AppReviews::new(Arc::new(NoDrops), Arc::new(|| {})));
    let epoch = apps.begin();
    let (stopping, stop) = tokio::sync::watch::channel(false);
    let card = tokio::spawn(ask_browser_card(
        Arc::clone(&apps),
        epoch,
        BrowserCard {
            ask: ReviewAsk::BrowserRead,
            execution: "turn-1".into(),
            call: "call-1".into(),
            tool: "browser_read",
            arguments: r#"{"site":"wiki.test","tab":"web:1"}"#.into(),
        },
        stop,
    ));
    while apps.reviews().is_empty() {
        tokio::task::yield_now().await;
    }
    stopping.send(true).unwrap();
    assert_eq!(
        card.await.unwrap(),
        BrowserCardAnswer::Ended { cause: "stopped" }
    );
    assert!(apps.reviews().is_empty(), "the card is withdrawn");
}

#[tokio::test]
async fn spec_bread_005_a_stop_after_the_answer_keeps_the_answer() {
    use super::{ask_browser_card, BrowserCard};
    use crate::application::app_reviews::{AppReviews, ReviewAnswer, ReviewAsk, ALLOW};
    use std::sync::Arc;

    let apps = Arc::new(AppReviews::new(Arc::new(NoDrops), Arc::new(|| {})));
    let epoch = apps.begin();
    let (stopping, stop) = tokio::sync::watch::channel(false);
    let card = tokio::spawn(ask_browser_card(
        Arc::clone(&apps),
        epoch,
        BrowserCard {
            ask: ReviewAsk::BrowserRead,
            execution: "turn-1".into(),
            call: "call-1".into(),
            tool: "browser_read",
            arguments: r#"{"site":"wiki.test","tab":"web:1"}"#.into(),
        },
        stop,
    ));
    let open = loop {
        if let Some(open) = apps.reviews().into_iter().next() {
            break open;
        }
        tokio::task::yield_now().await;
    };
    assert_eq!(
        apps.answer(
            "turn-1",
            &open.permission_id,
            &open.review,
            ALLOW,
            answerer("owner", true)
        ),
        ReviewAnswer::Ended
    );
    stopping.send(true).unwrap();
    match card.await.unwrap() {
        BrowserCardAnswer::Allow { by } => assert_eq!(by.by.principal_id(), "owner"),
        other => panic!("the answer is kept: {other:?}"),
    }
}
