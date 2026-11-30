//! What a change is, with no git, files or JSON in it.
//!
//! ```text
//! blob ── ObjectId, blob_id ──┐
//!                             ├──> listing ── Listing, ChangeVersion ──> guide ── GuideOutline checks
//! path ── RepoPath ───────────┘
//! ```
//!
//! An arrow means "is built from". `listing` owns the version: nothing else
//! hashes rows. `guide` owns every check of a guide that needs no file, and
//! `check_range` for the one that needs a file's line count.
mod blob;
mod guide;
mod listing;
mod path;
mod text;

pub use blob::{blob_id, BlobHasher, ObjectFormat, ObjectId};
pub use guide::{
    check_range, GuideOutline, GuideRef, GuideRefusal, RangeCheck, SequenceOutline, Side,
    MAX_GUIDE_BYTES, MAX_GUIDE_PARTS, MAX_MISSING_NAMED, MIN_GUIDE_PARTS,
};
pub use listing::{
    ChangeVersion, ChangedFile, ChangedStatus, Listing, NewSide, Totals, MAX_LISTED_FILES,
    GITLINK_MODE, MAX_PATH_BYTES, MAX_UNTRACKED_FILES,
};
pub use path::RepoPath;
pub use text::{is_binary, line_count, MAX_HASHED_BYTES, MAX_TEXT_BYTES};
