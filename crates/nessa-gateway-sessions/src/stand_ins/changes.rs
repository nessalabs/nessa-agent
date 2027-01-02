use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Resumption};
use nessa_changes::application::{
    BaseFacts, BlobRead, ChangesError, ChangesFuture, ChangesRead, ChangesService, ChatTurns,
    ComparedWith, FileAnswer, FileRequest, GuideStore, Opened, RepositoryReader, RepositoryRoot,
    SourceError, StoreError, StoreFuture, StoredGuide, Tracked, TurnChanges, TurnPlace, Untracked,
    UntrackedPath, WorktreeRead,
};
use nessa_changes::domain::{
    blob_id, ChangeVersion, ObjectFormat, ObjectId, PullName, Push, PushCommand, RepoPath, TurnName,
};
use nessa_changes::plain_turns::PlainTurns;
use nessa_conversation::application::{ChangesFailure, ConversationCaller, ConversationChanges};
use nessa_conversation::changes_wire::SchemaGuideShape;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;
use serde_json::Value;

use super::BookFault;
use crate::changes::{ChangesRefused, ChatChanges};

pub const REPOSITORY: &str = "/workspace";

#[derive(Debug, Default)]
struct Held {
    files: BTreeMap<String, Vec<u8>>,
    guides: HashMap<PathBuf, StoredGuide>,
    git_fails: Option<SourceError>,
    guides_fail: bool,
}

#[derive(Debug, Default)]
pub struct SmallRepository(Mutex<Held>);

impl SmallRepository {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put(&self, path: &str, bytes: &[u8]) {
        self.held().files.insert(path.to_owned(), bytes.to_vec());
    }

    pub fn fail_git(&self, why: SourceError) {
        self.held().git_fails = Some(why);
    }

    pub fn fail_guides(&self) {
        self.held().guides_fail = true;
    }

    pub fn service(self: &Arc<Self>) -> ChangesService {
        ChangesService::new(
            self.clone(),
            self.clone(),
            Arc::new(SchemaGuideShape::new()),
        )
    }

    fn told<'a, T: Send + 'a>(&self, tell: impl FnOnce(&Held) -> T) -> ChangesFuture<'a, T> {
        let held = self.held();
        let told = match held.git_fails.clone() {
            Some(why) => Err(why),
            None => Ok(tell(&held)),
        };
        Box::pin(async move { told })
    }

    fn guides<'a, T: Send + 'a>(&self, tell: impl FnOnce(&mut Held) -> T) -> StoreFuture<'a, T> {
        let mut held = self.held();
        let told = match held.guides_fail {
            true => Err(StoreError::Unavailable),
            false => Ok(tell(&mut held)),
        };
        Box::pin(async move { told })
    }
}

impl RepositoryReader for SmallRepository {
    fn resolve<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Option<PathBuf>> {
        self.told(|_| Some(folder.to_path_buf()))
    }

    fn open<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Opened> {
        let is_one = folder == Path::new(REPOSITORY);
        self.told(|_| match is_one {
            true => Opened::Repository(RepositoryRoot {
                root: PathBuf::from(REPOSITORY),
                format: ObjectFormat::Sha1,
            }),
            false => Opened::NotRepository,
        })
    }

