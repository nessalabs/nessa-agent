use std::time::Duration;

use nessa_timer::Moment;

use super::{
    present_read, AccessibilityElement, ActStep, BrowserBridgeHost, EffectCall, EffectOutcome,
    FakeBridgeHost, ReadResult, ReadShape, Refusal, ScreenshotResult, ScreenshotScale, TabSummary,
    TimedCall, WindowPublicationBrowserTabs,
};
use crate::caps::{
    MAX_PUBLISHED_TABS, MAX_READ_ELEMENTS, MAX_READ_TEXT_BYTES, MAX_SCREENSHOT_BYTES,
    MAX_SCREENSHOT_LONG_EDGE_PX,
};
use crate::identity::{Deadline, DocumentToken, PolicyRevision, RequestId, TabId};
use crate::page::{PageUrl, PublishedSite};

fn moment(milliseconds: u64) -> Moment {
    Moment::from_origin(Duration::from_millis(milliseconds))
}

fn timed(id: &str, grant: u64, applied: u64, deadline_ms: u64, now_ms: u64) -> TimedCall {
    TimedCall::new(
        RequestId::parse(id).expect("request"),
        PolicyRevision::new(grant),
        PolicyRevision::new(applied),
        Deadline::at(moment(deadline_ms)),
        moment(now_ms),
    )
}

fn call(id: &str, tab: TabId, document: DocumentToken) -> EffectCall {
    EffectCall::new(timed(id, 1, 1, 5_000, 0), tab, document)
}

fn site() -> PublishedSite {
    PublishedSite::parse("https://example.com/a").expect("site")
}

fn page_with_secret() -> PageUrl {
    PageUrl::parse("https://example.com/a?token=secret#frag").expect("page")
}

fn live() -> (FakeBridgeHost, TabId, DocumentToken) {
    let mut host = FakeBridgeHost::new();
    let tab = TabId::from_number(4);
    let document = DocumentToken::from_number(7);
    host.insert_live(tab, document, site());
    (host, tab, document)
}

#[test]
fn spec_bcon_004_site_rejects_query_and_fragment() {
    assert_eq!(
        PublishedSite::parse("https://example.com/a?token=secret").unwrap_err(),
        crate::page::PageError::Query
    );
    assert_eq!(
        PublishedSite::parse("https://example.com/a#frag").unwrap_err(),
        crate::page::PageError::Fragment
    );
    assert!(PublishedSite::parse("https://example.com/a").is_ok());
    assert!(PublishedSite::parse("javascript:alert(1)").is_err());
}

#[test]
fn spec_bcon_004_navigation_site_omits_query() {
    let (mut host, tab, document) = live();
    let outcome = host.navigate(&call("nav", tab, document), &page_with_secret());
    let EffectOutcome::Ok { request, body } = outcome else {
        panic!("navigation delivered");
    };
    assert_eq!(request.as_str(), "nav");
    assert!(!body.site().as_str().contains('?'));
    assert!(!body.site().as_str().contains('#'));
    assert!(!body.site().as_str().contains("secret"));
    let published = host.list_tabs();
    assert!(published.tabs().iter().all(|tab| {
        tab.site()
            .is_none_or(|site| !site.as_str().contains("secret") && !site.as_str().contains('?'))
    }));
}

#[test]
fn spec_bcon_005_lost_answer_is_unconfirmed() {
    let (mut host, tab, document) = live();
    host.lose_next_answer();
    let call = call("lost", tab, document);
    let outcome = host.navigate(&call, &page_with_secret());
    assert!(matches!(outcome, EffectOutcome::Unconfirmed { .. }));
    assert!(!matches!(outcome, EffectOutcome::Refused { .. }));
    assert_eq!(host.runs(), 1);
    assert_ne!(host.document(tab), Some(document));
    let again = host.navigate(&call, &page_with_secret());
    assert!(matches!(again, EffectOutcome::Unconfirmed { .. }));
    assert_eq!(host.runs(), 1);
    assert_eq!(again.request(), call.request());
}

