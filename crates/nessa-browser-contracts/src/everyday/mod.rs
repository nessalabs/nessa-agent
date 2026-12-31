//! History, downloads, per-site permission answers, and the search engine.
//!
//! ```text
//! address field ──SearchEngineConfig──▶ one http(s) template with %s
//! back / forward ──HistoryStore──▶ the stack, including the current entry
//! download ──DownloadRegistry──▶ saved once, or failed and not listed as saved
//! prompt ──SitePermissionStore──▶ one answer per origin and prompt
//! trackpad ──GestureDesk──▶ the page's gesture, or the window's swipe
//! visited page ──Journal──▶ the history list and address suggestions
//! view history ──Trail──▶ the tab's pages one way, nearest first
//! ```

mod download;
mod gesture;
mod history;
mod journal;
mod permission;
mod search;
mod trail;

#[cfg(any(test, feature = "test-doubles"))]
pub use download::FakeDownloadRegistry;
pub use download::{
    DownloadHandoff, DownloadId, DownloadRecord, DownloadRegistry, HandoffError, Recorded,
    SavedDownload,
};
pub use gesture::{Ask, Fingers, GestureDesk, Hold, Judged, PageAnswer, Stroke, Told};
#[cfg(any(test, feature = "test-doubles"))]
pub use history::FakeHistoryStore;
pub use history::{History, HistoryStack, HistoryStore};
pub use journal::{Found, Journal, Listed, VisitRowWire, VisitWire, MAX_VISITS, PAGE};
#[cfg(any(test, feature = "test-doubles"))]
pub use permission::FakeSitePermissions;
pub use permission::{PermissionAnswer, SiteOrigin, SitePermissionStore, SitePrompt};
#[cfg(any(test, feature = "test-doubles"))]
pub use search::FakeSearchEngines;
pub use search::{SearchEngine, SearchEngineConfig, SearchError, SearchTemplate};

pub use trail::{SwipeWay, Trail, TrailPage, TrailPlace, ViewEntry, ViewHistory};

#[cfg(test)]
mod gesture_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trail_tests;
