use super::{
    answer_pages, DirectoryEntry, WalkRefusal, WalkedPath, MAX_DIRECTORY_LIST_ENTRIES,
    MAX_DIRECTORY_READ_BYTES,
};
use crate::domain::{ChannelId, DirectorySubject, DirectorySubjectKind, InvalidDirectoryGrant};
use futures_util::future::BoxFuture;
use nessa_conversation_core::ConversationId;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::sync::{oneshot, watch};

pub const LINKED_FOLDER_TOOL: &str = "linked_folder";
pub const NOT_AWAY: &str =
    "not_away: this chat runs on the person's computer. Use your ordinary file tools";
pub const FOLDER_ASK_WAIT: Duration = Duration::from_secs(600);
pub const MAX_FOLDER_ANSWER_BYTES: usize = 24 * 1024;
pub const MAX_FOLDER_REQUEST_BYTES: usize = 48 * 1024;
const MAX_LINKED_FOLDERS_BYTES: usize = 49_152;
pub const MAX_FOLDER_WHY_CHARS: usize = 500;
const MAX_WAITING: usize = 32;

const ASK_WAITING: &str = "ask_waiting: the person has another folder to answer first";
const CHANGED: &str = "file_changed: it isn't what you read. Read it again, then change it";
const EXISTS: &str = "file_exists: read it first and give its version";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderRequest {
    Ask {
        path: String,
        why: String,
    },
    List {
        path: String,
        after: Option<String>,
    },
    Read {
        path: String,
        offset: usize,
    },
    Write {
        path: String,
        content: String,
        version: Option<String>,
    },
    Edit {
        path: String,
        old: String,
        new: String,
        version: String,
    },
}

impl FolderRequest {
    pub fn path(&self) -> &str {
        match self {
            Self::Ask { path, .. }
            | Self::List { path, .. }
            | Self::Read { path, .. }
            | Self::Write { path, .. }
            | Self::Edit { path, .. } => path,
        }
    }

    fn texts(&self) -> [&str; 3] {
        match self {
            Self::Ask { path, why } => [path, why, ""],
            Self::List { path, after } => [path, after.as_deref().unwrap_or_default(), ""],
            Self::Read { path, .. } => [path, "", ""],
            Self::Write { path, content, .. } => [path, content, ""],
            Self::Edit { path, old, new, .. } => [path, old, new],
        }
    }

    pub fn fits(&self) -> bool {
        let room = |text: &str| json!(text).to_string().len();
        self.texts().into_iter().map(room).sum::<usize>() <= MAX_FOLDER_REQUEST_BYTES
    }

    pub fn is_change(&self) -> bool {
        matches!(self, Self::Write { .. } | Self::Edit { .. })
    }
}

pub trait FarFolders: Send + Sync {
    fn ask(
        &self,
        conversation: ConversationId,
        request: FolderRequest,
        stop: watch::Receiver<bool>,
    ) -> BoxFuture<'_, Result<String, String>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedFolder {
    pub path: String,
}

pub fn link_of(
    project: &ChannelId,
    canonical: &str,
) -> Result<DirectorySubject, InvalidDirectoryGrant> {
    let digest = Sha256::digest(canonical.as_bytes());
    DirectorySubject::new(
        DirectorySubjectKind::Project,
        format!("{}:{digest:x}", project.as_str()),
    )
}

pub fn is_link_of(project: &ChannelId, subject: &DirectorySubject) -> bool {
    subject.kind() == DirectorySubjectKind::Project
        && subject
            .id()
            .split_once(':')
            .is_some_and(|(of, _)| of == project.as_str())
}

pub fn inside<'a>(root: &str, path: &'a str) -> Option<&'a str> {
    Path::new(path).strip_prefix(root).ok()?.to_str()
}

pub(crate) fn fit_one_list<'a>(paths: impl Iterator<Item = &'a String>) -> bool {
    let items: Vec<_> = paths.map(|path| json!({ "path": path })).collect();
    json!(items).to_string().len() <= MAX_LINKED_FOLDERS_BYTES
}

