//! History, downloads, per-site permission answers, and the search engine.
//!
//! ```text
//! address field ──SearchEngineConfig──▶ one http(s) template with %s
//! back / forward ──HistoryStore──▶ the stack, including the current entry
//! download ──DownloadRegistry──▶ saved once, or failed and not listed as saved
//! prompt ──SitePermissionStore──▶ one answer per origin and prompt
//! ```

mod download;
mod history;
mod permission;
mod search;

#[cfg(any(test, feature = "test-doubles"))]
pub use download::FakeDownloadRegistry;
pub use download::{
    DownloadHandoff, DownloadId, DownloadRecord, DownloadRegistry, HandoffError, Recorded,
    SavedDownload,
};
#[cfg(any(test, feature = "test-doubles"))]
pub use history::FakeHistoryStore;
pub use history::{History, HistoryStack, HistoryStore};
#[cfg(any(test, feature = "test-doubles"))]
pub use permission::FakeSitePermissions;
pub use permission::{PermissionAnswer, SiteOrigin, SitePermissionStore, SitePrompt};
#[cfg(any(test, feature = "test-doubles"))]
pub use search::FakeSearchEngines;
pub use search::{SearchEngine, SearchEngineConfig, SearchError, SearchTemplate};

#[cfg(test)]
mod tests;
