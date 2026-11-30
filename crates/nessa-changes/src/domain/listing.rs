use super::blob::{hex, ObjectId};
use super::path::RepoPath;
use sha2::{Digest, Sha256};
use std::fmt;

/// The most files one listing names; past it the listing is truncated.
pub const MAX_LISTED_FILES: usize = 2000;
/// The most untracked files one listing reads; past it the listing is
/// truncated.
pub const MAX_UNTRACKED_FILES: usize = 500;
/// The longest path a listing names; a longer one is left out and the
/// listing is truncated.
pub const MAX_PATH_BYTES: usize = 1024;
/// The mode of a gitlink: a submodule, or a nested repository.
pub const GITLINK_MODE: u32 = 0o160_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangedStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Submodule,
}

impl ChangedStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Deleted => "deleted",
            Self::Renamed => "renamed",
            Self::Submodule => "submodule",
        }
    }
}

/// What the working tree holds at a changed path now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewSide {
    /// A file or symlink, by the blob id of its bytes (a symlink's bytes are
    /// its link text).
    Blob(ObjectId),
    /// A nested repository, by its `HEAD` commit; `None` while it has none.
    Commit(Option<ObjectId>),
    /// An untracked file too large to read, by its size and modification
    /// time in nanoseconds since the epoch.
    TooLarge { size: u64, modified: u64 },
    /// Nothing: the path was deleted.
    Absent,
}

impl NewSide {
    pub fn blob(&self) -> Option<&ObjectId> {
        match self {
            Self::Blob(id) | Self::Commit(Some(id)) => Some(id),
            _ => None,
        }
    }
}

/// One changed path of a listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: RepoPath,
    pub old_path: Option<RepoPath>,
    pub status: ChangedStatus,
    pub additions: u64,
    pub deletions: u64,
    pub binary: bool,
    pub old_blob: Option<ObjectId>,
    pub new_side: NewSide,
    /// git's mode for each side, `0` for a side that is absent.
    pub old_mode: u32,
    pub new_mode: u32,
}

impl ChangedFile {
    pub fn new_blob(&self) -> Option<&ObjectId> {
        self.new_side.blob()
    }

    /// `size:mtime` for a file too large to hash; it stands in for the new
    /// blob.
    pub fn large_stamp(&self) -> Option<String> {
        match self.new_side {
            NewSide::TooLarge { size, modified } => Some(format!("{size}:{modified}")),
            _ => None,
        }
    }
}

/// The identity of one listing: lowercase hex SHA-256 of the base commit and
/// its rows. Two listings with the same version list the same files at the
/// same contents; a version says nothing about which listing is newer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChangeVersion(String);

impl ChangeVersion {
    pub fn parse(text: &str) -> Option<Self> {
        let ok = text.len() == 64
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        ok.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ChangeVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Totals {
    pub files: u64,
    pub additions: u64,
    pub deletions: u64,
}

/// What changed in a repository against its base, as one listing saw it.
/// Only [`Listing::new`] makes one, so only it makes a version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    base_commit: Option<ObjectId>,
    files: Vec<ChangedFile>,
    truncated: bool,
    version: ChangeVersion,
}

impl Listing {
    /// The listing of `files` against `base_commit` (`None`: the empty tree),
    /// sorted by path, one row a path, at most [`MAX_LISTED_FILES`].
    /// `truncated` says the caller already left files out.
    /// `scope` is what else the version covers: the repository's root and
    /// its fields, so the same change in another worktree is another
    /// version.
    pub fn new(
        scope: &[Option<&str>],
        base_commit: Option<ObjectId>,
        mut files: Vec<ChangedFile>,
        truncated: bool,
    ) -> Self {
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files.dedup_by(|later, earlier| later.path == earlier.path);
        let before = files.len();
        files.retain(|file| {
            file.path.as_str().len() <= MAX_PATH_BYTES
                && file
                    .old_path
                    .as_ref()
                    .is_none_or(|old| old.as_str().len() <= MAX_PATH_BYTES)
        });
        let truncated = truncated || files.len() < before || files.len() > MAX_LISTED_FILES;
        files.truncate(MAX_LISTED_FILES);
        let version = version_of(scope, base_commit.as_ref(), &files, truncated);
        Self {
            base_commit,
            files,
            truncated,
            version,
        }
    }

    pub fn base_commit(&self) -> Option<&ObjectId> {
        self.base_commit.as_ref()
    }

    pub fn files(&self) -> &[ChangedFile] {
        &self.files
    }

    pub fn truncated(&self) -> bool {
        self.truncated
    }

    pub fn version(&self) -> &ChangeVersion {
        &self.version
    }

    pub fn file(&self, path: &str) -> Option<&ChangedFile> {
        self.files
            .binary_search_by(|file| file.path.as_str().cmp(path))
            .ok()
            .map(|at| &self.files[at])
    }

    pub fn totals(&self) -> Totals {
        self.files.iter().fold(
            Totals {
                files: self.files.len() as u64,
                ..Totals::default()
            },
            |totals, file| Totals {
                additions: totals.additions + file.additions,
                deletions: totals.deletions + file.deletions,
                ..totals
            },
        )
    }
}

fn version_of(
    scope: &[Option<&str>],
    base: Option<&ObjectId>,
    files: &[ChangedFile],
    truncated: bool,
) -> ChangeVersion {
    let mut hash = Sha256::new();
    let field = |hash: &mut Sha256, text: &str| {
        hash.update((text.len() as u64).to_be_bytes());
        hash.update(text.as_bytes());
    };
    for part in scope {
        match part {
            Some(text) => field(&mut hash, &format!("+{text}")),
            None => field(&mut hash, "-"),
        }
    }
    field(&mut hash, base.map_or("", ObjectId::as_str));
    field(&mut hash, if truncated { "truncated" } else { "whole" });
    for file in files {
        field(&mut hash, file.path.as_str());
        field(
            &mut hash,
            file.old_path.as_ref().map_or("", RepoPath::as_str),
        );
        field(&mut hash, file.status.as_str());
        field(&mut hash, &format!("{:o}", file.old_mode));
        field(&mut hash, &format!("{:o}", file.new_mode));
        field(
            &mut hash,
            file.old_blob.as_ref().map_or("", ObjectId::as_str),
        );
        let new = match &file.new_side {
            NewSide::Blob(id) => format!("blob {id}"),
            NewSide::Commit(id) => format!("commit {}", id.as_ref().map_or("", ObjectId::as_str)),
            NewSide::TooLarge { .. } => format!("large {}", file.large_stamp().unwrap_or_default()),
            NewSide::Absent => "absent".to_owned(),
        };
        field(&mut hash, &new);
    }
    ChangeVersion(hex(hash.finalize()))
}
