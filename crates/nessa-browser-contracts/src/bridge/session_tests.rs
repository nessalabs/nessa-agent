use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nessa_timer::Moment;

use crate::lifecycle::TabResidency;
use crate::page::PageUrl;

use crate::bridge::{ActBatch, ActStep};

use super::{
    Acted, Begin, Deadline, DocumentToken, EffectKind, EffectOutcome, EffectPage, EffectRequest,
    EffectSession, Navigated, PageFault, PolicyRevision, RecordingPage, Refusal, RequestId,
    TabActivity, TabActivitySink, TabId, TabView,
};

struct Log {
    edges: Mutex<Vec<(u64, bool)>>,
}

impl TabActivitySink for Log {
    fn set(&self, tab: TabId, active: bool) {
        self.edges
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push((tab.number(), active));
    }
}

struct Boom;

impl EffectPage for Boom {
    fn view(&self, _tab: TabId) -> Option<super::TabView> {
        Some(TabView {
            residency: TabResidency::Live,
            document: DocumentToken::from_number(1),
        })
    }
    fn applied(&self) -> PolicyRevision {
        PolicyRevision::new(1)
    }
    fn navigate(&mut self, _tab: TabId, _url: &PageUrl) -> Result<Navigated, PageFault> {
        panic!("page");
    }
    fn act(&mut self, _tab: TabId, _batch: &ActBatch) -> Result<Acted, PageFault> {
        panic!("page");
    }
    fn runs(&self) -> u32 {
        0
    }
}

fn at(seconds: u64) -> Moment {
    Moment::from_origin(Duration::from_secs(seconds))
}

fn request(id: &str, grant: u64, now: u64, deadline: u64, document: u64) -> EffectRequest {
    EffectRequest {
        request: RequestId::parse(id).unwrap(),
        grant_revision: PolicyRevision::new(grant),
        deadline: Deadline::at(at(deadline)),
        now: at(now),
        tab: TabId::from_number(1),
        approved_document: DocumentToken::from_number(document),
    }
}

fn page() -> RecordingPage {
    let mut page = RecordingPage::new(PolicyRevision::new(1));
    page.insert(TabId::from_number(1), DocumentToken::from_number(1));
    page
}

fn url() -> PageUrl {
    PageUrl::parse("https://wiki.corp.example/path?q=1#top").unwrap()
}

fn ready(session: &mut EffectSession<RecordingPage>, id: &str, kind: EffectKind) {
    assert_eq!(
        session.begin(&RequestId::parse(id).unwrap(), kind),
        Begin::Ready
    );
}

#[test]
fn spec_bact_001_deadline_before_document_mismatch() {
    let mut session = EffectSession::new(page(), Arc::new(super::QuietTabs));
    ready(&mut session, "late", EffectKind::Navigate);
    let outcome = session.finish_navigate(&request("late", 1, 5, 5, 9), &url());
    assert!(matches!(outcome, EffectOutcome::Unconfirmed { .. }));
    assert_eq!(session.runs(), 0);
    assert_eq!(session.ran(&RequestId::parse("late").unwrap()), Some(false));
    assert!(!session.tab_active(TabId::from_number(1)));
    assert!(matches!(
        session.begin(&RequestId::parse("late").unwrap(), EffectKind::Navigate),
        Begin::Navigate(EffectOutcome::Unconfirmed { .. })
    ));
    assert_eq!(session.runs(), 0);
}

#[test]
fn spec_bact_002_revision_tab_and_document_mismatch_refuse() {
    let mut session = EffectSession::new(page(), Arc::new(super::QuietTabs));
    ready(&mut session, "rev", EffectKind::Navigate);
    let outcome = session.finish_navigate(&request("rev", 2, 1, 9, 1), &url());
    assert!(matches!(
        outcome,
        EffectOutcome::Refused {
            reason: Refusal::RevisionNotApplied,
            ..
        }
    ));
    assert_eq!(session.runs(), 0);

    let mut session = EffectSession::new(page(), Arc::new(super::QuietTabs));
    session
        .page_mut()
        .set_document(TabId::from_number(1), DocumentToken::from_number(4));
    ready(&mut session, "doc", EffectKind::Act);
    let batch = ActBatch::try_new(vec![ActStep::click(1).unwrap()], false).unwrap();
    let outcome = session.finish_act(&request("doc", 1, 1, 9, 1), &batch);
    assert!(matches!(
        outcome,
        EffectOutcome::Refused {
            reason: Refusal::DocumentMismatch,
            ..
        }
    ));
    assert_eq!(session.runs(), 0);

    let mut session = EffectSession::new(
        RecordingPage::new(PolicyRevision::new(1)),
        Arc::new(super::QuietTabs),
    );
    ready(&mut session, "tab", EffectKind::Navigate);
    let outcome = session.finish_navigate(&request("tab", 1, 1, 9, 1), &url());
    assert!(matches!(
        outcome,
        EffectOutcome::Refused {
            reason: Refusal::UnknownTab,
            ..
        }
    ));
    assert_eq!(session.runs(), 0);

    let mut session = EffectSession::new(page(), Arc::new(super::QuietTabs));
    session
        .page_mut()
        .set_residency(TabId::from_number(1), TabResidency::Closed);
    ready(&mut session, "closed", EffectKind::Navigate);
    let outcome = session.finish_navigate(&request("closed", 1, 1, 9, 1), &url());
    assert!(matches!(
        outcome,
        EffectOutcome::Refused {
            reason: Refusal::TabNotLive,
            ..
        }
    ));
    assert_eq!(session.runs(), 0);
    assert_eq!(
        session.ran(&RequestId::parse("closed").unwrap()),
        Some(false)
    );
}

