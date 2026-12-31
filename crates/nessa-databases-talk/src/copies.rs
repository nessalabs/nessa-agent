use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotCopied {
    InUse,
    TooLarge,
    TooSlow,
    NoRoom,
    NotThere,
    ServerOff,
    NotAllowed,
    NoProgram,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SqliteFiles {
    pub paths: Vec<String>,
    pub is_all: bool,
}

#[async_trait]
pub trait ProjectDatabases: Send + Sync {
    async fn of(&self, project: &Path, longest: Duration) -> Result<SqliteFiles, NotCopied>;
    async fn copy(
        &self,
        project: &Path,
        path: &str,
        to: &Path,
        longest: Duration,
    ) -> Result<(), NotCopied>;
    async fn put_back(
        &self,
        worktree: &Path,
        path: &str,
        from: &Path,
        longest: Duration,
    ) -> Result<(), NotCopied>;
}

#[async_trait]
pub trait ServerDatabases: Send + Sync {
    async fn copy(
        &self,
        project: &Path,
        source: &str,
        name: &str,
        may_replace: bool,
        longest: Duration,
    ) -> Result<(), NotCopied>;
    async fn remove(
        &self,
        project: &Path,
        source: &str,
        at: (&str, &str),
        name: &str,
        longest: Duration,
    ) -> Result<(), NotCopied>;
}
