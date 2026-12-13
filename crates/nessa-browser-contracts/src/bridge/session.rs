//! One effect at a time, and one read's stored outcome.
//!
//! Navigate and act go through [`EffectSession`]. A read's baseline lives in
//! [`ReadMemory`] and advances only when the delivered page is stored as `Ok`.
//! A screenshot is remembered by [`ShotMemory`] the same way.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use nessa_timer::Moment;

use crate::identity::{Deadline, DocumentToken, PolicyRevision, RequestId, TabId};
use crate::lifecycle::TabResidency;
use crate::page::{PageUrl, PublishedSite};

use super::{
    admission, settle, ActBatch, Acted, Admission, EffectAttempt, EffectCall, EffectOutcome,
    EffectRecord, Navigated, Refusal, TabView, TimedCall,
};

/// Which effect a request id names. The same id cannot name the other kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectKind {
    /// `browser_navigate`.
    Navigate,
    /// `browser_act`.
    Act,
}

/// What `begin` found for a request id.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Begin {
    /// This request is reserved for `finish` or `abandon`.
    Ready,
    /// This request is already reserved.
    Busy,
    /// A navigation was already settled.
    Navigate(EffectOutcome<Navigated>),
    /// An act was already settled.
    Act(EffectOutcome<Acted>),
    /// This id was settled for the other effect. Nothing was stored over it.
    Conflict,
}

/// The page an admitted effect may touch. Admission has already passed.
pub trait EffectPage: Send {
    /// The tab admission compares, when the host knows it.
    fn view(&self, tab: TabId) -> Option<TabView>;

    /// The revision the host has applied.
    fn applied(&self) -> PolicyRevision;

    /// Commit `url` in `tab`. [`PageFault::Before`] means the page did not change.
    /// [`PageFault::After`] means it may already have changed.
    fn navigate(&mut self, tab: TabId, url: &PageUrl) -> Result<Navigated, PageFault>;

    /// Run `batch` in `tab`. The fault means the same as for [`Self::navigate`].
    fn act(&mut self, tab: TabId, batch: &ActBatch) -> Result<Acted, PageFault>;

    /// How many times the page committed a navigation or an act.
    fn runs(&self) -> u32;
}

/// Whether the page changed before the answer was lost.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageFault {
    /// The page did not change.
    Before,
    /// The page may already have changed.
    After,
}

/// The call `finish` admits. The applied revision is read from the page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectRequest {
    /// The request id reserved by `begin`.
    pub request: RequestId,
    /// The revision the grant was stamped with.
    pub grant_revision: PolicyRevision,
    /// When the effect is too late to start.
    pub deadline: Deadline,
    /// The moment the caller is judging the deadline against.
    pub now: Moment,
    /// The tab the call names.
    pub tab: TabId,
    /// The document token the grant approved.
    pub approved_document: DocumentToken,
}

/// Told when a tab becomes the one an agent is using, and when it is not.
pub trait TabActivitySink: Send + Sync {
    /// `active` is whether `tab` is in use after this change.
    fn set(&self, tab: TabId, active: bool);
}

/// A sink that records nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct QuietTabs;

impl TabActivitySink for QuietTabs {
    fn set(&self, _tab: TabId, _active: bool) {}
}

/// Counts of tabs an agent is using. The count is shared so a hold can end
/// after the session method that took it has returned its borrows.
#[derive(Clone)]
pub struct TabActivity {
    counts: Arc<Mutex<BTreeMap<TabId, u32>>>,
    sink: Arc<dyn TabActivitySink>,
}

/// One hold. Dropping it releases the tab, including on unwind.
pub struct TabHold {
    tab: TabId,
    counts: Arc<Mutex<BTreeMap<TabId, u32>>>,
    sink: Arc<dyn TabActivitySink>,
}

impl TabActivity {
    /// Counts that report edges to `sink`.
    pub fn new(sink: Arc<dyn TabActivitySink>) -> Self {
        Self {
            counts: Arc::new(Mutex::new(BTreeMap::new())),
            sink,
        }
    }

