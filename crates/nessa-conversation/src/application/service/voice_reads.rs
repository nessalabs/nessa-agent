//! What a decision call reads (`voice.read`) and what its brief is written
//! from (`voice.startCall` with an ask): the waiting ask as this service
//! holds it, the chat, its changes and its folder. Every read is admitted as
//! the caller's own read of that chat, and only while the ask still waits.
use super::{ConversationCaller, ConversationChanges, ConversationError, ConversationFolder, ConversationService};
use crate::application::{ChangesFailure, WalkRefusal};
use crate::domain::voice_reading::{
    chat_brief, chat_page, clip, folder_path, line_diff, secret, text, PathRefusal, MAX_FILE_BYTES,
    MAX_HITS, MAX_LISTED, MAX_SEARCHED_FILES, MAX_SEARCH_DEPTH,
};
use nessa_changes::application::{ChangesRead, FileAnswer, FileRequest, FileSide, MAX_FILE_RANGE_BYTES};
use nessa_changes::domain::NewSide;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::OwnerAsk;
use std::sync::Arc;

/// One read a decision call asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceRead {
    Chat { skip: usize },
    Changes,
    Change { path: String },
    Files { path: String },
    File { path: String, offset: usize },
    Search { query: String },
}

/// What a read tells the voice, and whether more follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceReadAnswer {
    pub text: String,
    pub more: bool,
}

/// Why a read or a brief was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceReadFailure {
    /// The ask is not waiting in that chat, or is not the caller's.
    NotWaiting,
    NotFound,
    Unavailable,
}

impl From<ConversationError> for VoiceReadFailure {
    fn from(error: ConversationError) -> Self {
        match error {
            ConversationError::NotFound => Self::NotFound,
            _ => Self::Unavailable,
        }
    }
}

/// What a decision call's brief is written from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionForCall {
    pub ask: OwnerAsk,
    /// The latest turns of the chat, as plain text.
    pub chat: String,
    /// Whether the chat has a folder the voice can read.
    pub folder: bool,
}

impl ConversationService {
    /// The caller's waiting ask `ask_id` in `id`, with the chat it came
    /// from, for a decision call's brief.
    pub async fn decision_for_call(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        ask_id: &str,
    ) -> Result<DecisionForCall, VoiceReadFailure> {
        let ask = self.waiting_ask(caller, id, ask_id).await?;
        let view = self.read(id.clone(), caller.clone()).await?;
        let folder = matches!(
            self.conversation_folder(id).await?,
            ConversationFolder::Folder(_)
        );
        Ok(DecisionForCall {
            ask,
            chat: chat_brief(&view),
            folder,
        })
    }

    /// Answer `read` for a call about the caller's ask `ask_id` in `id`.
    pub async fn voice_read(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        ask_id: &str,
        read: VoiceRead,
    ) -> Result<VoiceReadAnswer, VoiceReadFailure> {
        self.waiting_ask(caller, id, ask_id).await?;
        match read {
            VoiceRead::Chat { skip } => {
                let view = self.read(id.clone(), caller.clone()).await?;
                let (text, more) = chat_page(&view, skip);
                Ok(answer(if text.is_empty() { "No earlier turns are on hand.".into() } else { text }, more))
            }
            VoiceRead::Changes => self.voice_changes(caller, id).await,
            VoiceRead::Change { path } => self.voice_change(caller, id, &path).await,
            VoiceRead::Files { path } => self.in_folder(id, move |files, root| list(files, root, &path)).await,
            VoiceRead::File { path, offset } => {
                self.in_folder(id, move |files, root| read_file(files, root, &path, offset)).await
            }
            VoiceRead::Search { query } => {
                self.in_folder(id, move |files, root| search(files, root, &query)).await
            }
        }
    }

    async fn waiting_ask(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        ask_id: &str,
    ) -> Result<OwnerAsk, VoiceReadFailure> {
        self.decisions(id.clone(), caller.clone())
            .await?
            .into_iter()
            .find(|decision| decision.outcome.is_none() && decision.ask.ask_id == ask_id)
            .map(|decision| decision.ask)
            .ok_or(VoiceReadFailure::NotWaiting)
    }