#[test]
fn spec_bcon_005_resend_does_not_run() {
    let (mut host, tab, document) = live();
    let call = call("once", tab, document);
    let first = host.navigate(
        &call,
        &PageUrl::parse("https://example.com/b").expect("page"),
    );
    assert!(matches!(first, EffectOutcome::Ok { .. }));
    let document_after = host.document(tab);
    let second = host.navigate(
        &call,
        &PageUrl::parse("https://example.com/c").expect("page"),
    );
    assert_eq!(first, second);
    assert_eq!(host.runs(), 1);
    assert_eq!(host.document(tab), document_after);
    let act = host.act(
        &call,
        &super::ActBatch::try_new(vec![ActStep::press("Enter").expect("key")], false)
            .expect("batch"),
    );
    assert!(matches!(
        act,
        EffectOutcome::Refused {
            reason: Refusal::RequestConflict,
            ..
        }
    ));
    assert_eq!(host.runs(), 1);
}

#[test]
fn spec_bcon_005_deadline_does_not_run() {
    let (mut host, tab, document) = live();
    let late = EffectCall::new(
        timed("late", 1, 1, 0, 0),
        tab,
        DocumentToken::from_number(99),
    );
    let outcome = host.navigate(&late, &page_with_secret());
    assert!(matches!(outcome, EffectOutcome::Unconfirmed { .. }));
    assert!(!matches!(outcome, EffectOutcome::Refused { .. }));
    assert_eq!(host.runs(), 0);
    assert_eq!(host.document(tab), Some(document));
}

#[test]
fn spec_bcon_005_document_mismatch_refuses() {
    let (mut host, tab, document) = live();
    let wrong = call("doc", tab, DocumentToken::from_number(99));
    let outcome = host.navigate(&wrong, &page_with_secret());
    assert!(matches!(
        outcome,
        EffectOutcome::Refused {
            reason: Refusal::DocumentMismatch,
            ..
        }
    ));
    assert_eq!(host.runs(), 0);
    assert_eq!(host.document(tab), Some(document));
}

#[test]
fn spec_bcon_005_revision_mismatch_refuses() {
    let (mut host, tab, document) = live();
    let stale = EffectCall::new(timed("rev", 2, 1, 5_000, 0), tab, document);
    let outcome = host.navigate(&stale, &page_with_secret());
    assert!(matches!(
        outcome,
        EffectOutcome::Refused {
            reason: Refusal::RevisionNotApplied,
            ..
        }
    ));
    assert_eq!(host.runs(), 0);
}

#[test]
fn spec_bcon_005_closed_tab_refuses() {
    let (mut host, tab, document) = live();
    let closed = host.close_tab(&timed("close", 1, 1, 5_000, 0), tab);
    assert!(matches!(closed, EffectOutcome::Ok { .. }));
    assert_eq!(host.runs(), 1);
    let outcome = host.read_doc(&call("read", tab, document), ReadShape::Page);
    assert!(matches!(
        outcome,
        EffectOutcome::Refused {
            reason: Refusal::TabNotLive,
            ..
        }
    ));
    assert_eq!(host.runs(), 1);
}

