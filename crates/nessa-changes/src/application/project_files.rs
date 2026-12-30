use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use super::service::{ChangesRead, ChangesService, ReadyChange, MAX_FILE_RANGE_BYTES};
use crate::domain::{
    cursor_after, github_repository, ChangedStatus, EntryKind, EntryPlace, FolderPath, NameMatch,
    SearchWords,
};

pub const MAX_SEARCH_RESULTS: usize = 200;
pub const MAX_NAME_RESULTS: usize = 100;
pub const MAX_BRANCHES: usize = 200;
pub const CHANGE_MARKS_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderRefusal {
    Invalid,
    NotFound,
    NotAFolder,
    NotARepository,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundEntry {
    pub name: String,
    pub kind: EntryKind,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFolder {
    pub real: PathBuf,
    pub is_there: bool,
    pub entries: Vec<FoundEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundLine {
    pub path: String,
    pub line: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found<T> {
    pub items: Vec<T>,
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePart {
    pub size: u64,
    pub version: String,
    pub data: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BranchFacts {
    pub branch: Option<String>,
    pub remotes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branches {
    pub names: Vec<String>,
    pub current: Option<String>,
    pub more: bool,
}

pub type FolderFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, FolderRefusal>> + Send + 'a>>;

pub trait ProjectFolderReader: Send + Sync {
    fn entries<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a FolderPath,
    ) -> FolderFuture<'a, FoundFolder>;

    fn names<'a>(
        &'a self,
        folder: &'a Path,
        words: &'a SearchWords,
        most: usize,
    ) -> FolderFuture<'a, Found<(NameMatch, String)>>;

    fn lines<'a>(
        &'a self,
        folder: &'a Path,
        words: &'a SearchWords,
        most: usize,
    ) -> FolderFuture<'a, Found<FoundLine>>;

    fn part<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a FolderPath,
        offset: u64,
        most: u64,
    ) -> FolderFuture<'a, Option<FilePart>>;

    fn branch<'a>(&'a self, folder: &'a Path) -> FolderFuture<'a, BranchFacts>;

    fn branches<'a>(&'a self, folder: &'a Path, most: usize) -> FolderFuture<'a, Branches>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryChange {
    Added,
    Modified,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedEntry {
    pub path: String,
    pub kind: EntryKind,
    pub size: Option<u64>,
    pub change: Option<EntryChange>,
}

impl ListedEntry {
    pub fn cursor(&self) -> String {
        cursor_after(self.kind, &self.path)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub path: String,
    pub line: Option<u64>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectBranch {
    pub branch: Option<String>,
    pub repositories: Vec<String>,
}

pub struct ProjectFiles {
    reader: Arc<dyn ProjectFolderReader>,
    changes: Arc<ChangesService>,
}

impl ProjectFiles {
    pub fn new(reader: Arc<dyn ProjectFolderReader>, changes: Arc<ChangesService>) -> Self {
        Self { reader, changes }
    }

    pub async fn list(
        &self,
        folder: &Path,
        path: &str,
        after: Option<&str>,
    ) -> Result<Vec<ListedEntry>, FolderRefusal> {
        let path = FolderPath::parse(path).ok_or(FolderRefusal::NotFound)?;
        let after = after
            .map(|cursor| EntryPlace::from_cursor(&path, cursor).ok_or(FolderRefusal::Invalid))
            .transpose()?;
        let (found, changed) =
            tokio::join!(self.reader.entries(folder, &path), self.changed_in(folder));
        let found = found?;
        let mut marks = changed.map_or_else(BTreeMap::new, |ready| marks_in(&ready, &found.real));
        let mut rows: BTreeMap<EntryPlace, ListedEntry> = BTreeMap::new();
        for entry in found.entries {
            let Some(listed) = path.child(&entry.name) else {
                continue;
            };
            let change = marks.remove(&entry.name).map(|mark| match mark {
                Mark::Of(EntryChange::Deleted) | Mark::Below | Mark::BelowDeleted => {
                    EntryChange::Modified
                }
                Mark::Of(change) => change,
            });
            rows.insert(
                EntryPlace::new(entry.kind, &entry.name),
                ListedEntry {
                    path: listed,
                    kind: entry.kind,
                    size: entry.size,
                    change,
                },
            );
        }
        for (name, mark) in marks {
            let kind = match mark {
                Mark::Of(EntryChange::Deleted) => EntryKind::File,
                Mark::BelowDeleted => EntryKind::Folder,
                _ => continue,
            };
            let Some(listed) = path.child(&name) else {
                continue;
            };
            rows.insert(
                EntryPlace::new(kind, &name),
                ListedEntry {
                    path: listed,
                    kind,
                    size: None,
                    change: Some(EntryChange::Deleted),
                },
            );
        }
        if !found.is_there && rows.is_empty() {
            return Err(FolderRefusal::NotFound);
        }
        Ok(rows
            .into_iter()
            .filter(|(place, _)| after.as_ref().is_none_or(|after| place > after))
            .map(|(_, row)| row)
            .collect())
    }

    async fn changed_in(&self, folder: &Path) -> Option<Arc<ReadyChange>> {
        let read =
            nessa_timer::clock::timeout(CHANGE_MARKS_WAIT, self.changes.read(folder, None)).await;
        match read {
            Ok(Ok(ChangesRead::Ready(ready))) => Some(ready),
            _ => None,
        }
    }

    pub async fn search(
        &self,
        folder: &Path,
        words: &str,
    ) -> Result<Found<SearchHit>, FolderRefusal> {
        let words = SearchWords::parse(words).ok_or(FolderRefusal::Invalid)?;
        let (names, lines) = tokio::join!(
            self.reader.names(folder, &words, MAX_NAME_RESULTS),
            self.reader.lines(folder, &words, MAX_SEARCH_RESULTS)
        );
        let (names, lines) = (names?, lines?);
        let mut more = names.more || lines.more;
        let mut items: Vec<SearchHit> = names
            .items
            .into_iter()
            .map(|(_, path)| SearchHit {
                path,
                line: None,
                text: None,
            })
            .collect();
        items.extend(lines.items.into_iter().map(|found| SearchHit {
            text: Some(words.shown(&found.text)),
            path: found.path,
            line: Some(found.line),
        }));
        more |= items.len() > MAX_SEARCH_RESULTS;
        items.truncate(MAX_SEARCH_RESULTS);
        Ok(Found { items, more })
    }

    pub async fn read(
        &self,
        folder: &Path,
        path: &str,
        offset: u64,
        most: u64,
    ) -> Result<Option<FilePart>, FolderRefusal> {
        if most == 0 || most > MAX_FILE_RANGE_BYTES {
            return Err(FolderRefusal::Invalid);
        }
        match FolderPath::parse(path) {
            Some(path) if !path.is_whole_folder() => {
                self.reader.part(folder, &path, offset, most).await
            }
            _ => Ok(None),
        }
    }

    pub async fn branch(&self, folder: &Path) -> Result<ProjectBranch, FolderRefusal> {
        let facts = self.reader.branch(folder).await?;
        Ok(ProjectBranch {
            branch: facts.branch,
            repositories: facts
                .remotes
                .iter()
                .filter_map(|address| github_repository(address))
                .collect(),
        })
    }

    pub async fn branches(&self, folder: &Path) -> Result<Branches, FolderRefusal> {
        let mut found = self.reader.branches(folder, MAX_BRANCHES).await?;
        if let Some(current) = &found.current {
            found.names.retain(|name| name != current);
            found.names.insert(0, current.clone());
        }
        found.more |= found.names.len() > MAX_BRANCHES;
        found.names.truncate(MAX_BRANCHES);
        Ok(found)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Of(EntryChange),
    Below,
    BelowDeleted,
}

fn marks_in(ready: &ReadyChange, real: &Path) -> BTreeMap<String, Mark> {
    let Ok(within) = real.strip_prefix(&ready.root) else {
        return BTreeMap::new();
    };
    let mut prefix = String::new();
    for part in within.components() {
        prefix.push_str(&part.as_os_str().to_string_lossy());
        prefix.push('/');
    }
    let mut marks = BTreeMap::new();
    let mut mark = |path: &str, change: EntryChange| {
        let Some(rest) = path.strip_prefix(&prefix) else {
            return;
        };
        let (name, mark) = match (rest.split_once('/'), change) {
            (Some((name, _)), EntryChange::Deleted) => (name, Mark::BelowDeleted),
            (Some((name, _)), _) => (name, Mark::Below),
            (None, change) => (rest, Mark::Of(change)),
        };
        let kept = marks.entry(name.to_owned()).or_insert(mark);
        if matches!(*kept, Mark::Of(EntryChange::Deleted) | Mark::BelowDeleted) {
            *kept = mark;
        }
    };
    for file in ready.listing.files() {
        mark(file.path.as_str(), change_of(file.status));
        if let Some(old) = &file.old_path {
            mark(old.as_str(), EntryChange::Deleted);
        }
    }
    marks
}

fn change_of(status: ChangedStatus) -> EntryChange {
    match status {
        ChangedStatus::Added | ChangedStatus::Renamed => EntryChange::Added,
        ChangedStatus::Deleted => EntryChange::Deleted,
        ChangedStatus::Modified | ChangedStatus::Submodule => EntryChange::Modified,
    }
}