    /// Mark `tab` in use until the hold is dropped.
    pub fn hold(&self, tab: TabId) -> TabHold {
        let rising = {
            let mut counts = self
                .counts
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            let count = counts.entry(tab).or_insert(0);
            *count = count.saturating_add(1);
            *count == 1
        };
        if rising {
            self.sink.set(tab, true);
        }
        TabHold {
            tab,
            counts: Arc::clone(&self.counts),
            sink: Arc::clone(&self.sink),
        }
    }

    /// Whether `tab` is in use.
    pub fn active(&self, tab: TabId) -> bool {
        self.counts
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .get(&tab)
            .is_some_and(|count| *count > 0)
    }

    /// Tabs in use, in id order. A reconnect sends these after a reset.
    pub fn active_tabs(&self) -> Vec<TabId> {
        self.counts
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(tab, _)| *tab)
            .collect()
    }
}

impl Drop for TabHold {
    fn drop(&mut self) {
        let idle = {
            let mut counts = self
                .counts
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            let Some(count) = counts.get_mut(&self.tab) else {
                return;
            };
            *count = count.saturating_sub(1);
            let idle = *count == 0;
            if idle {
                counts.remove(&self.tab);
            }
            idle
        };
        if idle {
            self.sink.set(self.tab, false);
        }
    }
}

enum Slot {
    Flying,
    Navigate(EffectRecord<Navigated>),
    Act(EffectRecord<Acted>),
}

/// The ledger and the page for navigate and act.
pub struct EffectSession<P> {
    page: P,
    activity: TabActivity,
    slots: BTreeMap<RequestId, Slot>,
}

impl<P: EffectPage> EffectSession<P> {
    /// A session whose tint changes are reported to `sink`.
    pub fn new(page: P, sink: Arc<dyn TabActivitySink>) -> Self {
        Self {
            page,
            activity: TabActivity::new(sink),
            slots: BTreeMap::new(),
        }
    }

    /// The page, for a host that registers tabs before an effect.
    pub fn page_mut(&mut self) -> &mut P {
        &mut self.page
    }

    /// How many times the page committed an effect.
    pub fn runs(&self) -> u32 {
        self.page.runs()
    }

    /// Whether an effect currently holds `tab`.
    pub fn tab_active(&self, tab: TabId) -> bool {
        self.activity.active(tab)
    }

    /// Tabs an effect currently holds, in id order.
    pub fn active_tabs(&self) -> Vec<TabId> {
        self.activity.active_tabs()
    }

    /// Whether the stored effect for `request` ran, when one is stored.
    pub fn ran(&self, request: &RequestId) -> Option<bool> {
        match self.slots.get(request)? {
            Slot::Flying => None,
            Slot::Navigate(record) => Some(record.ran()),
            Slot::Act(record) => Some(record.ran()),
        }
    }

    /// Reserve `request` for `kind`, or return what is already stored.
    pub fn begin(&mut self, request: &RequestId, kind: EffectKind) -> Begin {
        match self.slots.get(request) {
            Some(Slot::Flying) => Begin::Busy,
            Some(Slot::Navigate(record)) => match kind {
                EffectKind::Navigate => Begin::Navigate(record.outcome().clone()),
                EffectKind::Act => Begin::Conflict,
            },
            Some(Slot::Act(record)) => match kind {
                EffectKind::Act => Begin::Act(record.outcome().clone()),
                EffectKind::Navigate => Begin::Conflict,
            },
            None => {
                self.slots.insert(request.clone(), Slot::Flying);
                Begin::Ready
            }
        }
    }

    /// Drop a reservation that has not entered the page. A settled request stays.
    pub fn release(&mut self, request: &RequestId) {
        if matches!(self.slots.get(request), Some(Slot::Flying)) {
            self.slots.remove(request);
        }
    }

    /// Store `Unconfirmed` for a reservation that was dropped. A settled request stays.
    pub fn abandon(&mut self, request: &RequestId, kind: EffectKind, entered: bool) {
        if !matches!(self.slots.get(request), Some(Slot::Flying)) {
            return;
        }
        match kind {
            EffectKind::Navigate => {
                let _ = self.keep_navigate(request, EffectAttempt::Unconfirmed { ran: entered });
            }
            EffectKind::Act => {
                let _ = self.keep_act(request, EffectAttempt::Unconfirmed { ran: entered });
            }
        }
    }

