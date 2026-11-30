use super::listings::Listings;
use super::outline::outline;
use super::ports::{
    BaseFacts, BlobRead, GuideShape, GuideStore, Opened, RepositoryReader, RepositoryRoot,
    SourceError, StoredGuide, WorktreeKind, WorktreeRead,
};
use crate::domain::{
    blob_id, check_range, is_binary, line_count, ChangeVersion, ChangedFile, ChangedStatus,
    GuideRefusal, Listing, NewSide, ObjectId, RangeCheck, RepoPath, Side, MAX_HASHED_BYTES,
    MAX_GUIDE_BYTES, MAX_LISTED_FILES, MAX_PATH_BYTES, MAX_TEXT_BYTES, MAX_UNTRACKED_FILES, GITLINK_MODE,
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
    /// A page was asked of a version that is no longer the root's latest
    /// listing: read again without a page.
    Moved,
    NotRepository,
    FolderMissing,
}

/// Which side of a file `changes.file` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileSide {
    Old,
    New,
}

/// One range of one side of a listed file, as `changes.file` asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRequest {
    pub version: String,
    pub path: String,
    pub side: FileSide,
    pub old_blob: Option<String>,
    pub new_blob: Option<String>,
    pub offset: u64,
    pub max_bytes: u64,
}

/// The most bytes one `changes.file` answer carries.
pub const MAX_FILE_RANGE_BYTES: u64 = 32 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileAnswer {
    /// `data` is the side's bytes from `offset`; `size` is the whole
    /// side's.
    Ready {
        size: u64,
        offset: u64,
        data: Vec<u8>,
    },
    Binary,
    TooLarge {
        limit: u64,
    },
    /// The file on disk no longer hashes to its `newBlob`.
    Changed,
    /// The `oldBlob` is not in the repository.
    Missing,
}

type Listed = Result<Arc<ReadyChange>, SourceError>;

/// Read-only change review of the repository that holds a folder.
pub struct ChangesService {
    reader: Arc<dyn RepositoryReader>,
    guides: Arc<dyn GuideStore>,
    shape: Arc<dyn GuideShape>,
    listings: Listings<RepositoryRoot, Listed>,
    latest: Arc<Mutex<HashMap<PathBuf, Arc<ReadyChange>>>>,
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
            latest: Arc::default(),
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

    /// The root's latest listing when it is still `version`, else `Moved`.
    /// Runs no listing.
    pub async fn read_page(
        &self,
        folder: &Path,
        version: &str,
    ) -> Result<ChangesRead, ChangesError> {
        let version = ChangeVersion::parse(version)
            .ok_or_else(|| ChangesError::InvalidRequest("version".into()))?;
        match self.reader.open(folder).await? {
            Opened::FolderMissing => Ok(ChangesRead::FolderMissing),
            Opened::NotRepository => Ok(ChangesRead::NotRepository),
            Opened::Repository(repository) => Ok(self
                .latest(&repository.root)
                .filter(|ready| *ready.listing.version() == version)
                .map_or(ChangesRead::Moved, ChangesRead::Ready)),
        }
    }

    fn latest(&self, root: &Path) -> Option<Arc<ReadyChange>> {
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(root)
            .cloned()
    }

    async fn listed(&self, repository: RepositoryRoot) -> Result<Arc<ReadyChange>, ChangesError> {
        let reader = self.reader.clone();
        let latest = self.latest.clone();
        let key = repository.clone();
        let answer = self
            .listings
            .join(key, move || {
                let reader = reader.clone();
                let repository = repository.clone();
                let latest = latest.clone();
                async move {
                    let ready = Arc::new(list(reader.as_ref(), &repository).await?);
                    latest
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(ready.root.clone(), ready.clone());
                    Ok(ready)
                }
            })
            .await
            .ok_or_else(|| ChangesError::GitFailed("the listing stopped".into()))?;
        Ok(answer?)
    }

