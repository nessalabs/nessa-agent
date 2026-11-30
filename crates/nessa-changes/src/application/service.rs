use super::listings::Listings;
use super::outline::outline;
use super::ports::{
    BaseFacts, BlobRead, GuideShape, GuideStore, Opened, RepositoryReader, RepositoryRoot,
    SourceError, StoredGuide, WorktreeKind, WorktreeRead,
};
use crate::domain::{
    blob_id, check_range, is_binary, line_count, ChangeVersion, ChangedFile, ChangedStatus,
    GuideRefusal, Listing, NewSide, ObjectId, RangeCheck, RepoPath, Side, MAX_HASHED_BYTES,
    MAX_LISTED_FILES, MAX_TEXT_BYTES, MAX_UNTRACKED_FILES,
};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Why a changes call was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangesError {
    InvalidRequest(String),
    GitUnavailable,
    GitFailed(String),
    Guide(GuideRefusal),
    /// The folder is not in a repository, so there is no listing to name.
    Unavailable,
    StoreUnavailable,
}

impl From<SourceError> for ChangesError {
    fn from(error: SourceError) -> Self {
        match error {
            SourceError::GitUnavailable => Self::GitUnavailable,
            SourceError::GitFailed(line) => Self::GitFailed(line),
        }
    }
}

/// A listing with the repository it is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyChange {
    pub root: PathBuf,
    pub repository: BaseFacts,
    pub listing: Listing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangesRead {
    Ready(Arc<ReadyChange>),
    NotRepository,
    FolderMissing,
}

/// One file's sides, as `changes.file` asks for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRequest {
    pub path: String,
    pub old_blob: Option<String>,
    pub new_blob: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileAnswer {
    Ready {
        old_text: Option<String>,
        new_text: Option<String>,
    },
    Binary,
    TooLarge {
        limit: u64,
    },
    Changed,
}

type Listed = Result<Arc<ReadyChange>, SourceError>;

/// Read-only change review of the repository that holds a folder.
pub struct ChangesService {
    reader: Arc<dyn RepositoryReader>,
    guides: Arc<dyn GuideStore>,
    shape: Arc<dyn GuideShape>,
    listings: Listings<RepositoryRoot, Listed>,
    guide_locks: Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>,
}

impl ChangesService {
    /// How many changes requests a gateway runs git for at once.
    pub const CONCURRENT_READS: usize = 4;

    pub fn new(
        reader: Arc<dyn RepositoryReader>,
        guides: Arc<dyn GuideStore>,
        shape: Arc<dyn GuideShape>,
    ) -> Self {
        Self {
            reader,
            guides,
            shape,
            listings: Listings::default(),
            guide_locks: Mutex::new(HashMap::new()),
        }
    }

    /// The change of the repository that holds `folder`, from a listing that
    /// started after this call.
    pub async fn read(&self, folder: &Path) -> Result<ChangesRead, ChangesError> {
        match self.reader.open(folder).await? {
            Opened::FolderMissing => Ok(ChangesRead::FolderMissing),
            Opened::NotRepository => Ok(ChangesRead::NotRepository),
            Opened::Repository(repository) => {
                Ok(ChangesRead::Ready(self.listed(repository).await?))
            }
        }
    }

    async fn listed(&self, repository: RepositoryRoot) -> Result<Arc<ReadyChange>, ChangesError> {
        let reader = self.reader.clone();
        let key = repository.clone();
        let answer = self
            .listings
            .join(key, move || {
                let reader = reader.clone();
                let repository = repository.clone();
                async move { list(reader.as_ref(), &repository).await.map(Arc::new) }
            })
            .await
            .ok_or_else(|| ChangesError::GitFailed("the listing stopped".into()))?;
        Ok(answer?)
    }