#[test]
fn spec_bcon_006_capped_read_and_screenshot() {
    let (mut host, tab, document) = live();
    let text = "a".repeat(MAX_READ_TEXT_BYTES + 10);
    let elements: Vec<_> = (1..=u32::try_from(MAX_READ_ELEMENTS).expect("cap") + 1)
        .map(|number| AccessibilityElement::new(number, "link", "name").expect("element"))
        .collect();
    assert!(host.set_page(tab, &text, elements));
    let read = host.read_doc(&call("read", tab, document), ReadShape::Diff);
    let EffectOutcome::Ok { body, .. } = read else {
        panic!("read delivered");
    };
    assert_eq!(body.shape(), ReadShape::Diff);
    assert!(body.text().len() <= MAX_READ_TEXT_BYTES);
    assert_eq!(body.text_omitted_bytes(), 10);
    assert_eq!(body.elements().len(), MAX_READ_ELEMENTS);
    assert_eq!(body.elements_omitted(), 1);
    assert_eq!(body.elements().first().expect("element").number(), 1);
    assert_eq!(
        body.elements().last().expect("element").number(),
        u32::try_from(MAX_READ_ELEMENTS).expect("cap")
    );
    assert!(ReadResult::try_new(
        document,
        ReadShape::Page,
        &"b".repeat(MAX_READ_TEXT_BYTES + 1),
        0,
        Vec::new(),
        0,
    )
    .is_err());

    let scale = ScreenshotScale::per_mille(1000).expect("scale");
    assert!(ScreenshotResult::try_new(vec![1; MAX_SCREENSHOT_BYTES + 1], 1, 1, scale).is_err());
    assert!(ScreenshotResult::try_new(Vec::new(), 1, 1, scale).is_err());
    assert!(ScreenshotResult::try_new(vec![1], MAX_SCREENSHOT_LONG_EDGE_PX + 1, 1, scale).is_err());
    assert!(ScreenshotScale::per_mille(0).is_err());
    assert!(ScreenshotScale::per_mille(1001).is_err());
    let shot =
        ScreenshotResult::try_new(vec![1; 8], MAX_SCREENSHOT_LONG_EDGE_PX, 2, scale).expect("shot");
    assert!(host.set_screenshot(tab, shot.clone()));
    let taken = host.screenshot(&call("shot", tab, document));
    let EffectOutcome::Ok { body, .. } = taken else {
        panic!("screenshot delivered");
    };
    assert_eq!(body, shot);

    let nulled = present_read(document, ReadShape::Page, "hello\0world", &[]);
    assert_eq!(nulled.text(), "helloworld");
    assert_eq!(nulled.text_omitted_bytes(), 1);
}

#[test]
fn spec_bcon_006_diff_keeps_unsent_baseline() {
    let (mut host, tab, document) = live();
    let element = AccessibilityElement::new(1, "link", "name").expect("element");
    assert!(host.set_page(tab, "hello", vec![element]));
    host.lose_next_answer();
    let lost = host.read_doc(&call("lost", tab, document), ReadShape::Page);
    assert!(matches!(lost, EffectOutcome::Unconfirmed { .. }));
    let next = host.read_doc(&call("next", tab, document), ReadShape::Diff);
    let EffectOutcome::Ok { body, .. } = next else {
        panic!("diff delivered");
    };
    assert_eq!(body.text(), "hello");
    assert_eq!(body.elements().len(), 1);

    assert!(matches!(
        host.read_doc(&call("page", tab, document), ReadShape::Page),
        EffectOutcome::Ok { .. }
    ));
    let changed = AccessibilityElement::new(1, "button", "name").expect("element");
    assert!(host.set_page(tab, "hello", vec![changed]));
    let diff = host.read_doc(&call("diff", tab, document), ReadShape::Diff);
    let EffectOutcome::Ok { body, .. } = diff else {
        panic!("diff delivered");
    };
    assert_eq!(body.text(), "hello");
    assert_eq!(body.elements().len(), 1);
    assert_eq!(body.elements()[0].role(), "button");
}

#[test]
fn spec_bcon_006_publication_names_omission() {
    let mut host = FakeBridgeHost::new();
    let site = site();
    for number in 1..=u64::try_from(MAX_PUBLISHED_TABS).expect("cap") + 1 {
        host.insert_live(
            TabId::from_number(number),
            DocumentToken::from_number(number),
            site.clone(),
        );
    }
    let published = host.list_tabs();
    assert_eq!(published.tabs().len(), MAX_PUBLISHED_TABS);
    assert_eq!(published.omitted(), 1);
    let active = published.active().expect("active");
    assert!(published.tabs().iter().any(|tab| tab.id() == active));

    let one = TabSummary::new(TabId::from_number(1), "Only", None).expect("summary");
    assert!(WindowPublicationBrowserTabs::try_new(vec![one.clone()], 1, None).is_err());
    assert!(
        WindowPublicationBrowserTabs::try_new(vec![one], 0, Some(TabId::from_number(2))).is_err()
    );
}