    /// One range of one side of a listed file. Each call reads the whole
    /// side and checks it (the old side by `oldBlob`, the new side by
    /// hashing to `newBlob`), so ranges a reader joins are one blob's bytes.
    /// One read and one hash, never a listing.
    pub async fn file(
        &self,
        folder: &Path,
        request: FileRequest,
    ) -> Result<FileAnswer, ChangesError> {
        let invalid = |what: &str| ChangesError::InvalidRequest(what.into());
        let path = RepoPath::parse(&request.path).ok_or_else(|| invalid("path"))?;
        if request.max_bytes == 0 || request.max_bytes > MAX_FILE_RANGE_BYTES {
            return Err(invalid("maxBytes"));
        }
        let blob = |text: &Option<String>| match text {
            None => Ok(None),
            Some(text) => ObjectId::parse(text).map(Some).ok_or_else(|| invalid("blob")),
        };
        let (old_blob, new_blob) = (blob(&request.old_blob)?, blob(&request.new_blob)?);
        let Opened::Repository(repository) = self.reader.open(folder).await? else {
            return Err(ChangesError::Unavailable);
        };
        let side = match request.side {
            FileSide::New => {
                let id = new_blob.ok_or_else(|| invalid("a deleted file has no new side"))?;
                self.new_side(&repository, &path, &id).await?
            }
            FileSide::Old => {
                let id = old_blob.ok_or_else(|| invalid("an added file has no old side"))?;
                if self.is_submodule(&repository, &request.version, &path) {
                    Held::Binary
                } else {
                    match self.reader.blob(&repository, &id, MAX_TEXT_BYTES).await? {
                        BlobRead::Missing => return Ok(FileAnswer::Missing),
                        BlobRead::NotBlob => Held::Binary,
                        BlobRead::TooLarge => Held::TooLarge,
                        BlobRead::Bytes(bytes) => Held::Bytes(bytes),
                    }
                }
            }
        };
        range(side, request.offset, request.max_bytes)
    }

    async fn new_side(
        &self,
        repository: &RepositoryRoot,
        path: &RepoPath,
        id: &ObjectId,
    ) -> Result<Held, ChangesError> {
        Ok(
            match self
                .reader
                .worktree(repository, path, MAX_HASHED_BYTES)
                .await?
            {
                WorktreeRead::Commit(_) => Held::Binary,
                WorktreeRead::Missing => Held::Changed,
                WorktreeRead::TooLarge { .. } => {
                    if self.reader.hash(repository, path).await?.as_ref() == Some(id) {
                        Held::TooLarge
                    } else {
                        Held::Changed
                    }
                }
                WorktreeRead::Bytes(bytes) if blob_id(repository.format, &bytes) != *id => {
                    Held::Changed
                }
                WorktreeRead::Bytes(bytes) if bytes.len() as u64 > MAX_TEXT_BYTES => {
                    Held::TooLarge
                }
                WorktreeRead::Bytes(bytes) => Held::Bytes(bytes),
            },
        )
    }