    async fn voice_changes(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<VoiceReadAnswer, VoiceReadFailure> {
        let ready = match self.read_changes(caller, id, None).await.map_err(changes_failure)? {
            ConversationChanges::Read(ChangesRead::Ready(ready)) => ready,
            ConversationChanges::Read(_) | ConversationChanges::Elsewhere => {
                return Ok(answer("This chat's folder is not in a repository on this computer.".into(), false));
            }
        };
        let files = ready.listing.files();
        if files.is_empty() {
            return Ok(answer("Nothing has changed in this chat's repository.".into(), false));
        }
        let lines: Vec<String> = files
            .iter()
            .map(|file| format!("{} {} +{} -{}", file.status.as_str(), file.path, file.additions, file.deletions))
            .collect();
        let (text, more) = clip(&lines.join("\n"), 0);
        Ok(answer(text, more || ready.listing.truncated()))
    }

    async fn voice_change(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        path: &str,
    ) -> Result<VoiceReadAnswer, VoiceReadFailure> {
        if let Err(refused) = folder_path(path) {
            return Ok(answer(path_refusal(refused).into(), false));
        }
        let ready = match self.read_changes(caller, id, None).await.map_err(changes_failure)? {
            ConversationChanges::Read(ChangesRead::Ready(ready)) => ready,
            _ => return Ok(answer("This chat's folder is not in a repository on this computer.".into(), false)),
        };
        let Some(file) = ready.listing.files().iter().find(|file| file.path.as_str() == path) else {
            return Ok(answer(format!("{path} is not among the changed files."), false));
        };
        if file.binary {
            return Ok(answer(format!("{path} is a binary file."), false));
        }
        let version = ready.listing.version().as_str().to_owned();
        let old_blob = file.old_blob.as_ref().map(ToString::to_string);
        let new_blob = file.new_blob().map(ToString::to_string);
        let side = |side: FileSide, present: bool| {
            let request = FileRequest {
                version: version.clone(),
                path: path.to_owned(),
                side,
                old_blob: old_blob.clone(),
                new_blob: new_blob.clone(),
                offset: 0,
                max_bytes: MAX_FILE_RANGE_BYTES,
            };
            async move {
                if !present {
                    return Ok::<String, VoiceReadFailure>(String::new());
                }
                match self.read_change_file(caller, id, request).await.map_err(changes_failure)? {
                    FileAnswer::Ready { data, .. } => Ok(text(&data).unwrap_or_default().to_owned()),
                    _ => Ok(String::new()),
                }
            }
        };
        let old = side(FileSide::Old, file.old_blob.is_some()).await?;
        let new = side(FileSide::New, !matches!(file.new_side, NewSide::Absent)).await?;
        let (text, more) = clip(&line_diff(&old, &new), 0);
        Ok(answer(text, more))
    }

    async fn in_folder<F>(&self, id: &ConversationId, read: F) -> Result<VoiceReadAnswer, VoiceReadFailure>
    where
        F: FnOnce(&dyn crate::application::DirectoryFiles, &str) -> VoiceReadAnswer + Send + 'static,
    {
        let ConversationFolder::Folder(folder) = self.conversation_folder(id).await? else {
            return Ok(answer("This chat has no folder on this computer.".into(), false));
        };
        let files: Arc<dyn crate::application::DirectoryFiles> = self
            .inner
            .directory_files
            .get()
            .cloned()
            .ok_or(VoiceReadFailure::Unavailable)?;
        let folder = folder.to_string_lossy().into_owned();
        tokio::task::spawn_blocking(move || match files.folder(&folder) {
            Ok(root) => read(files.as_ref(), &root),
            Err(_) => answer("This chat's folder is missing.".into(), false),
        })
        .await
        .map_err(|_| VoiceReadFailure::Unavailable)
    }
}

fn answer(text: String, more: bool) -> VoiceReadAnswer {
    VoiceReadAnswer { text, more }
}

fn changes_failure(failure: ChangesFailure) -> VoiceReadFailure {
    match failure {
        ChangesFailure::NotFound => VoiceReadFailure::NotFound,
        ChangesFailure::Unavailable | ChangesFailure::Changes(_) => VoiceReadFailure::Unavailable,
    }
}

fn path_refusal(refused: PathRefusal) -> &'static str {
    match refused {
        PathRefusal::Outside => "That path is outside this chat's folder.",
        PathRefusal::Secret => "That file may hold secrets, so it is not read on a call.",
    }
}