    /// One file's two sides. One read and one hash, never a listing: when
    /// the file no longer hashes to `new_blob`, or `old_blob` is gone, the
    /// answer is `Changed`.
    pub async fn file(
        &self,
        folder: &Path,
        request: FileRequest,
    ) -> Result<FileAnswer, ChangesError> {
        let path = RepoPath::parse(&request.path)
            .ok_or_else(|| ChangesError::InvalidRequest("path".into()))?;
        let blob = |text: Option<String>| match text {
            None => Ok(None),
            Some(text) => ObjectId::parse(&text)
                .map(Some)
                .ok_or_else(|| ChangesError::InvalidRequest("blob".into())),
        };
        let (old_blob, new_blob) = (blob(request.old_blob)?, blob(request.new_blob)?);
        let Opened::Repository(repository) = self.reader.open(folder).await? else {
            return Err(ChangesError::Unavailable);
        };
        let read = self
            .reader
            .worktree(&repository, &path, MAX_HASHED_BYTES)
            .await?;
        let new = match (&new_blob, read) {
            (None, WorktreeRead::Missing) => Held::None,
            (None, WorktreeRead::TooLarge { .. }) => Held::TooLarge,
            (None, WorktreeRead::Commit(None)) => return Ok(FileAnswer::Binary),
            (None, _) => return Ok(FileAnswer::Changed),
            (Some(id), WorktreeRead::Bytes(bytes)) if blob_id(repository.format, &bytes) == *id => {
                if bytes.len() as u64 > MAX_TEXT_BYTES {
                    Held::TooLarge
                } else {
                    Held::Bytes(bytes)
                }
            }
            (Some(id), WorktreeRead::Commit(Some(commit))) if commit == *id => {
                return Ok(FileAnswer::Binary)
            }
            (Some(id), WorktreeRead::TooLarge { .. }) => {
                if self.reader.hash(&repository, &path).await?.as_ref() == Some(id) {
                    Held::TooLarge
                } else {
                    return Ok(FileAnswer::Changed);
                }
            }
            (Some(_), _) => return Ok(FileAnswer::Changed),
        };
        let old = match &old_blob {
            None => Held::None,
            Some(id) => match self.reader.blob(&repository, id, MAX_TEXT_BYTES).await? {
                BlobRead::Missing => return Ok(FileAnswer::Changed),
                BlobRead::TooLarge => Held::TooLarge,
                BlobRead::Bytes(bytes) => Held::Bytes(bytes),
            },
        };
        Ok(answer(old, new))
    }

    /// The guide kept for the repository that holds `folder`, if any.
    /// `None` when the folder is in no repository; else its root and the
    /// guide kept for it, if any.
    pub async fn guide(
        &self,
        folder: &Path,
    ) -> Result<Option<(PathBuf, Option<StoredGuide>)>, ChangesError> {
        let Opened::Repository(repository) = self.reader.open(folder).await? else {
            return Ok(None);
        };
        let kept = self
            .guides
            .guide(&repository.root)
            .await
            .map_err(|_| ChangesError::StoreUnavailable)?;
        Ok(Some((repository.root, kept)))
    }

