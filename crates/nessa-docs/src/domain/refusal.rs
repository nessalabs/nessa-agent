use nessa_docs_core::edits::EditRefusal;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoRoom {
    Versions,
    Storage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocRefusal {
    NotFound,
    NotADocument,
    ReadOnly,
    MissingChanges,
    InvalidChange,
    TooLarge,
    Full,
    Ended,
    NoRoom(NoRoom),
    SavedWithoutVersion,
    Stale,
    ReplaceRequired,
    RequestConflict,
    ThreadGone,
    Edit(EditRefusal),
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionEnd {
    AccessEnded,
    Removed,
    Behind,
    Reload,
    Left,
}