    /// Admit and maybe run a navigation that `begin` reserved.
    pub fn finish_navigate(
        &mut self,
        request: &EffectRequest,
        url: &PageUrl,
    ) -> EffectOutcome<Navigated> {
        if let Some(outcome) = self.stored_navigate(&request.request) {
            return outcome;
        }
        match self.gate(request) {
            Gate::Expired => {
                self.keep_navigate(&request.request, EffectAttempt::Unconfirmed { ran: false })
            }
            Gate::Refuse(reason) => {
                self.keep_navigate(&request.request, EffectAttempt::Refused(reason))
            }
            Gate::Run => {
                let tab = request.tab;
                let url = url.clone();
                let admitted = self.run(tab, |page| match page.navigate(tab, &url) {
                    Ok(body) => Admitted::Done(body),
                    Err(PageFault::Before) => Admitted::Lost { ran: false },
                    Err(PageFault::After) => Admitted::Lost { ran: true },
                });
                self.keep_navigate(&request.request, admitted)
            }
        }
    }

    /// Admit and maybe run an act that `begin` reserved.
    pub fn finish_act(
        &mut self,
        request: &EffectRequest,
        batch: &ActBatch,
    ) -> EffectOutcome<Acted> {
        if let Some(outcome) = self.stored_act(&request.request) {
            return outcome;
        }
        match self.gate(request) {
            Gate::Expired => {
                self.keep_act(&request.request, EffectAttempt::Unconfirmed { ran: false })
            }
            Gate::Refuse(reason) => self.keep_act(&request.request, EffectAttempt::Refused(reason)),
            Gate::Run => {
                let tab = request.tab;
                let batch = batch.clone();
                let admitted = self.run(tab, |page| match page.act(tab, &batch) {
                    Ok(body) => Admitted::Done(body),
                    Err(PageFault::Before) => Admitted::Lost { ran: false },
                    Err(PageFault::After) => Admitted::Lost { ran: true },
                });
                self.keep_act(&request.request, admitted)
            }
        }
    }

    fn stored_navigate(&self, request: &RequestId) -> Option<EffectOutcome<Navigated>> {
        match self.slots.get(request) {
            Some(Slot::Flying) => None,
            Some(Slot::Navigate(record)) => Some(record.outcome().clone()),
            Some(Slot::Act(_)) => Some(EffectOutcome::Refused {
                request: request.clone(),
                reason: Refusal::RequestConflict,
            }),
            None => Some(EffectOutcome::Unconfirmed {
                request: request.clone(),
            }),
        }
    }

    fn stored_act(&self, request: &RequestId) -> Option<EffectOutcome<Acted>> {
        match self.slots.get(request) {
            Some(Slot::Flying) => None,
            Some(Slot::Act(record)) => Some(record.outcome().clone()),
            Some(Slot::Navigate(_)) => Some(EffectOutcome::Refused {
                request: request.clone(),
                reason: Refusal::RequestConflict,
            }),
            None => Some(EffectOutcome::Unconfirmed {
                request: request.clone(),
            }),
        }
    }

    fn gate(&self, request: &EffectRequest) -> Gate {
        let view = self.page.view(request.tab);
        let call = EffectCall::new(
            TimedCall::new(
                request.request.clone(),
                request.grant_revision,
                self.page.applied(),
                request.deadline,
                request.now,
            ),
            request.tab,
            request.approved_document,
        );
        match admission(&call, view.as_ref()) {
            Admission::Expired => Gate::Expired,
            Admission::Refuse(reason) => Gate::Refuse(reason),
            Admission::Proceed => Gate::Run,
        }
    }

    fn run<T>(&mut self, tab: TabId, body: impl FnOnce(&mut P) -> Admitted<T>) -> EffectAttempt<T> {
        let hold = self.activity.hold(tab);
        let admitted = catch_unwind(AssertUnwindSafe(|| body(&mut self.page)));
        drop(hold);
        match admitted {
            Ok(Admitted::Done(value)) => EffectAttempt::Delivered(value),
            Ok(Admitted::Lost { ran }) => EffectAttempt::Unconfirmed { ran },
            Err(_) => EffectAttempt::Unconfirmed { ran: true },
        }
    }

    fn keep_navigate(
        &mut self,
        request: &RequestId,
        attempt: EffectAttempt<Navigated>,
    ) -> EffectOutcome<Navigated> {
        let record = settle(None, request, attempt);
        let outcome = record.outcome().clone();
        self.slots.insert(request.clone(), Slot::Navigate(record));
        outcome
    }

