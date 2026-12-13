//! An in-memory bridge.
//!
//! It admits a call through [`admission`], stores the outcome through
//! [`settle`], and does not run a page. A programmed loss reports
//! `Unconfirmed` after the effect has been recorded once.

use std::collections::BTreeMap;

use super::read::{present_against, present_read, PageCapture};
use super::{
    admission, admission_tab, admission_timed, settle, ActBatch, Acted, Admission,
    BrowserBridgeHost, EffectAttempt, EffectCall, EffectOutcome, EffectRecord, Navigated,
    OpenedTab, ReadResult, ReadShape, Refusal, ScreenshotResult, ScreenshotScale, TabSummary,
    TabView, TimedCall, WindowPublicationBrowserTabs,
};
use crate::caps::MAX_PUBLISHED_TABS;
use crate::identity::{DocumentToken, RequestId, TabId};
use crate::lifecycle::TabResidency;
use crate::page::{PageUrl, PublishedSite};

#[derive(Debug)]
struct Slot {
    residency: TabResidency,
    document: DocumentToken,
    title: String,
    site: Option<PublishedSite>,
    text: String,
    elements: Vec<super::AccessibilityElement>,
    shot: Option<ScreenshotResult>,
    last_read: Option<String>,
    last_elements: Option<Vec<super::AccessibilityElement>>,
}

impl Slot {
    fn live(document: DocumentToken, title: &str) -> Self {
        Self {
            residency: TabResidency::Live,
            document,
            title: title.to_string(),
            site: None,
            text: String::new(),
            elements: Vec::new(),
            shot: None,
            last_read: None,
            last_elements: None,
        }
    }
}

#[derive(Debug)]
enum Stored {
    Read(EffectRecord<ReadResult>),
    Shot(EffectRecord<ScreenshotResult>),
    Navigate(EffectRecord<Navigated>),
    Act(EffectRecord<Acted>),
    Open(EffectRecord<OpenedTab>),
    Switch(EffectRecord<()>),
    Close(EffectRecord<()>),
}

fn conflict<T>(request: &RequestId) -> EffectOutcome<T> {
    EffectOutcome::Refused {
        request: request.clone(),
        reason: Refusal::RequestConflict,
    }
}

macro_rules! recall {
    ($self:ident, $request:expr, $variant:ident) => {
        match $self.ledger.get($request) {
            Some(Stored::$variant(record)) => return record.outcome().clone(),
            Some(_) => return conflict($request),
            None => {}
        }
    };
}

/// In-memory bridge host.
#[derive(Debug)]
pub struct FakeBridgeHost {
    tabs: BTreeMap<TabId, Slot>,
    active: Option<TabId>,
    ledger: BTreeMap<RequestId, Stored>,
    runs: u32,
    lose_next: bool,
    next_tab: u64,
    next_document: u64,
}

impl Default for FakeBridgeHost {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeBridgeHost {
    /// An empty bridge.
    pub fn new() -> Self {
        Self {
            tabs: BTreeMap::new(),
            active: None,
            ledger: BTreeMap::new(),
            runs: 0,
            lose_next: false,
            next_tab: 1,
            next_document: 1,
        }
    }

    /// How many effects have run. A resend does not increase this.
    pub fn runs(&self) -> u32 {
        self.runs
    }

    /// The next admitted effect that would have been delivered is reported unconfirmed.
    ///
    /// The effect still runs once. A refusal or a passed deadline does not consume this.
    pub fn lose_next_answer(&mut self) {
        self.lose_next = true;
    }

    /// Insert a live tab with the document token the test will approve.
    pub fn insert_live(&mut self, tab: TabId, document: DocumentToken, site: PublishedSite) {
        let mut slot = Slot::live(document, "Tab");
        slot.site = Some(site);
        self.tabs.insert(tab, slot);
        self.next_tab = self.next_tab.max(tab.number().saturating_add(1));
        self.next_document = self.next_document.max(document.number().saturating_add(1));
        if self.active.is_none() {
            self.active = Some(tab);
        }
    }

    /// Replace the page text and elements used by a later read.
    pub fn set_page(
        &mut self,
        tab: TabId,
        text: &str,
        elements: Vec<super::AccessibilityElement>,
    ) -> bool {
        let Some(slot) = self.tabs.get_mut(&tab) else {
            return false;
        };
        slot.text = text.to_string();
        slot.elements = elements;
        true
    }

