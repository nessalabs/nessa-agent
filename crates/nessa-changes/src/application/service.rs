use super::listings::Listings;
use super::ports::{
    BaseFacts, BlobRead, ComparedWith, GuideShape, GuideStore, Opened, RepositoryReader,
    RepositoryRoot, SourceError, StoredGuide, WorktreeKind, WorktreeRead,
};
use super::turns::{OtherChange, TurnChanges};
use crate::domain::{
    blob_id, check_range, is_binary, line_count, ChangeVersion, ChangedFile, ChangedStatus,
    GuideOutline, GuideRefusal, Listing, NewSide, PullChange, PullName, Push, PushCommand,
    RangeCheck, RepoPath, Side, TurnName, GITLINK_MODE, MAX_GUIDE_BYTES, MAX_HASHED_BYTES,
    MAX_LISTED_FILES, MAX_PATH_BYTES, MAX_TEXT_BYTES, MAX_UNTRACKED_FILES,
};
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangesError {
    InvalidRequest(String),
    GitUnavailable,
    GitFailed(String),
    Guide(GuideRefusal),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyChange {
    pub root: PathBuf,
    pub repository: BaseFacts,
    pub listing: Listing,
    pub turn: Option<TurnFacts>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnFacts {
    pub others: Vec<OtherChange>,
    pub is_whole: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangesRead {
    Ready(Arc<ReadyChange>),
    Moved,
    NotRepository,
    FolderMissing,
    TurnNotKept,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileSide {
    Old,
    New,
}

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

pub const MAX_FILE_RANGE_BYTES: u64 = 32 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileAnswer {
    Ready {
        size: u64,
        offset: u64,
        data: Vec<u8>,
    },
    Binary,
    TooLarge {
        limit: u64,
    },
    Changed,
    Missing,
    Moved,
}

pub const KEPT_LISTINGS: usize = 4;
pub const KEPT_LISTINGS_TOTAL: usize = 16;
pub const KEPT_LISTING_IDLE: std::time::Duration = std::time::Duration::from_secs(10 * 60);

#[derive(Default)]
struct Kept(Mutex<Vec<(Arc<ReadyChange>, nessa_timer::clock::Instant)>>);

impl Kept {
    fn keep(&self, ready: Arc<ReadyChange>) {
        let now = nessa_timer::clock::now();
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Self::sweep(&mut kept, now);
        kept.retain(|(old, _)| {
            old.root != ready.root || old.listing.version() != ready.listing.version()
        });
        kept.insert(0, (ready.clone(), now));
        let mut of_root = 0;
        kept.retain(|(old, _)| {
            if old.root != ready.root {
                return true;
            }
            of_root += 1;
            of_root <= KEPT_LISTINGS
        });
        kept.truncate(KEPT_LISTINGS_TOTAL);
    }

    fn used(&self, root: &Path, version: &ChangeVersion) -> Option<Arc<ReadyChange>> {
        let now = nessa_timer::clock::now();
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Self::sweep(&mut kept, now);
        let at = kept
            .iter()
            .position(|(ready, _)| ready.root == root && ready.listing.version() == version)?;
        let (ready, _) = kept.remove(at);
        kept.insert(0, (ready.clone(), now));
        Some(ready)
    }

    fn sweep(
        kept: &mut Vec<(Arc<ReadyChange>, nessa_timer::clock::Instant)>,
        now: nessa_timer::clock::Instant,
    ) {
        kept.retain(|(_, used)| now.saturating_duration_since(*used) < KEPT_LISTING_IDLE);
    }
}

type Listed = Result<Arc<ReadyChange>, SourceError>;

pub struct ChangesService {
    reader: Arc<dyn RepositoryReader>,
    guides: Arc<dyn GuideStore>,
    shape: Arc<dyn GuideShape>,
    listings: Listings<(RepositoryRoot, Option<ComparedWith>), Listed>,
    kept: Arc<Kept>,
    guide_locks: Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>,
}

impl ChangesService {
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
            kept: Arc::default(),
            guide_locks: Mutex::new(HashMap::new()),
        }
    }

    pub async fn read(
        &self,
        folder: &Path,
        with: Option<&ComparedWith>,
    ) -> Result<ChangesRead, ChangesError> {
        match self.reader.open(folder).await? {
            Opened::FolderMissing => Ok(ChangesRead::FolderMissing),
            Opened::NotRepository => Ok(ChangesRead::NotRepository),
            Opened::Repository(repository) => {
                Ok(ChangesRead::Ready(self.listed(repository, with).await?))
            }
        }
    }

    pub async fn read_turn(
        &self,
        folder: &Path,
        turns: &TurnChanges,
        name: &TurnName,
    ) -> Result<ChangesRead, ChangesError> {
        let repository = match self.reader.open(folder).await? {
            Opened::FolderMissing => return Ok(ChangesRead::FolderMissing),
            Opened::NotRepository => return Ok(ChangesRead::NotRepository),
            Opened::Repository(repository) => repository,
        };
        let found = turns.turn(&repository, name).await?;
        let Some((kept, others)) = found.and_then(|(turn, others)| Some((turn.kept?, others)))
        else {
            return Ok(ChangesRead::TurnNotKept);
        };
        let changed = turns.between(&repository, &kept.from, &kept.to).await?;
        let facts = BaseFacts {
            base_ref: None,
            base_commit: Some(kept.from.clone()),
            ..self.reader.base(&repository, None).await?
        };
        let files = changed.rows.into_iter().map(|row| ChangedFile {
            new_side: match row.new_blob {
                Some(id) if row.new_mode == GITLINK_MODE => NewSide::Commit(Some(id)),
                Some(id) => NewSide::Blob(id),
                None => NewSide::Absent,
            },
            path: row.path,
            old_path: row.old_path,
            status: row.status,
            additions: row.additions,
            deletions: row.deletions,
            binary: row.binary,
            old_blob: row.old_blob,
            old_mode: row.old_mode,
            new_mode: row.new_mode,
        });
        let is_whole = kept.is_whole && !changed.left_out;
        let listing = Listing::new(
            &[
                Some(repository.root.to_string_lossy().as_ref()),
                Some(name.chat()),
                Some(name.turn()),
                Some(kept.to.as_str()),
            ],
            facts.base_commit.clone(),
            files.collect(),
            !is_whole,
        );
        let ready = Arc::new(ReadyChange {
            root: repository.root,
            repository: facts,
            listing,
            turn: Some(TurnFacts { others, is_whole }),
        });
        self.kept.keep(ready.clone());
        Ok(ChangesRead::Ready(ready))
    }

    pub async fn push(
        &self,
        folder: &Path,
        named: Option<&Path>,
        command: &PushCommand,
    ) -> Result<Option<Push>, ChangesError> {
        let Some(folder) = self.within(folder, named).await? else {
            return Ok(None);
        };
        match self.reader.open(&folder).await? {
            Opened::FolderMissing | Opened::NotRepository => Ok(None),
            Opened::Repository(repository) => Ok(self.reader.push(&repository, command).await?),
        }
    }

    async fn within(
        &self,
        folder: &Path,
        named: Option<&Path>,
    ) -> Result<Option<PathBuf>, ChangesError> {
        let Some(named) = named else {
            return Ok(Some(folder.to_path_buf()));
        };
        let named = self.reader.resolve(&folder.join(named)).await?;
        let folder = self.reader.resolve(folder).await?;
        Ok(named
            .zip(folder)
            .filter(|(named, folder)| named.starts_with(folder))
            .map(|(named, _)| named))
    }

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
                .kept
                .used(&repository.root, &version)
                .map_or(ChangesRead::Moved, ChangesRead::Ready)),
        }
    }

    async fn listed(
        &self,
        repository: RepositoryRoot,
        with: Option<&ComparedWith>,
    ) -> Result<Arc<ReadyChange>, ChangesError> {
        let reader = self.reader.clone();
        let kept = self.kept.clone();
        let with = with.cloned();
        let key = (repository.clone(), with.clone());
        let answer = self
            .listings
            .join(key, move || {
                let reader = reader.clone();
                let repository = repository.clone();
                let with = with.clone();
                let kept = kept.clone();
                async move {
                    let ready = Arc::new(list(reader.as_ref(), &repository, with.as_ref()).await?);
                    kept.keep(ready.clone());
                    Ok(ready)
                }
            })
            .await
            .ok_or_else(|| ChangesError::GitFailed("the listing stopped".into()))?;
        Ok(answer?)
    }

    pub async fn file(
        &self,
        folder: &Path,
        request: FileRequest,
    ) -> Result<FileAnswer, ChangesError> {
        let invalid = |what: &str| ChangesError::InvalidRequest(what.into());
        let version = ChangeVersion::parse(&request.version).ok_or_else(|| invalid("version"))?;
        if request.max_bytes == 0 || request.max_bytes > MAX_FILE_RANGE_BYTES {
            return Err(invalid("maxBytes"));
        }
        let Opened::Repository(repository) = self.reader.open(folder).await? else {
            return Err(ChangesError::Unavailable);
        };
        let Some(ready) = self.kept.used(&repository.root, &version) else {
            return Ok(FileAnswer::Moved);
        };
        let row = ready
            .listing
            .file(&request.path)
            .filter(|row| {
                row.old_blob.as_ref().map(ToString::to_string) == request.old_blob
                    && row.new_blob().map(ToString::to_string) == request.new_blob
            })
            .ok_or_else(|| invalid("not a row of that listing"))?;
        if row.status == ChangedStatus::Submodule {
            return Ok(FileAnswer::Binary);
        }
        let side = match request.side {
            FileSide::New if ready.turn.is_none() => self.new_side(&repository, row).await?,
            side => {
                let id = match side {
                    FileSide::Old => row.old_blob.as_ref(),
                    FileSide::New => row.new_blob(),
                };
                let id = id.ok_or_else(|| invalid("the row has no such side"))?;
                match self.reader.blob(&repository, id, MAX_TEXT_BYTES).await? {
                    BlobRead::Missing => return Ok(FileAnswer::Missing),
                    BlobRead::NotBlob => Held::Binary,
                    BlobRead::TooLarge => Held::TooLarge,
                    BlobRead::Bytes(bytes) => Held::Bytes(bytes),
                }
            }
        };
        range(side, request.offset, request.max_bytes)
    }

    async fn new_side(
        &self,
        repository: &RepositoryRoot,
        row: &ChangedFile,
    ) -> Result<Held, ChangesError> {
        let path = &row.path;
        let read = || self.reader.worktree(repository, path, MAX_HASHED_BYTES);
        Ok(match &row.new_side {
            NewSide::Absent | NewSide::Commit(_) => {
                return Err(ChangesError::InvalidRequest(
                    "the row has no new side to read".into(),
                ))
            }
            NewSide::TooLarge { size, modified } => match read().await? {
                WorktreeRead::TooLarge {
                    size: now,
                    modified: then,
                } if now == *size && then == *modified => Held::TooLarge,
                _ => Held::Changed,
            },
            NewSide::Blob(id) => match read().await? {
                WorktreeRead::Bytes(bytes) if blob_id(repository.format, &bytes) == *id => {
                    if bytes.len() as u64 > MAX_TEXT_BYTES {
                        Held::TooLarge
                    } else {
                        Held::Bytes(bytes)
                    }
                }
                WorktreeRead::TooLarge { .. }
                    if self.reader.hash(repository, path).await?.as_ref() == Some(id) =>
                {
                    Held::TooLarge
                }
                _ => Held::Changed,
            },
        })
    }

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

    pub async fn set_guide(
        &self,
        folder: &Path,
        with: Option<&ComparedWith>,
        conversation: &str,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesError> {
        let (written_for, shown) = self.outlined(version, &guide)?;
        let repository = match self.reader.open(folder).await? {
            Opened::Repository(repository) => repository,
            Opened::NotRepository | Opened::FolderMissing => return Err(ChangesError::Unavailable),
        };
        let lock = self.guide_lock(&repository.root);
        let _held = lock.lock().await;
        let ready = self.listed(repository.clone(), with).await?;
        let ranges = shown
            .check_against(&written_for, &ready.listing)
            .map_err(ChangesError::Guide)?;
        shown.check_parts().map_err(ChangesError::Guide)?;
        let mut counted: HashMap<(String, bool), Option<u64>> = HashMap::new();
        for range in &ranges {
            let key = (range.path.clone(), range.side == Side::New);
            let lines = match counted.get(&key) {
                Some(lines) => *lines,
                None => match self.lines(&repository, &ready.listing, range).await? {
                    Some(lines) => *counted.entry(key).or_insert(lines),
                    None => {
                        let now = self.listed(repository.clone(), with).await?;
                        return Err(ChangesError::Guide(GuideRefusal::Stale {
                            current: now.listing.version().clone(),
                        }));
                    }
                },
            };
            check_range(range, lines).map_err(ChangesError::Guide)?;
        }
        shown.check_sequences().map_err(ChangesError::Guide)?;
        self.keep(&repository.root, &written_for, conversation, guide)
            .await?;
        Ok((repository.root, written_for))
    }

    pub async fn pull_guide(&self, pull: &PullName) -> Result<Option<StoredGuide>, ChangesError> {
        self.guides
            .guide(&pull.root())
            .await
            .map_err(|_| ChangesError::StoreUnavailable)
    }

    pub async fn set_pull_guide<Failed: From<ChangesError>>(
        &self,
        name: &PullName,
        read: impl Future<Output = Result<PullChange, Failed>> + Send,
        conversation: &str,
        version: &str,
        guide: Value,
    ) -> Result<(), Failed> {
        let (written_for, shown) = self.outlined(version, &guide)?;
        let lock = self.guide_lock(&name.root());
        let _held = lock.lock().await;
        let pull = read.await?;
        let ranges = shown
            .check_against(&written_for, &pull)
            .map_err(ChangesError::Guide)?;
        shown.check_parts().map_err(ChangesError::Guide)?;
        for range in &ranges {
            check_range(range, pull.last_line(range)).map_err(ChangesError::Guide)?;
        }
        shown.check_sequences().map_err(ChangesError::Guide)?;
        self.keep(&name.root(), &written_for, conversation, guide)
            .await?;
        Ok(())
    }

    fn outlined(
        &self,
        version: &str,
        guide: &Value,
    ) -> Result<(ChangeVersion, GuideOutline), ChangesError> {
        let written_for = ChangeVersion::parse(version)
            .ok_or_else(|| ChangesError::InvalidRequest("version".into()))?;
        let shown = self
            .shape
            .outline(guide)
            .ok_or_else(|| ChangesError::InvalidRequest("guide is not a ChangeGuide".into()))?;
        if !self.shape.accepts(guide) {
            return Err(ChangesError::InvalidRequest(
                "guide is outside the ChangeGuide schema's bounds".into(),
            ));
        }
        Ok((written_for, shown))
    }

    async fn keep(
        &self,
        root: &Path,
        written_for: &ChangeVersion,
        conversation: &str,
        guide: Value,
    ) -> Result<(), ChangesError> {
        let read_back = serde_json::json!({
            "root": root.to_string_lossy(),
            "guide": &guide,
            "version": written_for.as_str(),
        });
        let read_back = serde_json::to_vec(&read_back).map_or(usize::MAX, |bytes| bytes.len());
        if read_back > MAX_GUIDE_BYTES {
            return Err(ChangesError::Guide(GuideRefusal::TooLarge(read_back)));
        }
        self.guides
            .put(
                root,
                StoredGuide {
                    version: written_for.clone(),
                    guide,
                    conversation: conversation.to_owned(),
                },
            )
            .await
            .map_err(|_| ChangesError::StoreUnavailable)
    }

    pub async fn forget_guides_of(&self, conversation: &str) -> Result<(), ChangesError> {
        self.guides
            .forget_written_by(conversation)
            .await
            .map_err(|_| ChangesError::StoreUnavailable)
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
    ) -> Result<Option<Option<u64>>, ChangesError> {
        let text = |bytes: Vec<u8>| {
            (!is_binary(&bytes) && std::str::from_utf8(&bytes).is_ok()).then(|| line_count(&bytes))
        };
        let file = listing.file(&range.path);
        Ok(Some(match (range.side, file) {
            (
                Side::Old,
                Some(ChangedFile {
                    old_blob: Some(id), ..
                }),
            ) => match self.reader.blob(repository, id, MAX_TEXT_BYTES).await? {
                BlobRead::Bytes(bytes) => text(bytes),
                _ => None,
            },
            (Side::New, Some(file)) => match self.new_side(repository, file).await {
                Ok(Held::Bytes(bytes)) => text(bytes),
                Ok(Held::Changed) => return Ok(None),
                Ok(_) | Err(ChangesError::InvalidRequest(_)) => None,
                Err(error) => return Err(error),
            },
            _ => None,
        }))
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
    if offset >= size && !(offset == 0 && size == 0) {
        return Err(ChangesError::InvalidRequest(
            "offset is at or past the side's end".into(),
        ));
    }
    let start = usize::try_from(offset).unwrap_or(usize::MAX);
    let end = usize::try_from(offset.saturating_add(max_bytes).min(size)).unwrap_or(usize::MAX);
    Ok(FileAnswer::Ready {
        size,
        offset,
        data: bytes[start..end].to_vec(),
    })
}

async fn list(
    reader: &dyn RepositoryReader,
    repository: &RepositoryRoot,
    with: Option<&ComparedWith>,
) -> Result<ReadyChange, SourceError> {
    let facts = reader.base(repository, with).await?;
    let tracked = reader
        .tracked(repository, facts.base_commit.as_ref())
        .await?;
    let untracked = reader.untracked(repository, MAX_UNTRACKED_FILES).await?;
    let more = untracked.more || untracked.left_out || tracked.left_out;
    let mut untracked_by_path: HashMap<RepoPath, super::ports::UntrackedPath> = untracked
        .paths
        .into_iter()
        .map(|path| (path.path.clone(), path))
        .collect();
    let mut candidates = Vec::new();
    for row in tracked.rows {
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
    files.retain(|file| {
        matches!(
            file.status,
            ChangedStatus::Deleted | ChangedStatus::Submodule
        ) || !matches!(file.new_side, NewSide::Absent | NewSide::Commit(_))
    });
    Ok(ReadyChange {
        root: repository.root.clone(),
        listing: Listing::new(
            &[
                Some(repository.root.to_string_lossy().as_ref()),
                Some(facts.name.as_str()),
                facts.branch.as_deref(),
                facts.base_ref.as_deref(),
            ],
            facts.base_commit.clone(),
            files,
            truncated,
        ),
        repository: facts,
        turn: None,
    })
}

enum Candidate {
    Tracked(super::ports::TrackedRow),
    Untracked(super::ports::UntrackedPath),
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
    let gone = matches!(worktree, WorktreeRead::Missing);
    Ok(ChangedFile {
        path: row.path,
        old_path: None,
        status: if gitlink {
            ChangedStatus::Submodule
        } else if gone {
            ChangedStatus::Deleted
        } else {
            ChangedStatus::Modified
        },
        additions,
        deletions: row.deletions,
        binary: binary || row.binary,
        old_blob: row.old_blob,
        new_mode: if gone { 0 } else { found.mode },
        new_side: side(repository, worktree),
        old_mode: row.old_mode,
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