#[test]
fn spec_bact_003_resend_returns_the_stored_answer() {
    let mut session = EffectSession::new(page(), Arc::new(super::QuietTabs));
    ready(&mut session, "once", EffectKind::Navigate);
    let first = session.finish_navigate(&request("once", 1, 1, 9, 1), &url());
    assert!(matches!(first, EffectOutcome::Ok { .. }));
    assert_eq!(session.runs(), 1);
    let again = session.begin(&RequestId::parse("once").unwrap(), EffectKind::Navigate);
    assert_eq!(again, Begin::Navigate(first));
    assert_eq!(session.runs(), 1);
    assert_eq!(
        session.begin(&RequestId::parse("once").unwrap(), EffectKind::Act),
        Begin::Conflict
    );
    assert_eq!(session.runs(), 1);
    let replay = session.finish_navigate(&request("once", 1, 1, 9, 1), &url());
    assert!(matches!(replay, EffectOutcome::Ok { .. }));
    assert_eq!(session.runs(), 1);
}

#[test]
fn spec_bact_004_lost_after_run_is_unconfirmed() {
    let mut session = EffectSession::new(page(), Arc::new(super::QuietTabs));
    session.page_mut().lose_next(PageFault::After);
    ready(&mut session, "lost", EffectKind::Navigate);
    let outcome = session.finish_navigate(&request("lost", 1, 1, 9, 1), &url());
    assert!(matches!(outcome, EffectOutcome::Unconfirmed { .. }));
    assert!(!matches!(outcome, EffectOutcome::Refused { .. }));
    assert_eq!(session.ran(&RequestId::parse("lost").unwrap()), Some(true));
    assert_eq!(session.runs(), 1);
    assert!(matches!(
        session.begin(&RequestId::parse("lost").unwrap(), EffectKind::Navigate),
        Begin::Navigate(EffectOutcome::Unconfirmed { .. })
    ));
    assert_eq!(session.runs(), 1);
}

#[test]
fn spec_bact_006_tint_clears_on_drop_and_after_panic() {
    let log = Arc::new(Log {
        edges: Mutex::new(Vec::new()),
    });
    let mut session = EffectSession::new(page(), log.clone());
    ready(&mut session, "tint", EffectKind::Navigate);
    let _ = session.finish_navigate(&request("tint", 1, 1, 9, 1), &url());
    assert!(!session.tab_active(TabId::from_number(1)));
    assert_eq!(
        log.edges.lock().unwrap().as_slice(),
        &[(1, true), (1, false)]
    );

    let activity = TabActivity::new(Arc::new(super::QuietTabs));
    let tab = TabId::from_number(7);
    let hold = activity.hold(tab);
    assert_eq!(activity.active_tabs(), vec![tab]);
    drop(hold);
    assert!(activity.active_tabs().is_empty());
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        let _hold = activity.hold(tab);
        panic!("cancel");
    }));
    assert!(panicked.is_err());
    assert!(!activity.active(tab));

    let mut session = EffectSession::new(Boom, Arc::new(super::QuietTabs));
    assert_eq!(
        session.begin(&RequestId::parse("boom").unwrap(), EffectKind::Navigate),
        Begin::Ready
    );
    let outcome = session.finish_navigate(&request("boom", 1, 1, 9, 1), &url());
    assert!(matches!(outcome, EffectOutcome::Unconfirmed { .. }));
    assert_eq!(session.ran(&RequestId::parse("boom").unwrap()), Some(true));
    assert!(!session.tab_active(TabId::from_number(1)));
    assert!(matches!(
        session.begin(&RequestId::parse("boom").unwrap(), EffectKind::Navigate),
        Begin::Navigate(EffectOutcome::Unconfirmed { .. })
    ));
}

#[test]
fn activity_handle_observes_tab_while_effect_is_running() {
    struct ObservingPage {
        inner: RecordingPage,
        observed: Arc<Mutex<Vec<TabId>>>,
        activity: Option<super::ActiveTabs>,
    }

    impl EffectPage for ObservingPage {
        fn view(&self, tab: TabId) -> Option<TabView> {
            self.inner.view(tab)
        }
        fn applied(&self) -> PolicyRevision {
            self.inner.applied()
        }
        fn navigate(&mut self, tab: TabId, url: &PageUrl) -> Result<Navigated, PageFault> {
            if let Some(activity) = &self.activity {
                *self.observed.lock().unwrap() = activity.active_tabs();
            }
            self.inner.navigate(tab, url)
        }
        fn act(&mut self, tab: TabId, batch: &ActBatch) -> Result<Acted, PageFault> {
            self.inner.act(tab, batch)
        }
        fn runs(&self) -> u32 {
            self.inner.runs()
        }
    }

    let observed = Arc::new(Mutex::new(Vec::new()));
    let mut session = EffectSession::new(
        ObservingPage {
            inner: page(),
            observed: Arc::clone(&observed),
            activity: None,
        },
        Arc::new(super::QuietTabs),
    );
    let activity = session.activity();
    session.page_mut().activity = Some(activity.clone());
    assert_eq!(
        session.begin(&RequestId::parse("live").unwrap(), EffectKind::Navigate),
        Begin::Ready
    );
    let outcome = session.finish_navigate(&request("live", 1, 1, 9, 1), &url());
    assert!(matches!(outcome, EffectOutcome::Ok { .. }));
    assert_eq!(*observed.lock().unwrap(), vec![TabId::from_number(1)]);
    assert!(activity.active_tabs().is_empty());
}
