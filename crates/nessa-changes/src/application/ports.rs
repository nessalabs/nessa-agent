use crate::domain::{ChangeVersion, ChangedStatus, GuideOutline, ObjectFormat, ObjectId, RepoPath};
use serde_json::Value;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

/// Why git could not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceError {
    /// No git, or one older than 2.44.
    GitUnavailable,
    /// Git ran and failed; its first line of stderr.
    GitFailed(String),
}

pub type ChangesFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, SourceError>> + Send + 'a>>;

/// A repository's top folder and how it names objects.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RepositoryRoot {
    pub root: PathBuf,
    pub format: ObjectFormat,
}

/// What a folder is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    FolderMissing,
    NotRepository,
    Repository(RepositoryRoot),
}

/// The repository's name, branch and base, as a listing reads them first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseFacts {
    pub name: String,
    pub branch: Option<String>,
    pub base_ref: Option<String>,
    pub base_commit: Option<ObjectId>,
}

/// What the working tree holds at a tracked changed path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeKind {
    File,
    Gitlink,
    Deleted,
}

/// One row of `git diff --raw --numstat` against the base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedRow {
    pub path: RepoPath,
    pub old_path: Option<RepoPath>,
    pub status: ChangedStatus,
    pub additions: u64,
    pub deletions: u64,
    pub binary: bool,
    pub old_blob: Option<ObjectId>,
    pub kind: WorktreeKind,
    /// git's modes for the two sides, `0` for an absent side.
    pub old_mode: u32,
    pub new_mode: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntrackedPath {
    pub path: RepoPath,
    /// An untracked folder that is a repository of its own.
    pub nested_repository: bool,
    /// The mode git would give it: `100644`, `100755`, `120000` or
    /// `160000`.
    pub mode: u32,
}

/// Untracked paths `.gitignore` keeps, at most as many as asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Untracked {
    pub paths: Vec<UntrackedPath>,
    /// There were more than were read.
    pub more: bool,
    /// A path was left out because it is not one `RepoPath` can name.
    pub left_out: bool,
}

/// The tracked rows, and whether a path was left out because it is not one
/// `RepoPath` can name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tracked {
    pub rows: Vec<TrackedRow>,
    pub left_out: bool,
}

/// What is at a path in the working tree now. A symlink's bytes are its
/// link text, never what it points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeRead {
    Bytes(Vec<u8>),
    TooLarge { size: u64, modified: u64 },
    Commit(Option<ObjectId>),
    Missing,
}

/// A blob of the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobRead {
    Bytes(Vec<u8>),
    TooLarge,
    /// The object is there and is not a blob: a submodule's commit.
    NotBlob,
    Missing,
}

/// Read-only git and file reads of one repository. Nothing it does writes
/// into the repository.
pub trait RepositoryReader: Send + Sync {
    fn open<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Opened>;
    fn base<'a>(&'a self, repository: &'a RepositoryRoot) -> ChangesFuture<'a, BaseFacts>;
    fn tracked<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        base: Option<&'a ObjectId>,
    ) -> ChangesFuture<'a, Tracked>;
    fn untracked<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        most: usize,
    ) -> ChangesFuture<'a, Untracked>;
    fn worktree<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        path: &'a RepoPath,
        most: u64,
    ) -> ChangesFuture<'a, WorktreeRead>;
    /// The blob id of what is at `path` now, however large: the file's
    /// bytes, or a symlink's link text. `None` when nothing hashable is
    /// there.
    fn hash<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        path: &'a RepoPath,
    ) -> ChangesFuture<'a, Option<ObjectId>>;
    fn blob<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        id: &'a ObjectId,
        most: u64,
    ) -> ChangesFuture<'a, BlobRead>;
}

/// A guide as it is kept: the wire JSON, the version it was checked
/// against, and the conversation whose agent or owner wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredGuide {
    pub version: ChangeVersion,
    pub guide: Value,
    pub conversation: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    Unavailable,
}

pub type StoreFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, StoreError>> + Send + 'a>>;

/// One guide per repository root, latest wins.
pub trait GuideStore: Send + Sync {
    fn guide<'a>(&'a self, root: &'a Path) -> StoreFuture<'a, Option<StoredGuide>>;
    fn put<'a>(&'a self, root: &'a Path, guide: StoredGuide) -> StoreFuture<'a, ()>;
    /// Drop every guide `conversation` wrote.
    fn forget_written_by<'a>(&'a self, conversation: &'a str) -> StoreFuture<'a, ()>;
}

/// Whether a guide fits the product schema's `ChangeGuide`, every text
/// bound included.
pub trait GuideShape: Send + Sync {
    fn accepts(&self, guide: &Value) -> bool;
    fn outline(&self, guide: &Value) -> Option<GuideOutline>;
}
