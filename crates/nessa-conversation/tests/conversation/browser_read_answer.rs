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

fn read_wiki() -> nessa_protocol::conversation::view::ConversationBrowserAsk {
    nessa_protocol::conversation::view::ConversationBrowserAsk {
        tool: nessa_protocol::conversation::view::ConversationBrowserTool::BrowserRead,
        site: Some("wiki.test".into()),
        sites: Vec::new(),
        tabs: Vec::new(),
        tabs_omitted: 0,
        tab: Some("web:1".into()),
        document: None,
        request: None,
        url: None,
        steps: Vec::new(),
    }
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
            shown: read_wiki(),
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
            shown: read_wiki(),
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

#[tokio::test]
async fn spec_browser_037_a_card_shows_what_is_asked_and_what_always_saves() {
    use super::{ask_browser_card, shown_steps, BrowserCard};
    use crate::application::app_reviews::{AppReviews, ReviewAsk, ALLOW, ALLOW_APP, DENY};
    use nessa_browser_contracts::bridge::ActStep;
    use nessa_protocol::conversation::view::{
        ConversationBrowserAsk, ConversationBrowserStepKind, ConversationBrowserTool,
    };
    use std::sync::Arc;

    let opened = |shown: ConversationBrowserAsk, ask: ReviewAsk| {
        let apps = Arc::new(AppReviews::new(Arc::new(NoDrops), Arc::new(|| {})));
        let epoch = apps.begin();
        let (stopping, stop) = tokio::sync::watch::channel(false);
        let card = tokio::spawn(ask_browser_card(
            Arc::clone(&apps),
            epoch,
            BrowserCard {
                ask,
                execution: "turn-1".into(),
                call: "call-1".into(),
                shown,
            },
            stop,
        ));
        async move {
            let mut open = None;
            for _ in 0..1_000 {
                open = apps.reviews().into_iter().next();
                if open.is_some() {
                    break;
                }
                tokio::task::yield_now().await;
            }
            card.abort();
            drop(stopping);
            open.expect("the card is shown")
        }
    };
    let long = "x".repeat(4_000);
    let steps = shown_steps(&[
        ActStep::type_text(1, &long).unwrap(),
        ActStep::click(3).unwrap(),
    ]);
    let act = opened(
        ConversationBrowserAsk {
            tool: ConversationBrowserTool::BrowserAct,
            site: Some("expenses.test".into()),
            sites: Vec::new(),
            tabs: Vec::new(),
            tabs_omitted: 0,
            tab: Some("web:2".into()),
            document: Some("doc:7".into()),
            request: None,
            url: None,
            steps: steps.clone(),
        },
        ReviewAsk::BrowserEffect,
    )
    .await;
    let shown = act.browser.clone().expect("the typed ask is on the review");
    assert_eq!(shown.steps.len(), 2);
    assert_eq!(shown.steps[0].kind, ConversationBrowserStepKind::Type);
    assert_eq!(shown.steps[0].text.as_deref().map(str::len), Some(120));
    assert_eq!(shown.steps[0].omitted, Some(3_880));
    assert_eq!(shown.steps[1].element, Some(3));
    assert_eq!(act.tool_name, "browser_act");
    let labels: Vec<_> = act
        .options
        .iter()
        .map(|option| (option.id.as_str(), option.label.as_str()))
        .collect();
    assert_eq!(
        labels,
        [
            (ALLOW, "Allow once"),
            (ALLOW_APP, "Always allow using expenses.test"),
            (DENY, "Deny"),
        ]
    );
    let arguments: serde_json::Value = serde_json::from_str(&act.arguments_json).unwrap();
    assert_eq!(arguments["site"], "expenses.test");
    assert!(
        arguments.get("steps").is_none(),
        "the steps are shown once, typed"
    );

    let read = opened(read_wiki(), ReviewAsk::BrowserRead).await;
    assert_eq!(read.options[1].label, "Always allow reading wiki.test");

    let tabs = opened(
        ConversationBrowserAsk {
            tool: ConversationBrowserTool::BrowserTabs,
            site: None,
            sites: vec!["wiki.test".into(), "github.com".into()],
            tabs: Vec::new(),
            tabs_omitted: 0,
            tab: None,
            document: None,
            request: None,
            url: None,
            steps: Vec::new(),
        },
        ReviewAsk::BrowserTabs,
    )
    .await;
    assert!(
        tabs.options.iter().all(|option| option.id != ALLOW_APP),
        "no rule may keep the tab list, so none is offered"
    );
    assert_eq!(tabs.browser.unwrap().sites, ["wiki.test", "github.com"]);
}

#[tokio::test]
async fn spec_browser_037_the_longest_act_still_fits_on_a_card() {
    use super::{ask_browser_card, shown_steps, BrowserCard};
    use crate::application::app_reviews::{AppReviews, ReviewAsk};
    use nessa_browser_contracts::bridge::ActStep;
    use nessa_browser_contracts::caps::{MAX_ACT_STEPS, MAX_TYPE_BYTES};
    use nessa_protocol::conversation::view::{ConversationBrowserAsk, ConversationBrowserTool};
    use std::sync::Arc;

    let apps = Arc::new(AppReviews::new(Arc::new(NoDrops), Arc::new(|| {})));
    let epoch = apps.begin();
    let (_stopping, stop) = tokio::sync::watch::channel(false);
    let text = "\u{1F600}".repeat(MAX_TYPE_BYTES / 4);
    let steps: Vec<_> = (1..=MAX_ACT_STEPS as u32)
        .map(|element| ActStep::type_text(element, &text).unwrap())
        .collect();
    let card = tokio::spawn(ask_browser_card(
        Arc::clone(&apps),
        epoch,
        BrowserCard {
            ask: ReviewAsk::BrowserEffect,
            execution: "turn-1".into(),
            call: "call-1".into(),
            shown: ConversationBrowserAsk {
                tool: ConversationBrowserTool::BrowserAct,
                site: Some("expenses.test".into()),
                sites: Vec::new(),
                tabs: Vec::new(),
                tabs_omitted: 0,
                tab: Some("web:2".into()),
                document: Some("doc:7".into()),
                request: None,
                url: None,
                steps: shown_steps(&steps),
            },
        },
        stop,
    ));
    for _ in 0..1_000 {
        if !apps.reviews().is_empty() {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert!(
        !card.is_finished(),
        "the card is shown, not refused as too large"
    );
    assert_eq!(apps.reviews().len(), 1);
    card.abort();
}

#[test]
fn spec_browser_037_a_tab_card_drops_rows_until_the_whole_review_fits() {
    use crate::application::app_reviews::{fits_browser, ReviewAsk, MAX_APP_REVIEW_BYTES};
    use crate::application::McpAppRef;
    use nessa_protocol::conversation::view::{
        ConversationBrowserAsk, ConversationBrowserTab, ConversationBrowserTool,
    };
    let host = |n: usize| format!("{n:02}{}.example", "h".repeat(178));
    let sites: Vec<String> = (0..32).map(host).collect();
    let tabs: Vec<ConversationBrowserTab> = (0..9)
        .map(|n| ConversationBrowserTab {
            title: "😀".repeat(60),
            site: host(n),
        })
        .collect();
    let shown = ConversationBrowserAsk {
        tool: ConversationBrowserTool::BrowserTabs,
        site: None,
        sites,
        tabs,
        tabs_omitted: 0,
        tab: None,
        document: None,
        request: None,
        url: None,
        steps: Vec::new(),
    };
    let app = McpAppRef {
        execution_id: "e".into(),
        tool_id: "c".into(),
        instance_id: super::SERVER.into(),
    };
    let arguments = super::shown_arguments(&shown);
    assert!(
        !fits_browser(
            "r",
            ReviewAsk::BrowserRead,
            &app,
            super::SERVER,
            &arguments,
            &shown
        ),
        "the whole review starts over {MAX_APP_REVIEW_BYTES} bytes"
    );
    let fitted = super::fitted("r", ReviewAsk::BrowserRead, &app, &arguments, shown)
        .expect("dropping rows makes it fit");
    assert!(fits_browser(
        "r",
        ReviewAsk::BrowserRead,
        &app,
        super::SERVER,
        &arguments,
        &fitted
    ));
    assert!(fitted.tabs.len() < 9);
    assert_eq!(fitted.tabs.len() as u32 + fitted.tabs_omitted, 9);
    assert_eq!(
        fitted.sites.len(),
        32,
        "every site asked about stays on the card"
    );
}