    /// Replace the screenshot a later call returns.
    pub fn set_screenshot(&mut self, tab: TabId, shot: ScreenshotResult) -> bool {
        let Some(slot) = self.tabs.get_mut(&tab) else {
            return false;
        };
        slot.shot = Some(shot);
        true
    }

    /// The document token of `tab`.
    pub fn document(&self, tab: TabId) -> Option<DocumentToken> {
        self.tabs.get(&tab).map(|slot| slot.document)
    }

    fn mint_document(&mut self) -> DocumentToken {
        let token = DocumentToken::from_number(self.next_document);
        self.next_document += 1;
        token
    }

    fn view(&self, tab: TabId) -> Option<TabView> {
        self.tabs.get(&tab).map(|slot| TabView {
            residency: slot.residency,
            document: slot.document,
        })
    }

    fn finish<T: Clone>(
        &mut self,
        request: &RequestId,
        attempt: EffectAttempt<T>,
        wrap: impl FnOnce(EffectRecord<T>) -> Stored,
    ) -> EffectOutcome<T> {
        let record = settle(None, request, attempt);
        let outcome = record.outcome().clone();
        self.ledger.insert(request.clone(), wrap(record));
        outcome
    }

    fn take_loss(&mut self) -> bool {
        let lose = self.lose_next;
        if lose {
            self.lose_next = false;
        }
        lose
    }

    fn after_run<T: Clone>(
        &mut self,
        request: &RequestId,
        body: T,
        wrap: impl FnOnce(EffectRecord<T>) -> Stored,
    ) -> EffectOutcome<T> {
        self.runs += 1;
        if self.take_loss() {
            self.finish(request, EffectAttempt::Unconfirmed { ran: true }, wrap)
        } else {
            self.finish(request, EffectAttempt::Delivered(body), wrap)
        }
    }

    fn stop<T: Clone>(
        &mut self,
        request: &RequestId,
        admission: Admission,
        wrap: impl FnOnce(EffectRecord<T>) -> Stored,
    ) -> Option<EffectOutcome<T>> {
        let attempt = match admission {
            Admission::Proceed => return None,
            Admission::Expired => EffectAttempt::Unconfirmed { ran: false },
            Admission::Refuse(reason) => EffectAttempt::Refused(reason),
        };
        Some(self.finish(request, attempt, wrap))
    }
}

impl BrowserBridgeHost for FakeBridgeHost {
    fn list_tabs(&self) -> WindowPublicationBrowserTabs {
        let open: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|(_, slot)| slot.residency != TabResidency::Closed)
            .map(|(id, _)| *id)
            .collect();
        let total = open.len();
        let mut kept: Vec<TabId> = open.iter().copied().take(MAX_PUBLISHED_TABS).collect();
        if let Some(active) = self.active {
            if open.contains(&active) && !kept.contains(&active) {
                kept.pop();
                kept.push(active);
                kept.sort();
            }
        }
        let active = self.active.filter(|id| kept.contains(id));
        let tabs = kept
            .iter()
            .map(|id| {
                let slot = self.tabs.get(id).expect("open tab");
                TabSummary::new(*id, &slot.title, slot.site.clone()).expect("stored title")
            })
            .collect();
        let omitted = total.saturating_sub(kept.len());
        WindowPublicationBrowserTabs::try_new(tabs, omitted, active).expect("publication fits")
    }

    fn read_doc(&mut self, call: &EffectCall, shape: ReadShape) -> EffectOutcome<ReadResult> {
        recall!(self, call.request(), Read);
        let admission = admission(call, self.view(call.tab()).as_ref());
        if let Some(outcome) = self.stop(call.request(), admission, Stored::Read) {
            return outcome;
        }
        let tab = call.tab();
        let slot = self.tabs.get(&tab).expect("admitted tab");
        let source = slot.text.clone();
        let source_elements = slot.elements.clone();
        let capture = PageCapture {
            text: source.clone(),
            elements: source_elements.clone(),
            text_omitted: 0,
            elements_omitted: 0,
        };
        let prior = match (&slot.last_read, &slot.last_elements) {
            (Some(text), Some(elements)) => Some(PageCapture {
                text: text.clone(),
                elements: elements.clone(),
                text_omitted: 0,
                elements_omitted: 0,
            }),
            _ => None,
        };
        let body = present_against(slot.document, shape, &capture, prior.as_ref());
        let outcome = self.after_run(call.request(), body, Stored::Read);
        if matches!(outcome, EffectOutcome::Ok { .. }) {
            let slot = self.tabs.get_mut(&tab).expect("admitted tab");
            slot.last_read = Some(source);
            slot.last_elements = Some(source_elements);
        }
        outcome
    }

