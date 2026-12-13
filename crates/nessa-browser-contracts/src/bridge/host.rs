//! The bridge the P4 reads and the P5 effects call.

use crate::identity::{DocumentToken, TabId};
use crate::page::{PageUrl, PublishedSite};

use super::{
    ActBatch, EffectCall, EffectOutcome, ReadResult, ReadShape, ScreenshotResult, TimedCall,
    WindowPublicationBrowserTabs,
};

/// What a successful navigation published. The site has no query and no fragment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Navigated {
    tab: TabId,
    document: DocumentToken,
    site: PublishedSite,
}

impl Navigated {
    /// A committed navigation.
    pub fn new(tab: TabId, document: DocumentToken, site: PublishedSite) -> Self {
        Self {
            tab,
            document,
            site,
        }
    }

    /// The tab that navigated.
    pub fn tab(&self) -> TabId {
        self.tab
    }

    /// The document token committed by the navigation.
    pub fn document(&self) -> DocumentToken {
        self.document
    }

    /// The site, without the page's query or fragment.
    pub fn site(&self) -> &PublishedSite {
        &self.site
    }
}

/// What a successful act reports.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Acted {
    steps: u32,
    read: Option<ReadResult>,
}

impl Acted {
    /// Build the act result. `read` is present only when the batch asked for one.
    pub fn new(steps: u32, read: Option<ReadResult>) -> Self {
        Self { steps, read }
    }

    /// How many steps were accepted.
    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// The read taken after the steps, when the batch asked for one.
    pub fn read(&self) -> Option<&ReadResult> {
        self.read.as_ref()
    }
}

/// A tab opened by an effect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenedTab {
    tab: TabId,
    document: DocumentToken,
}

impl OpenedTab {
    /// A tab the effect opened.
    pub fn new(tab: TabId, document: DocumentToken) -> Self {
        Self { tab, document }
    }

    /// The new tab id.
    pub fn tab(&self) -> TabId {
        self.tab
    }

    /// The new tab's document token.
    pub fn document(&self) -> DocumentToken {
        self.document
    }
}

/// Reads and effects on the in-app browser.
///
/// Each effect takes a [`crate::identity::RequestId`]. The same id returns the
/// stored outcome and does not run again.
pub trait BrowserBridgeHost: Send {
    /// Every non-closed tab the window publishes, with a remainder count when the list is capped.
    fn list_tabs(&self) -> WindowPublicationBrowserTabs;

    /// Read the approved document.
    fn read_doc(&mut self, call: &EffectCall, shape: ReadShape) -> EffectOutcome<ReadResult>;

    /// Screenshot the approved document.
    fn screenshot(&mut self, call: &EffectCall) -> EffectOutcome<ScreenshotResult>;

    /// Navigate the tab. A committed navigation mints a new document token.
    fn navigate(&mut self, call: &EffectCall, destination: &PageUrl) -> EffectOutcome<Navigated>;

    /// Run an act batch on the approved document.
    fn act(&mut self, call: &EffectCall, batch: &ActBatch) -> EffectOutcome<Acted>;

    /// Open a tab.
    fn open_tab(&mut self, call: &TimedCall) -> EffectOutcome<OpenedTab>;

    /// Make `tab` the front tab.
    fn switch_tab(&mut self, call: &TimedCall, tab: TabId) -> EffectOutcome<()>;

    /// Close `tab`.
    fn close_tab(&mut self, call: &TimedCall, tab: TabId) -> EffectOutcome<()>;
}