    fn base<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a ComparedWith>,
    ) -> ChangesFuture<'a, BaseFacts> {
        self.told(|_| BaseFacts {
            name: "small".to_owned(),
            branch: Some("work".to_owned()),
            base_ref: None,
            base_commit: None,
            github: Some("nessalabs/nessa-agent".into()),
        })
    }

    fn push<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a PushCommand,
    ) -> ChangesFuture<'a, Option<Push>> {
        self.told(|_| None)
    }

    fn tracked<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a ObjectId>,
    ) -> ChangesFuture<'a, Tracked> {
        self.told(|_| Tracked::default())
    }

    fn untracked<'a>(&'a self, _: &'a RepositoryRoot, _: usize) -> ChangesFuture<'a, Untracked> {
        self.told(|held| Untracked {
            paths: held
                .files
                .keys()
                .filter_map(|path| RepoPath::parse(path))
                .map(|path| UntrackedPath {
                    path,
                    nested_repository: false,
                    mode: 0o100_644,
                })
                .collect(),
            more: false,
            left_out: false,
        })
    }

    fn worktree<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        path: &'a RepoPath,
        _: u64,
    ) -> ChangesFuture<'a, WorktreeRead> {
        self.told(|held| {
            let bytes = held.files.get(path.as_str()).cloned();
            bytes.map_or(WorktreeRead::Missing, WorktreeRead::Bytes)
        })
    }

    fn hash<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        path: &'a RepoPath,
    ) -> ChangesFuture<'a, Option<ObjectId>> {
        self.told(|held| {
            let bytes = held.files.get(path.as_str())?;
            Some(blob_id(repository.format, bytes))
        })
    }

    fn blob<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a ObjectId,
        _: u64,
    ) -> ChangesFuture<'a, BlobRead> {
        self.told(|_| BlobRead::Missing)
    }
}

impl GuideStore for SmallRepository {
    fn guide<'a>(&'a self, root: &'a Path) -> StoreFuture<'a, Option<StoredGuide>> {
        self.guides(|held| held.guides.get(root).cloned())
    }

    fn put<'a>(&'a self, root: &'a Path, guide: StoredGuide) -> StoreFuture<'a, ()> {
        self.guides(|held| {
            held.guides.insert(root.to_owned(), guide);
        })
    }

    fn forget_written_by<'a>(&'a self, chat: &'a str) -> StoreFuture<'a, ()> {
        self.guides(|held| held.guides.retain(|_, guide| guide.conversation != chat))
    }
}

type Person = (String, String);

#[derive(Default)]
struct Chats {
    owners: HashMap<ConversationId, (Person, bool)>,
    fault: Option<BookFault>,
    asked_by: Vec<ConversationCaller>,
}

pub struct KeptChanges {
    pub repository: Arc<SmallRepository>,
    service: ChangesService,
    turns: Arc<TurnChanges>,
    chats: Mutex<Chats>,
}

impl Default for KeptChanges {
    fn default() -> Self {
        let repository = Arc::new(SmallRepository::default());
        Self {
            service: repository.service(),
            turns: TurnChanges::new(
                repository.clone(),
                Arc::new(PlainTurns::of({
                    let repository = repository.clone();
                    move || repository.held().files.clone()
                })),
            ),
            repository,
            chats: Mutex::default(),
        }
    }
}

fn turn_of(chat: &ConversationId, turn: &ExecutionId) -> TurnName {
    let root = Resumption::of(turn).root().to_owned();
    TurnName::new(&chat.to_string(), &root).expect("a turn's name")
}

fn person(by: &ConversationCaller) -> Person {
    (
        by.organization_id.as_str().to_owned(),
        by.answerer().as_str().to_owned(),
    )
}

fn no(why: impl Into<ChangesFailure>) -> ChangesRefused {
    ChangesRefused {
        why: why.into(),
        applied: Applied::No,
    }
}

impl KeptChanges {
    fn chats(&self) -> MutexGuard<'_, Chats> {
        self.chats.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put(&self, chat: ConversationId, owner: &ConversationCaller, elsewhere: bool) {
        let kept = (person(owner), elsewhere);
        self.chats().owners.insert(chat, kept);
    }

    pub async fn turn_starts(&self, chat: &ConversationId, turn: &str) {
        let execution = ExecutionId::new(turn).expect("a turn's id");
        let at = TurnPlace {
            folder: FOLDER.into(),
            is_own_copy: true,
        };
        let at = move || std::future::ready(Ok(Some(at.clone())));
        let name = turn_of(chat, &execution);
        self.turns.starts(name, turn.to_owned(), at).await;
    }

    pub fn turn_ends(&self, chat: &ConversationId, turn: &str) {
        let execution = ExecutionId::new(turn).expect("a turn's id");
        let name = turn_of(chat, &execution);
        self.turns.ends(&name, std::future::ready(Vec::new()));
    }