    fn screenshot(&mut self, call: &EffectCall) -> EffectOutcome<ScreenshotResult> {
        recall!(self, call.request(), Shot);
        let admission = admission(call, self.view(call.tab()).as_ref());
        if let Some(outcome) = self.stop(call.request(), admission, Stored::Shot) {
            return outcome;
        }
        let body = self
            .tabs
            .get(&call.tab())
            .and_then(|slot| slot.shot.clone())
            .unwrap_or_else(placeholder_shot);
        self.after_run(call.request(), body, Stored::Shot)
    }

    fn navigate(&mut self, call: &EffectCall, destination: &PageUrl) -> EffectOutcome<Navigated> {
        recall!(self, call.request(), Navigate);
        let admission = admission(call, self.view(call.tab()).as_ref());
        if let Some(outcome) = self.stop(call.request(), admission, Stored::Navigate) {
            return outcome;
        }
        let document = self.mint_document();
        let site = PublishedSite::from_page(destination);
        let tab = call.tab();
        let slot = self.tabs.get_mut(&tab).expect("admitted tab");
        slot.document = document;
        slot.site = Some(site.clone());
        let body = Navigated::new(tab, document, site);
        self.after_run(call.request(), body, Stored::Navigate)
    }

    fn act(&mut self, call: &EffectCall, batch: &ActBatch) -> EffectOutcome<Acted> {
        recall!(self, call.request(), Act);
        let admission = admission(call, self.view(call.tab()).as_ref());
        if let Some(outcome) = self.stop(call.request(), admission, Stored::Act) {
            return outcome;
        }
        let tab = call.tab();
        let slot = self.tabs.get(&tab).expect("admitted tab");
        let read = batch
            .read_after()
            .then(|| present_read(slot.document, ReadShape::Page, &slot.text, &slot.elements));
        let body = Acted::new(
            u32::try_from(batch.steps().len()).expect("an admitted batch fits in u32"),
            read,
        );
        self.after_run(call.request(), body, Stored::Act)
    }

    fn open_tab(&mut self, call: &TimedCall) -> EffectOutcome<OpenedTab> {
        recall!(self, call.request(), Open);
        let admission = admission_timed(call);
        if let Some(outcome) = self.stop(call.request(), admission, Stored::Open) {
            return outcome;
        }
        let tab = TabId::from_number(self.next_tab);
        self.next_tab += 1;
        let document = self.mint_document();
        self.tabs.insert(tab, Slot::live(document, "New tab"));
        if self.active.is_none() {
            self.active = Some(tab);
        }
        self.after_run(call.request(), OpenedTab::new(tab, document), Stored::Open)
    }

    fn switch_tab(&mut self, call: &TimedCall, tab: TabId) -> EffectOutcome<()> {
        recall!(self, call.request(), Switch);
        let admission = admission_tab(call, self.view(tab).as_ref(), true);
        if let Some(outcome) = self.stop(call.request(), admission, Stored::Switch) {
            return outcome;
        }
        self.active = Some(tab);
        self.after_run(call.request(), (), Stored::Switch)
    }

    fn close_tab(&mut self, call: &TimedCall, tab: TabId) -> EffectOutcome<()> {
        recall!(self, call.request(), Close);
        let admission = admission_tab(call, self.view(tab).as_ref(), true);
        if let Some(outcome) = self.stop(call.request(), admission, Stored::Close) {
            return outcome;
        }
        if let Some(slot) = self.tabs.get_mut(&tab) {
            slot.residency = TabResidency::Closed;
        }
        if self.active == Some(tab) {
            self.active = None;
        }
        self.after_run(call.request(), (), Stored::Close)
    }
}

fn placeholder_shot() -> ScreenshotResult {
    let scale = ScreenshotScale::per_mille(1000).expect("full scale");
    ScreenshotResult::try_new(vec![1], 1, 1, scale).expect("placeholder fits")
}
