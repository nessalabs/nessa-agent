use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_changes::application::{
    BaseFacts, BlobRead, BranchFacts, Branches, ChangesFuture, ChangesService, ComparedWith,
    FilePart, FolderFuture, FolderRefusal, Found, FoundEntry, FoundFolder, FoundLine, GuideStore,
    ListedEntry, Opened, ProjectBranch, ProjectFiles, ProjectFolderReader, RepositoryReader,
    RepositoryRoot, SearchHit, SourceError, StoreFuture, StoredGuide, Tracked, Untracked,
    WorktreeRead,
};
use nessa_changes::domain::{
    is_binary, EntryKind, FolderPath, NameMatch, ObjectId, Push, PushCommand, RepoPath, SearchWords,
};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::changes_wire::SchemaGuideShape;
use nessa_conversation::domain::ChannelId;

use crate::{FilesOfProjects, FilesRefused};

struct NoRepository;

fn no_repository<'a, T: Send + 'a>() -> ChangesFuture<'a, T> {
    Box::pin(async { Err(SourceError::GitUnavailable) })
}

impl RepositoryReader for NoRepository {
    fn resolve<'a>(&'a self, _: &'a Path) -> ChangesFuture<'a, Option<PathBuf>> {
        no_repository()
    }

    fn open<'a>(&'a self, _: &'a Path) -> ChangesFuture<'a, Opened> {
        no_repository()
    }

    fn base<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a ComparedWith>,
    ) -> ChangesFuture<'a, BaseFacts> {
        no_repository()
    }

    fn tracked<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a ObjectId>,
    ) -> ChangesFuture<'a, Tracked> {
        no_repository()
    }

    fn untracked<'a>(&'a self, _: &'a RepositoryRoot, _: usize) -> ChangesFuture<'a, Untracked> {
        no_repository()
    }

    fn worktree<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a RepoPath,
        _: u64,
    ) -> ChangesFuture<'a, WorktreeRead> {
        no_repository()
    }

    fn hash<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a RepoPath,
    ) -> ChangesFuture<'a, Option<ObjectId>> {
        no_repository()
    }

    fn blob<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a ObjectId,
        _: u64,
    ) -> ChangesFuture<'a, BlobRead> {
        no_repository()
    }

    fn push<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a PushCommand,
    ) -> ChangesFuture<'a, Option<Push>> {
        no_repository()
    }
}

impl GuideStore for NoRepository {
    fn guide<'a>(&'a self, _: &'a Path) -> StoreFuture<'a, Option<StoredGuide>> {
        Box::pin(async { Ok(None) })
    }

    fn put<'a>(&'a self, _: &'a Path, _: StoredGuide) -> StoreFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn forget_written_by<'a>(&'a self, _: &'a str) -> StoreFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
}

#[derive(Debug, Default)]
struct Held {
    files: BTreeMap<String, Vec<u8>>,
    branches: Option<Branches>,
    remotes: Vec<String>,
    fails: Option<FolderRefusal>,
    read_in: Vec<PathBuf>,
}

#[derive(Debug, Default)]
pub struct SmallFolder(Mutex<Held>);

impl SmallFolder {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put(&self, path: &str, bytes: &[u8]) {
        self.held().files.insert(path.to_owned(), bytes.to_vec());
    }

    pub fn put_branches(&self, branches: Branches, remotes: &[&str]) {
        let mut held = self.held();
        held.branches = Some(branches);
        held.remotes = remotes.iter().map(|&address| address.to_owned()).collect();
    }

    pub fn fail(&self, why: FolderRefusal) {
        self.held().fails = Some(why);
    }

    pub fn read_in(&self) -> Vec<PathBuf> {
        self.held().read_in.clone()
    }

    pub fn service(self: &Arc<Self>) -> ProjectFiles {
        let changes = ChangesService::new(
            Arc::new(NoRepository),
            Arc::new(NoRepository),
            Arc::new(SchemaGuideShape::new()),
        );
        ProjectFiles::new(self.clone(), Arc::new(changes))
    }

    fn told<'a, T: Send + 'a>(
        &self,
        folder: &Path,
        tell: impl FnOnce(&Held) -> Result<T, FolderRefusal>,
    ) -> FolderFuture<'a, T> {
        let mut held = self.held();
        held.read_in.push(folder.to_path_buf());
        let told = held.fails.map_or_else(|| tell(&held), Err);
        Box::pin(async move { told })
    }
}