    fn keep_act(
        &mut self,
        request: &RequestId,
        attempt: EffectAttempt<Acted>,
    ) -> EffectOutcome<Acted> {
        let record = settle(None, request, attempt);
        let outcome = record.outcome().clone();
        self.slots.insert(request.clone(), Slot::Act(record));
        outcome
    }
}

enum Gate {
    Expired,
    Refuse(Refusal),
    Run,
}

enum Admitted<T> {
    Done(T),
    Lost { ran: bool },
}

/// A page that records each committed effect and can lose the answer.
#[derive(Debug)]
pub struct RecordingPage {
    tabs: BTreeMap<TabId, TabSlot>,
    applied: PolicyRevision,
    runs: u32,
    fault: Option<PageFault>,
}

#[derive(Debug)]
struct TabSlot {
    residency: TabResidency,
    document: DocumentToken,
    url: Option<PageUrl>,
}

impl RecordingPage {
    /// An empty registry at `applied`.
    pub fn new(applied: PolicyRevision) -> Self {
        Self {
            tabs: BTreeMap::new(),
            applied,
            runs: 0,
            fault: None,
        }
    }

    /// Register `tab` as live at `document`.
    pub fn insert(&mut self, tab: TabId, document: DocumentToken) {
        self.tabs.insert(
            tab,
            TabSlot {
                residency: TabResidency::Live,
                document,
                url: None,
            },
        );
    }

    /// The residency admission will see for `tab`.
    pub fn set_residency(&mut self, tab: TabId, residency: TabResidency) {
        if let Some(slot) = self.tabs.get_mut(&tab) {
            slot.residency = residency;
        }
    }

    /// The document admission will see for `tab`.
    pub fn set_document(&mut self, tab: TabId, document: DocumentToken) {
        if let Some(slot) = self.tabs.get_mut(&tab) {
            slot.document = document;
        }
    }

    /// The revision admission compares with the grant.
    pub fn set_applied(&mut self, applied: PolicyRevision) {
        self.applied = applied;
    }

    /// The next effect loses its answer as `fault`.
    pub fn lose_next(&mut self, fault: PageFault) {
        self.fault = Some(fault);
    }
}

impl EffectPage for RecordingPage {
    fn view(&self, tab: TabId) -> Option<TabView> {
        self.tabs.get(&tab).map(|slot| TabView {
            residency: slot.residency,
            document: slot.document,
        })
    }

    fn applied(&self) -> PolicyRevision {
        self.applied
    }

    fn navigate(&mut self, tab: TabId, url: &PageUrl) -> Result<Navigated, PageFault> {
        let fault = self.fault.take();
        if matches!(fault, Some(PageFault::Before)) {
            return Err(PageFault::Before);
        }
        let slot = self.tabs.get_mut(&tab).ok_or(PageFault::Before)?;
        let next = slot.document.number().saturating_add(1);
        slot.document = DocumentToken::from_number(next);
        slot.url = Some(url.clone());
        self.runs = self.runs.saturating_add(1);
        let document = slot.document;
        let site = PublishedSite::from_page(url);
        if matches!(fault, Some(PageFault::After)) {
            return Err(PageFault::After);
        }
        Ok(Navigated::new(tab, document, site))
    }

    fn act(&mut self, tab: TabId, batch: &ActBatch) -> Result<Acted, PageFault> {
        let fault = self.fault.take();
        if matches!(fault, Some(PageFault::Before)) {
            return Err(PageFault::Before);
        }
        if !self.tabs.contains_key(&tab) {
            return Err(PageFault::Before);
        }
        self.runs = self.runs.saturating_add(1);
        if matches!(fault, Some(PageFault::After)) {
            return Err(PageFault::After);
        }
        let steps = u32::try_from(batch.steps().len()).unwrap_or(u32::MAX);
        Ok(Acted::new(steps, None))
    }

