//! Use cases over a repository: list its change, read one file's two
//! sides, and read or write its guide.
//!
//! ```text
//! ChangesService ──> Listings (one run per root) ──> RepositoryReader (port)
//!        │
//!        ├──> GuideShape (port, the schema)    ├──> GuideStore (port)
//!        └──> domain: Listing, GuideOutline checks
//! ```
//!
//! An arrow means "calls". The service owns the order: a guide writer takes
//! the root's guide lock, waits for a listing that starts after it, checks,
//! stores, and only then lets go (`docs/state/services/gateway/change-listing.md`).
mod listings;
mod outline;
mod ports;
mod service;
pub mod wire;

pub use listings::Listings;
pub use outline::outline;
pub use ports::{
    BaseFacts, BlobRead, ChangesFuture, GuideShape, GuideStore, Opened, RepositoryReader,
    RepositoryRoot, SourceError, StoreError, StoreFuture, StoredGuide, TrackedRow, Untracked,
    UntrackedPath, WorktreeKind, WorktreeRead,
};
pub use service::{
    ChangesError, ChangesRead, ChangesService, FileAnswer, FileRequest, FileSide, ReadyChange,
    KEPT_LISTINGS, KEPT_LISTINGS_TOTAL, KEPT_LISTING_IDLE, MAX_FILE_RANGE_BYTES,
};