impl ProjectFolderReader for SmallFolder {
    fn entries<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a FolderPath,
    ) -> FolderFuture<'a, FoundFolder> {
        self.told(folder, |held| {
            if held.files.contains_key(path.as_str()) {
                return Err(FolderRefusal::NotAFolder);
            }
            let prefix = match path.as_str() {
                "" => String::new(),
                path => format!("{path}/"),
            };
            let mut entries: BTreeMap<&str, FoundEntry> = BTreeMap::new();
            for (file, bytes) in &held.files {
                let Some(rest) = file.strip_prefix(&prefix) else {
                    continue;
                };
                let (name, size) = match rest.split_once('/') {
                    Some((name, _)) => (name, None),
                    None => (rest, Some(bytes.len() as u64)),
                };
                let kind = size.map_or(EntryKind::Folder, |_| EntryKind::File);
                let name_kept = name.to_owned();
                entries.insert(
                    name,
                    FoundEntry {
                        name: name_kept,
                        kind,
                        size,
                    },
                );
            }
            if entries.is_empty() && !path.is_whole_folder() {
                return Err(FolderRefusal::NotFound);
            }
            Ok(FoundFolder {
                real: folder.join(path.as_str()),
                is_there: true,
                entries: entries.into_values().collect(),
            })
        })
    }

    fn names<'a>(
        &'a self,
        folder: &'a Path,
        words: &'a SearchWords,
        most: usize,
    ) -> FolderFuture<'a, Found<(NameMatch, String)>> {
        self.told(folder, |held| {
            let paths = held.files.keys();
            let mut items: Vec<_> = paths
                .filter_map(|path| Some((words.name_match(path)?, path.clone())))
                .collect();
            items.sort();
            let more = items.len() > most;
            items.truncate(most);
            Ok(Found { items, more })
        })
    }

    fn lines<'a>(
        &'a self,
        folder: &'a Path,
        words: &'a SearchWords,
        most: usize,
    ) -> FolderFuture<'a, Found<FoundLine>> {
        self.told(folder, |held| {
            let mut items = Vec::new();
            for (path, bytes) in &held.files {
                let text = String::from_utf8_lossy(bytes);
                for (line, text) in (1..).zip(text.lines()) {
                    if words.typed().iter().all(|word| text.contains(word)) {
                        items.push(FoundLine {
                            path: path.clone(),
                            line,
                            text: text.to_owned(),
                        });
                    }
                }
            }
            let more = items.len() > most;
            items.truncate(most);
            Ok(Found { items, more })
        })
    }

    fn part<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a FolderPath,
        offset: u64,
        most: u64,
    ) -> FolderFuture<'a, Option<FilePart>> {
        self.told(folder, |held| {
            let bytes = held.files.get(path.as_str());
            Ok(bytes.map(|bytes| {
                let start = usize::try_from(offset).unwrap_or(usize::MAX);
                let start = start.min(bytes.len());
                let end = bytes.len().min(start + most as usize);
                FilePart {
                    size: bytes.len() as u64,
                    version: "first".to_owned(),
                    data: (!is_binary(bytes)).then(|| bytes[start..end].to_vec()),
                }
            }))
        })
    }

    fn branch<'a>(&'a self, folder: &'a Path) -> FolderFuture<'a, BranchFacts> {
        self.told(folder, |held| {
            Ok(BranchFacts {
                branch: held.branches.as_ref().and_then(|told| told.current.clone()),
                remotes: held.remotes.clone(),
            })
        })
    }

    fn branches<'a>(&'a self, folder: &'a Path, _: usize) -> FolderFuture<'a, Branches> {
        self.told(folder, |held| {
            held.branches.clone().ok_or(FolderRefusal::NotARepository)
        })
    }
}

type Person = (String, String);

fn person(by: &ConversationCaller) -> Person {
    let who = by.answerer().as_str().to_owned();
    (by.organization_id.as_str().to_owned(), who)
}

const FOLDER: &str = "/project";

pub struct KeptProjectFiles {
    pub folder: Arc<SmallFolder>,
    files: ProjectFiles,
    owners: Mutex<HashMap<ChannelId, Person>>,
}

impl Default for KeptProjectFiles {
    fn default() -> Self {
        let folder = Arc::new(SmallFolder::default());
        Self {
            files: folder.service(),
            folder,
            owners: Mutex::default(),
        }
    }
}

impl KeptProjectFiles {
    fn owners(&self) -> MutexGuard<'_, HashMap<ChannelId, Person>> {
        self.owners.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put(&self, project: ChannelId, owner: &ConversationCaller) {
        self.owners().insert(project, person(owner));
    }

    fn folder_of(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<&'static Path, FilesRefused> {
        let theirs = self.owners().get(project) == Some(&person(by));
        theirs
            .then_some(Path::new(FOLDER))
            .ok_or(FilesRefused::NoProject)
    }
}

#[async_trait]
impl FilesOfProjects for KeptProjectFiles {
    async fn list(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        path: &str,
        after: Option<&str>,
    ) -> Result<Vec<ListedEntry>, FilesRefused> {
        let folder = self.folder_of(by, project)?;
        Ok(self.files.list(folder, path, after).await?)
    }

    async fn search(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        words: &str,
    ) -> Result<Found<SearchHit>, FilesRefused> {
        let folder = self.folder_of(by, project)?;
        Ok(self.files.search(folder, words).await?)
    }

    async fn read(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        path: &str,
        offset: u64,
        most: u64,
    ) -> Result<Option<FilePart>, FilesRefused> {
        let folder = self.folder_of(by, project)?;
        Ok(self.files.read(folder, path, offset, most).await?)
    }

    async fn branch(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<ProjectBranch, FilesRefused> {
        let folder = self.folder_of(by, project)?;
        Ok(self.files.branch(folder).await?)
    }

    async fn branches(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<Branches, FilesRefused> {
        let folder = self.folder_of(by, project)?;
        Ok(self.files.branches(folder).await?)
    }
}