fn walk_refusal(refused: WalkRefusal) -> &'static str {
    match refused {
        WalkRefusal::Leaves => "That path leads outside this chat's folder.",
        WalkRefusal::Missing => "Nothing is at that path.",
        WalkRefusal::NotFolder => "Part of that path is a file, not a folder.",
        WalkRefusal::Special => "That is not a regular file or folder.",
        WalkRefusal::TooLarge => "That file is too large to read on a call.",
        WalkRefusal::Io | WalkRefusal::Unsupported => "That could not be read.",
    }
}

fn list(files: &dyn crate::application::DirectoryFiles, root: &str, path: &str) -> VoiceReadAnswer {
    let parts = match folder_path(path) {
        Ok(parts) => parts,
        Err(refused) => return answer(path_refusal(refused).into(), false),
    };
    let entries = match files.walk(root, &parts.join("/")).and_then(|walked| walked.list(MAX_LISTED + 1)) {
        Ok(entries) => entries,
        Err(refused) => return answer(walk_refusal(refused).into(), false),
    };
    let more = entries.len() > MAX_LISTED;
    let lines: Vec<String> = entries
        .iter()
        .take(MAX_LISTED)
        .filter(|entry| !secret(&entry.name))
        .map(|entry| if entry.directory { format!("{}/", entry.name) } else { entry.name.clone() })
        .collect();
    if lines.is_empty() {
        return answer("The folder is empty.".into(), false);
    }
    let (text, cut) = clip(&lines.join("\n"), 0);
    answer(text, more || cut)
}

fn read_file(files: &dyn crate::application::DirectoryFiles, root: &str, path: &str, offset: usize) -> VoiceReadAnswer {
    let parts = match folder_path(path) {
        Ok(parts) if !parts.is_empty() => parts,
        Ok(_) => return answer("Name a file to read.".into(), false),
        Err(refused) => return answer(path_refusal(refused).into(), false),
    };
    let bytes = match files.walk(root, &parts.join("/")).and_then(|walked| walked.read(MAX_FILE_BYTES)) {
        Ok(bytes) => bytes,
        Err(refused) => return answer(walk_refusal(refused).into(), false),
    };
    match text(&bytes) {
        Some(text) => {
            let (text, more) = clip(text, offset);
            answer(text, more)
        }
        None => answer("That is not a text file.".into(), false),
    }
}

fn search(files: &dyn crate::application::DirectoryFiles, root: &str, query: &str) -> VoiceReadAnswer {
    let needle = query.to_lowercase();
    let mut hits: Vec<String> = Vec::new();
    let mut looked = 0;
    let mut folders: Vec<(String, usize)> = vec![(String::new(), 0)];
    let mut cut = false;
    while let Some((folder, depth)) = folders.pop() {
        let Ok(entries) = files.walk(root, &folder).and_then(|walked| walked.list(MAX_LISTED * 5)) else {
            continue;
        };
        for entry in entries {
            if secret(&entry.name) || entry.name == "node_modules" || entry.name == "target" {
                continue;
            }
            let path = if folder.is_empty() { entry.name.clone() } else { format!("{folder}/{}", entry.name) };
            if entry.directory {
                if depth < MAX_SEARCH_DEPTH {
                    folders.push((path, depth + 1));
                }
                continue;
            }
            if !entry.file {
                continue;
            }
            looked += 1;
            if looked > MAX_SEARCHED_FILES {
                cut = true;
                break;
            }
            let Ok(bytes) = files.walk(root, &path).and_then(|walked| walked.read(MAX_FILE_BYTES)) else {
                continue;
            };
            let Some(contents) = text(&bytes) else { continue };
            for (number, line) in contents.lines().enumerate() {
                if line.to_lowercase().contains(&needle) {
                    hits.push(format!("{path}:{}: {}", number + 1, line.trim()));
                    if hits.len() == MAX_HITS {
                        let (text, _) = clip(&hits.join("\n"), 0);
                        return answer(text, true);
                    }
                }
            }
        }
        if cut {
            break;
        }
    }
    if hits.is_empty() {
        return answer(format!("No line in this chat's folder has \"{query}\"."), cut);
    }
    let (text, more) = clip(&hits.join("\n"), 0);
    answer(text, more || cut)
}