fn version_of(bytes: &[u8]) -> String {
    let digest = format!("{:x}", Sha256::digest(bytes));
    digest[..32].to_owned()
}

fn page(mut entries: Vec<DirectoryEntry>, after: Option<&str>) -> String {
    let is_whole = entries.len() <= MAX_DIRECTORY_LIST_ENTRIES;
    entries.truncate(MAX_DIRECTORY_LIST_ENTRIES);
    let room = MAX_FOLDER_ANSWER_BYTES - r#","complete":false"#.len();
    let mut page = answer_pages::listed_page(room, &entries, after);
    page["complete"] = json!(is_whole);
    page.to_string()
}

fn text_of(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "not_text".to_owned())
}

fn edited(text: &str, old: &str, new: &str) -> Result<String, String> {
    match text.matches(old).count() {
        _ if old.is_empty() => Err("old_text_empty".into()),
        0 => Err("old_text_not_found".into()),
        1 => Ok(text.replacen(old, new, 1)),
        _ => Err("old_text_not_unique: give more of the text around it".into()),
    }
}

pub(crate) fn carry_out(
    request: &FolderRequest,
    file: &dyn WalkedPath,
) -> Result<Result<String, String>, WalkRefusal> {
    let put = |text: &str, was: Option<&[u8]>| {
        if text.len() as u64 > MAX_DIRECTORY_READ_BYTES {
            return Err(WalkRefusal::TooLarge);
        }
        match was {
            None => file.create(text.as_bytes())?,
            Some(was) => match file.replace(was, text.as_bytes()) {
                Err(WalkRefusal::Changed | WalkRefusal::Missing) => {
                    return Ok(Err(CHANGED.into()));
                }
                replaced => replaced?,
            },
        }
        Ok(Ok(
            json!({"written": true, "version": version_of(text.as_bytes())}).to_string(),
        ))
    };
    match request {
        FolderRequest::Ask { .. } => Ok(Err("not_a_file_request".into())),
        FolderRequest::List { after, .. } => {
            let entries = file.list(MAX_DIRECTORY_LIST_ENTRIES + 1)?;
            Ok(Ok(page(entries, after.as_deref())))
        }
        FolderRequest::Read { offset, .. } => {
            let bytes = file.read(MAX_DIRECTORY_READ_BYTES)?;
            let base = json!({"version": version_of(&bytes)});
            Ok(text_of(bytes).and_then(|text| {
                answer_pages::read_page(MAX_FOLDER_ANSWER_BYTES, &text, *offset, &base)
                    .map(|page| page.to_string())
            }))
        }
        FolderRequest::Write {
            content, version, ..
        } => match (file.read(MAX_DIRECTORY_READ_BYTES), version) {
            (Err(WalkRefusal::Missing), None) => match put(content, None) {
                Err(WalkRefusal::Exists) => Ok(Err(EXISTS.into())),
                put => put,
            },
            (Err(WalkRefusal::Missing), Some(_)) => Ok(Err(CHANGED.into())),
            (Err(refusal), _) => Err(refusal),
            (Ok(_), None) => Ok(Err(EXISTS.into())),
            (Ok(now), Some(version)) if version_of(&now) != *version => Ok(Err(CHANGED.into())),
            (Ok(now), Some(_)) => put(content, Some(&now)),
        },
        FolderRequest::Edit {
            old, new, version, ..
        } => {
            let now = file.read(MAX_DIRECTORY_READ_BYTES)?;
            if version_of(&now) != *version {
                return Ok(Err(CHANGED.into()));
            }
            match text_of(now.clone()).and_then(|text| edited(&text, old, new)) {
                Ok(text) => put(&text, Some(&now)),
                Err(error) => Ok(Err(error)),
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderAsk {
    pub id: String,
    pub conversation: String,
    pub project: ChannelId,
    pub path: String,
    pub why: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderAskEnd {
    Allowed,
    Denied,
    NoAnswer,
    LeftProject,
    TakenBack,
    TakenBackDuringAnswer,
}

type Turn = Arc<tokio::sync::Mutex<()>>;

struct Waiting {
    ask: FolderAsk,
    answered: oneshot::Sender<FolderAskEnd>,
    turn: Turn,
}

pub struct Answering {
    pub ask: FolderAsk,
    _turn: tokio::sync::OwnedMutexGuard<()>,
}

#[derive(Default)]
pub struct FolderAsks(Mutex<Vec<Waiting>>);

pub struct Asked {
    asks: Arc<FolderAsks>,
    id: String,
    answer: oneshot::Receiver<FolderAskEnd>,
    turn: Turn,
    ended: Option<FolderAskEnd>,
}

impl Asked {
    pub async fn wait(&mut self, most: Duration) -> FolderAskEnd {
        let answer = match nessa_timer::clock::timeout(most, &mut self.answer).await {
            Ok(answer) => answer.ok(),
            Err(_) => {
                let _turn = self.turn.lock().await;
                self.asks.forget(&self.id);
                self.answer.try_recv().ok()
            }
        };
        *self.ended.insert(answer.unwrap_or(FolderAskEnd::NoAnswer))
    }

    pub fn end(&mut self) -> FolderAskEnd {
        if let Some(ended) = self.ended {
            return ended;
        }
        self.asks.forget(&self.id);
        let ended = self.answer.try_recv().unwrap_or_else(|_| {
            let is_being_answered = self.turn.try_lock().is_err();
            if is_being_answered {
                FolderAskEnd::TakenBackDuringAnswer
            } else {
                FolderAskEnd::TakenBack
            }
        });
        *self.ended.insert(ended)
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        self.asks.forget(&self.id);
    }
}

impl FolderAsks {
    fn list(&self) -> std::sync::MutexGuard<'_, Vec<Waiting>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn of(&self, conversation: &str) -> Option<FolderAsk> {
        let asks = self.list();
        let mut asks = asks.iter().map(|one| &one.ask);
        asks.find(|ask| ask.conversation == conversation).cloned()
    }

    fn forget(&self, id: &str) {
        self.list().retain(|one| one.ask.id != id);
    }

    pub fn find(&self, id: &str) -> Option<FolderAsk> {
        let asks = self.list();
        let mut asks = asks.iter().map(|one| &one.ask);
        asks.find(|ask| ask.id == id).cloned()
    }

    pub async fn answering(&self, id: &str) -> Option<Answering> {
        let turn = {
            let asks = self.list();
            let mut asks = asks.iter();
            asks.find(|one| one.ask.id == id)?.turn.clone()
        };
        let _turn = turn.lock_owned().await;
        let ask = self.find(id)?;
        Some(Answering { ask, _turn })
    }

    pub fn answer(&self, id: &str, end: FolderAskEnd) -> bool {
        let mut asks = self.list();
        let Some(at) = asks.iter().position(|one| one.ask.id == id) else {
            return false;
        };
        asks.swap_remove(at).answered.send(end).is_ok()
    }

    pub fn linked(&self, project: &ChannelId, path: &str) {
        let mut asks = self.list();
        while let Some(at) = asks
            .iter()
            .position(|one| one.ask.project == *project && inside(path, &one.ask.path).is_some())
        {
            let _ = asks.swap_remove(at).answered.send(FolderAskEnd::Allowed);
        }
    }

    pub fn open(self: &Arc<Self>, ask: FolderAsk) -> Result<Asked, String> {
        let (answered, answer) = oneshot::channel();
        let mut asks = self.list();
        let is_waiting = |one: &Waiting| one.ask.conversation == ask.conversation;
        if asks.iter().any(is_waiting) {
            return Err(ASK_WAITING.into());
        }
        if asks.len() >= MAX_WAITING {
            return Err("too_many_asks".into());
        }
        let id = ask.id.clone();
        let turn = Turn::default();
        asks.push(Waiting {
            ask,
            answered,
            turn: turn.clone(),
        });
        Ok(Asked {
            asks: self.clone(),
            id,
            answer,
            turn,
            ended: None,
        })
    }
}