    /// Check `guide` against a listing that started after this call, and
    /// keep it for the repository's root when it passes. `conversation` is
    /// who wrote it.
    pub async fn set_guide(
        &self,
        folder: &Path,
        conversation: &str,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesError> {
        let written_for = ChangeVersion::parse(version)
            .ok_or_else(|| ChangesError::InvalidRequest("version".into()))?;
        let shown = outline(&guide)
            .ok_or_else(|| ChangesError::InvalidRequest("guide is not a ChangeGuide".into()))?;
        shown.check_shape().map_err(ChangesError::Guide)?;
        if !self.shape.accepts(&guide) {
            return Err(ChangesError::InvalidRequest(
                "guide is outside the ChangeGuide schema's bounds".into(),
            ));
        }
        let repository = match self.reader.open(folder).await? {
            Opened::Repository(repository) => repository,
            Opened::NotRepository | Opened::FolderMissing => return Err(ChangesError::Unavailable),
        };
        let lock = self.guide_lock(&repository.root);
        let _held = lock.lock().await;
        let ready = self.listed(repository.clone()).await?;
        let ranges = shown
            .check_against(&written_for, &ready.listing)
            .map_err(ChangesError::Guide)?;
        for range in &ranges {
            let lines = self.lines(&repository, &ready.listing, range).await?;
            check_range(range, lines).map_err(ChangesError::Guide)?;
        }
        self.guides
            .put(
                &repository.root,
                StoredGuide {
                    version: written_for.clone(),
                    guide,
                    conversation: conversation.to_owned(),
                },
            )
            .await
            .map_err(|_| ChangesError::StoreUnavailable)?;
        Ok((repository.root, written_for))
    }

    fn guide_lock(&self, root: &Path) -> Arc<tokio::sync::Mutex<()>> {
        self.guide_locks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(root.to_path_buf())
            .or_default()
            .clone()
    }

    async fn lines(
        &self,
        repository: &RepositoryRoot,
        listing: &Listing,
        range: &RangeCheck,
    ) -> Result<Option<u64>, ChangesError> {
        let text = |bytes: Vec<u8>| (!is_binary(&bytes)).then(|| line_count(&bytes));
        let file = listing.file(&range.path);
        Ok(match (range.side, file) {
            (
                Side::Old,
                Some(ChangedFile {
                    old_blob: Some(id), ..
                }),
            ) => match self.reader.blob(repository, id, MAX_HASHED_BYTES).await? {
                BlobRead::Bytes(bytes) => text(bytes),
                _ => None,
            },
            (Side::New, Some(file)) => match self
                .reader
                .worktree(repository, &file.path, MAX_HASHED_BYTES)
                .await?
            {
                WorktreeRead::Bytes(bytes) => text(bytes),
                _ => None,
            },
            _ => None,
        })
    }
}

enum Held {
    None,
    TooLarge,
    Bytes(Vec<u8>),
}

fn answer(old: Held, new: Held) -> FileAnswer {
    if matches!(old, Held::TooLarge) || matches!(new, Held::TooLarge) {
        return FileAnswer::TooLarge {
            limit: MAX_TEXT_BYTES,
        };
    }
    let text = |side: Held| match side {
        Held::None => Ok(None),
        Held::Bytes(bytes) if !is_binary(&bytes) => {
            String::from_utf8(bytes).map(Some).map_err(|_| ())
        }
        _ => Err(()),
    };
    match (text(old), text(new)) {
        (Ok(old_text), Ok(new_text)) => FileAnswer::Ready { old_text, new_text },
        _ => FileAnswer::Binary,
    }
}

/// The listing computation: the only place a listing, and so a version, is
/// made.
async fn list(
    reader: &dyn RepositoryReader,
    repository: &RepositoryRoot,
) -> Result<ReadyChange, SourceError> {
    let facts = reader.base(repository).await?;
    let tracked = reader
        .tracked(repository, facts.base_commit.as_ref())
        .await?;
    let untracked = reader.untracked(repository, MAX_UNTRACKED_FILES).await?;
    enum Candidate {
        Tracked(super::ports::TrackedRow),
        Untracked(super::ports::UntrackedPath),
    }
    let mut candidates: Vec<(RepoPath, Candidate)> = tracked
        .into_iter()
        .map(|row| (row.path.clone(), Candidate::Tracked(row)))
        .chain(
            untracked
                .paths
                .into_iter()
                .map(|path| (path.path.clone(), Candidate::Untracked(path))),
        )
        .collect();
    candidates.sort_by(|a, b| a.0.cmp(&b.0));
    candidates.dedup_by(|later, earlier| later.0 == earlier.0);
    let truncated = untracked.more || candidates.len() > MAX_LISTED_FILES;
    candidates.truncate(MAX_LISTED_FILES);
    let mut files = Vec::with_capacity(candidates.len());
    for (path, candidate) in candidates {
        files.push(match candidate {
            Candidate::Tracked(row) => {
                let new_side = tracked_side(reader, repository, &path, row.kind).await?;
                ChangedFile {
                    path: row.path,
                    old_path: row.old_path,
                    status: if row.kind == WorktreeKind::Gitlink {
                        ChangedStatus::Submodule
                    } else {
                        row.status
                    },
                    additions: row.additions,
                    deletions: row.deletions,
                    binary: row.binary,
                    old_blob: row.old_blob,
                    new_side,
                }
            }
            Candidate::Untracked(found) => {
                let worktree = reader.worktree(repository, &path, MAX_HASHED_BYTES).await?;
                let (additions, binary) = match &worktree {
                    WorktreeRead::Bytes(bytes) if is_binary(bytes) => (0, true),
                    WorktreeRead::Bytes(bytes) => (line_count(bytes), false),
                    _ => (0, false),
                };
                ChangedFile {
                    path: found.path,
                    old_path: None,
                    status: if found.nested_repository {
                        ChangedStatus::Submodule
                    } else {
                        ChangedStatus::Added
                    },
                    additions,
                    deletions: 0,
                    binary,
                    old_blob: None,
                    new_side: side(repository, worktree),
                }
            }
        });
    }
    Ok(ReadyChange {
        root: repository.root.clone(),
        listing: Listing::new(facts.base_commit.clone(), files, truncated),
        repository: facts,
    })
}

async fn tracked_side(
    reader: &dyn RepositoryReader,
    repository: &RepositoryRoot,
    path: &RepoPath,
    kind: WorktreeKind,
) -> Result<NewSide, SourceError> {
    Ok(match kind {
        WorktreeKind::Deleted => NewSide::Absent,
        WorktreeKind::Gitlink => side(
            repository,
            reader.worktree(repository, path, MAX_HASHED_BYTES).await?,
        ),
        WorktreeKind::File => reader
            .hash(repository, path)
            .await?
            .map_or(NewSide::Absent, NewSide::Blob),
    })
}

fn side(repository: &RepositoryRoot, read: WorktreeRead) -> NewSide {
    match read {
        WorktreeRead::Bytes(bytes) => NewSide::Blob(blob_id(repository.format, &bytes)),
        WorktreeRead::TooLarge { size, modified } => NewSide::TooLarge { size, modified },
        WorktreeRead::Commit(commit) => NewSide::Commit(commit),
        WorktreeRead::Missing => NewSide::Absent,
    }
}

#[cfg(test)]
#[path = "../../tests/application/service.rs"]
mod tests;
