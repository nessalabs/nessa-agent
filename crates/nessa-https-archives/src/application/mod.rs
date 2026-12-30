mod archive_source;
mod pinned;

pub use archive_source::{ArchiveSource, GoesOn, SourceFailure, StagedArchive};
pub use pinned::{download_pinned, is_file_exactly, Pin, PinnedFailure};