    pub fn next(&self, fault: BookFault) {
        self.chats().fault = Some(fault);
    }

    pub fn asked_by(&self) -> Vec<ConversationCaller> {
        self.chats().asked_by.clone()
    }

    fn open(&self, by: &ConversationCaller, chat: &ConversationId) -> Result<bool, ChangesRefused> {
        let mut chats = self.chats();
        chats.asked_by.push(by.clone());
        let theirs = chats.owners.get(chat);
        match theirs.filter(|(owner, _)| owner == &person(by)) {
            Some((_, elsewhere)) => Ok(*elsewhere),
            None => Err(no(ChangesFailure::NotFound)),
        }
    }

    fn reads(&self) -> Result<(), ChangesRefused> {
        match self.chats().fault.take() {
            Some(_) => Err(no(ChangesFailure::Unavailable)),
            None => Ok(()),
        }
    }
}

const FOLDER: &str = REPOSITORY;

#[async_trait]
impl ChatChanges for KeptChanges {
    async fn read(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        kept_version: Option<&str>,
    ) -> Result<ConversationChanges, ChangesRefused> {
        self.reads()?;
        if self.open(by, chat)? {
            return Ok(ConversationChanges::Elsewhere);
        }
        let read: Result<ChangesRead, ChangesError> = match kept_version {
            Some(version) => self.service.read_page(Path::new(FOLDER), version).await,
            None => self.service.read(Path::new(FOLDER), None).await,
        };
        read.map(ConversationChanges::Read).map_err(no)
    }

    async fn turn(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        turn: &ExecutionId,
    ) -> Result<ConversationChanges, ChangesRefused> {
        self.reads()?;
        if self.open(by, chat)? {
            return Ok(ConversationChanges::Elsewhere);
        }
        let name = turn_of(chat, turn);
        let read = self
            .service
            .read_turn(Path::new(FOLDER), &self.turns, &name);
        read.await.map(ConversationChanges::Read).map_err(no)
    }

    async fn turns(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
    ) -> Result<ChatTurns, ChangesRefused> {
        self.reads()?;
        if self.open(by, chat)? {
            return Ok(ChatTurns::default());
        }
        let read = self.turns.turns(Path::new(FOLDER), &chat.to_string()).await;
        read.map_err(|error| no(ChangesError::from(error)))
    }

    async fn file(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        asked: FileRequest,
    ) -> Result<FileAnswer, ChangesRefused> {
        self.reads()?;
        if self.open(by, chat)? {
            return Err(no(ChangesError::Unavailable));
        }
        let read = self.service.file(Path::new(FOLDER), asked).await;
        read.map_err(no)
    }

    async fn guide(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
    ) -> Result<Option<(PathBuf, Option<StoredGuide>)>, ChangesRefused> {
        self.reads()?;
        if self.open(by, chat)? {
            return Ok(None);
        }
        self.service.guide(Path::new(FOLDER)).await.map_err(no)
    }

    async fn set_guide(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesRefused> {
        const LOST: ChangesRefused = ChangesRefused {
            why: ChangesFailure::Unavailable,
            applied: Applied::Unknown,
        };
        let fault = self.chats().fault.take();
        if fault == Some(BookFault::Breaks) {
            return Err(LOST);
        }
        let open = self.open(by, chat).map_err(|refused| ChangesRefused {
            applied: Applied::Unknown,
            ..refused
        });
        if open? {
            return Err(no(ChangesError::Unavailable));
        }
        let writer = chat.to_string();
        let set = self
            .service
            .set_guide(Path::new(FOLDER), None, &writer, version, guide);
        let set = set.await.map_err(|why| ChangesRefused {
            applied: match why {
                ChangesError::StoreUnavailable => Applied::Unknown,
                _ => Applied::No,
            },
            why: why.into(),
        })?;
        match fault {
            Some(_) => Err(LOST),
            None => Ok(set),
        }
    }

    async fn pull_guide(&self, pull: &PullName) -> Result<Option<StoredGuide>, ChangesRefused> {
        self.reads()?;
        self.service.pull_guide(pull).await.map_err(no)
    }
}
