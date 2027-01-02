use crate::domain::{
    ChangeVersion, ChangedStatus, GuideOutline, ObjectFormat, ObjectId, Push, PushCommand, RepoPath,
};
use serde_json::Value;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceError {
    GitUnavailable,
    GitFailed(String),
}

pub type ChangesFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, SourceError>> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RepositoryRoot {
    pub root: PathBuf,
    pub format: ObjectFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    FolderMissing,
    NotRepository,
    Repository(RepositoryRoot),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ComparedWith {
    pub branch: String,
    pub base: ObjectId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseFacts {
    pub name: String,
    pub branch: Option<String>,
    pub base_ref: Option<String>,
    pub base_commit: Option<ObjectId>,
    pub github: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeKind {
    File,
    Gitlink,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedRow {
    pub path: RepoPath,
    pub old_path: Option<RepoPath>,
    pub status: ChangedStatus,
    pub additions: u64,
    pub deletions: u64,
    pub binary: bool,
    pub old_blob: Option<ObjectId>,
    pub new_blob: Option<ObjectId>,
    pub kind: WorktreeKind,
    pub old_mode: u32,
    pub new_mode: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntrackedPath {
    pub path: RepoPath,
    pub nested_repository: bool,
    pub mode: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Untracked {
    pub paths: Vec<UntrackedPath>,
    pub more: bool,
    pub left_out: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tracked {
    pub rows: Vec<TrackedRow>,
    pub left_out: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeRead {
    Bytes(Vec<u8>),
    TooLarge { size: u64, modified: u64 },
    Commit(Option<ObjectId>),
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobRead {
    Bytes(Vec<u8>),
    TooLarge,
    NotBlob,
    Missing,
}

pub trait RepositoryReader: Send + Sync {
    fn resolve<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Option<PathBuf>>;
    fn open<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Opened>;
    fn base<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        with: Option<&'a ComparedWith>,
    ) -> ChangesFuture<'a, BaseFacts>;
    fn push<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        command: &'a PushCommand,
    ) -> ChangesFuture<'a, Option<Push>>;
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

pub trait GuideStore: Send + Sync {
    fn guide<'a>(&'a self, root: &'a Path) -> StoreFuture<'a, Option<StoredGuide>>;
    fn put<'a>(&'a self, root: &'a Path, guide: StoredGuide) -> StoreFuture<'a, ()>;
    fn forget_written_by<'a>(&'a self, conversation: &'a str) -> StoreFuture<'a, ()>;
}

pub trait GuideShape: Send + Sync {
    fn accepts(&self, guide: &Value) -> bool;
    fn outline(&self, guide: &Value) -> Option<GuideOutline>;
}