    /// Whether the root's latest listing, at `version`, lists `path` as a
    /// submodule, whose old side is a commit the repository may not hold.
    fn is_submodule(&self, repository: &RepositoryRoot, version: &str, path: &RepoPath) -> bool {
        self.latest(&repository.root).is_some_and(|ready| {
            ready.listing.version().as_str() == version
                && ready
                    .listing
                    .file(path.as_str())
                    .is_some_and(|file| file.status == ChangedStatus::Submodule)
        })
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
        let read_back = serde_json::json!({
            "root": repository.root.to_string_lossy(),
            "guide": &guide,
            "version": written_for.as_str(),
        });
        let read_back = serde_json::to_vec(&read_back).map_or(usize::MAX, |bytes| bytes.len());
        if read_back > MAX_GUIDE_BYTES {
            return Err(ChangesError::Guide(GuideRefusal::TooLarge(read_back)));
        }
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
    Bytes(Vec<u8>),
    Binary,
    TooLarge,
    Changed,
}

fn range(side: Held, offset: u64, max_bytes: u64) -> Result<FileAnswer, ChangesError> {
    let bytes = match side {
        Held::Binary => return Ok(FileAnswer::Binary),
        Held::Changed => return Ok(FileAnswer::Changed),
        Held::TooLarge => {
            return Ok(FileAnswer::TooLarge {
                limit: MAX_TEXT_BYTES,
            })
        }
        Held::Bytes(bytes) => bytes,
    };
    if is_binary(&bytes) || std::str::from_utf8(&bytes).is_err() {
        return Ok(FileAnswer::Binary);
    }
    let size = bytes.len() as u64;
    if offset > size {
        return Err(ChangesError::InvalidRequest("offset is past the side's end".into()));
    }
    let start = usize::try_from(offset).unwrap_or(usize::MAX);
    let end = usize::try_from(offset.saturating_add(max_bytes).min(size)).unwrap_or(usize::MAX);
    Ok(FileAnswer::Ready {
        size,
        offset,
        data: bytes[start..end].to_vec(),
    })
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
    let more = untracked.more;
    let mut untracked_by_path: HashMap<RepoPath, super::ports::UntrackedPath> = untracked
        .paths
        .into_iter()
        .map(|path| (path.path.clone(), path))
        .collect();
    let mut candidates = Vec::new();
    for row in tracked {
        let found = (row.status == ChangedStatus::Deleted)
            .then(|| untracked_by_path.remove(&row.path))
            .flatten();
        candidates.push(match found {
            Some(found) => Candidate::Again(row, found),
            None => Candidate::Tracked(row),
        });
    }
    candidates.extend(untracked_by_path.into_values().map(Candidate::Untracked));
    candidates.sort_by(|a, b| a.path().cmp(b.path()));
    candidates.dedup_by(|later, earlier| later.path() == earlier.path());
    let before = candidates.len();
    candidates.retain(|candidate| candidate.fits());
    let truncated = more || candidates.len() < before || candidates.len() > MAX_LISTED_FILES;
    candidates.truncate(MAX_LISTED_FILES);
    let mut files = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        files.push(match candidate {
            Candidate::Tracked(row) => {
                let new_side = tracked_side(reader, repository, &row.path, row.kind).await?;
                let gitlink = row.old_mode == GITLINK_MODE || row.new_mode == GITLINK_MODE;
                ChangedFile {
                    status: if gitlink {
                        ChangedStatus::Submodule
                    } else {
                        row.status
                    },
                    path: row.path,
                    old_path: row.old_path,
                    additions: row.additions,
                    deletions: row.deletions,
                    binary: row.binary,
                    old_blob: row.old_blob,
                    new_side,
                    old_mode: row.old_mode,
                    new_mode: row.new_mode,
                }
            }
            Candidate::Again(row, found) => untracked_again(reader, repository, row, found).await?,
            Candidate::Untracked(found) => {
                let worktree = reader
                    .worktree(repository, &found.path, MAX_HASHED_BYTES)
                    .await?;
                let (additions, binary) = text_counts(&worktree);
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
                    old_mode: 0,
                    new_mode: found.mode,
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

enum Candidate {
    Tracked(super::ports::TrackedRow),
    Untracked(super::ports::UntrackedPath),
    /// Deleted from the index and on disk untracked.
    Again(super::ports::TrackedRow, super::ports::UntrackedPath),
}

impl Candidate {
    fn path(&self) -> &RepoPath {
        match self {
            Self::Tracked(row) | Self::Again(row, _) => &row.path,
            Self::Untracked(found) => &found.path,
        }
    }

    fn fits(&self) -> bool {
        let old = match self {
            Self::Tracked(row) => row.old_path.as_ref(),
            _ => None,
        };
        self.path().as_str().len() <= MAX_PATH_BYTES
            && old.is_none_or(|old| old.as_str().len() <= MAX_PATH_BYTES)
    }
}

/// A path the tracked diff deletes and that is on disk untracked (after
/// `git rm --cached`): one `modified` row, the old side from the base and the
/// new side hashed from disk.
async fn untracked_again(
    reader: &dyn RepositoryReader,
    repository: &RepositoryRoot,
    row: super::ports::TrackedRow,
    found: super::ports::UntrackedPath,
) -> Result<ChangedFile, SourceError> {
    let worktree = reader
        .worktree(repository, &found.path, MAX_HASHED_BYTES)
        .await?;
    let (additions, binary) = text_counts(&worktree);
    let gitlink = row.old_mode == GITLINK_MODE || found.nested_repository;
    Ok(ChangedFile {
        path: row.path,
        old_path: None,
        status: if gitlink {
            ChangedStatus::Submodule
        } else {
            ChangedStatus::Modified
        },
        additions,
        deletions: row.deletions,
        binary: binary || row.binary,
        old_blob: row.old_blob,
        new_side: side(repository, worktree),
        old_mode: row.old_mode,
        new_mode: found.mode,
    })
}

fn text_counts(worktree: &WorktreeRead) -> (u64, bool) {
    match worktree {
        WorktreeRead::Bytes(bytes) if is_binary(bytes) => (0, true),
        WorktreeRead::Bytes(bytes) => (line_count(bytes), false),
        _ => (0, false),
    }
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