    fn runs(&self) -> u32 {
        self.runs
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use nessa_timer::Moment;

    use crate::lifecycle::TabResidency;
    use crate::page::PageUrl;

    use crate::bridge::{ActBatch, ActStep};

    use super::{
        Acted, Begin, Deadline, DocumentToken, EffectKind, EffectOutcome, EffectPage,
        EffectRequest, EffectSession, Navigated, PageFault, PolicyRevision, RecordingPage, Refusal,
        RequestId, TabActivity, TabActivitySink, TabId, TabView,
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
}

use super::{present_against, PageCapture, ReadResult, ReadShape, ScreenshotResult};

/// What a read attempt became, before it is stored.
pub enum ReadFinish<'a> {
    /// The page was read. The baseline advances only when this is stored as `Ok`.
    Page(&'a PageCapture),
    /// The read did not run.
    Refused(Refusal),
    /// The answer was lost. The baseline stays.
    Unconfirmed,
}

/// Stored reads and the last delivered page of each tab.
#[derive(Debug, Default)]
pub struct ReadMemory {
    baselines: BTreeMap<TabId, PageCapture>,
    settled: BTreeMap<RequestId, EffectRecord<ReadResult>>,
}

impl ReadMemory {
    /// Empty memory.
    pub fn new() -> Self {
        Self::default()
    }

    /// The outcome already stored for `request`, if this id was finished.
    pub fn outcome(&self, request: &RequestId) -> Option<EffectOutcome<ReadResult>> {
        self.settled
            .get(request)
            .map(|record| record.outcome().clone())
    }

    /// The last page delivered as `Ok` for `tab`.
    pub fn baseline(&self, tab: TabId) -> Option<&PageCapture> {
        self.baselines.get(&tab)
    }

    /// Store `attempt` for `request`, or return the outcome already stored.
    ///
    /// A repeat does not change the baseline. A refusal or a lost answer does
    /// not either. Only a newly stored `Ok` replaces that tab's baseline.
    pub fn finish(
        &mut self,
        request: &RequestId,
        tab: TabId,
        document: DocumentToken,
        shape: ReadShape,
        attempt: ReadFinish<'_>,
    ) -> EffectOutcome<ReadResult> {
        if let Some(existing) = self.outcome(request) {
            return existing;
        }
        let (stored, advance) = match attempt {
            ReadFinish::Page(capture) => {
                let body = present_against(document, shape, capture, self.baselines.get(&tab));
                (EffectAttempt::Delivered(body), Some(capture.clone()))
            }
            ReadFinish::Refused(reason) => (EffectAttempt::Refused(reason), None),
            ReadFinish::Unconfirmed => (EffectAttempt::Unconfirmed { ran: false }, None),
        };
        let record = settle(None, request, stored);
        let outcome = record.outcome().clone();
        if matches!(outcome, EffectOutcome::Ok { .. }) {
            if let Some(capture) = advance {
                self.baselines.insert(tab, capture);
            }
        }
        self.settled.insert(request.clone(), record);
        outcome
    }
}

/// What a screenshot attempt became, before it is stored.
pub enum ShotFinish {
    /// The image was taken.
    Image(ScreenshotResult),
    /// The shot did not run.
    Refused(Refusal),
    /// The answer was lost.
    Unconfirmed,
}

/// Stored screenshot outcomes. A repeat returns the stored image and does not take another.
#[derive(Debug, Default)]
pub struct ShotMemory {
    settled: BTreeMap<RequestId, EffectRecord<ScreenshotResult>>,
}

impl ShotMemory {
    /// Empty memory.
    pub fn new() -> Self {
        Self::default()
    }

    /// The outcome already stored for `request`, if this id was finished.
    pub fn outcome(&self, request: &RequestId) -> Option<EffectOutcome<ScreenshotResult>> {
        self.settled
            .get(request)
            .map(|record| record.outcome().clone())
    }

    /// Store `attempt` for `request`, or return the outcome already stored.
    pub fn finish(
        &mut self,
        request: &RequestId,
        attempt: ShotFinish,
    ) -> EffectOutcome<ScreenshotResult> {
        if let Some(existing) = self.settled.get(request) {
            return existing.outcome().clone();
        }
        let stored = match attempt {
            ShotFinish::Image(image) => EffectAttempt::Delivered(image),
            ShotFinish::Refused(reason) => EffectAttempt::Refused(reason),
            ShotFinish::Unconfirmed => EffectAttempt::Unconfirmed { ran: false },
        };
        let record = settle(None, request, stored);
        let outcome = record.outcome().clone();
        self.settled.insert(request.clone(), record);
        outcome
    }
}
