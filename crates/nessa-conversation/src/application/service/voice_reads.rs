use super::directory_tools::MAX_DIRECTORY_READ_BYTES;
use super::{
    ConversationCaller, ConversationChanges, ConversationError, ConversationFolder,
    ConversationService,
};
use crate::application::AccessAction;
use crate::application::{ChangesFailure, WalkRefusal};
use crate::domain::voice_reading::{
    chat_brief, chat_page, clip, folder_path, line_diff, secret, text, Page, PathRefusal,
    MAX_ANSWER_BYTES, MAX_DIFF_SIDE_BYTES, MAX_HITS, MAX_LISTED, MAX_SEARCHED_BYTES,
    MAX_SEARCHED_FILES, MAX_SEARCH_DEPTH,
};
use nessa_changes::application::{
    ChangesRead, FileAnswer, FileRequest, FileSide, MAX_FILE_RANGE_BYTES,
};
use nessa_changes::domain::NewSide;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::OwnerAsk;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceRead {
    Chat { skip: usize },
    Changes,
    Change { path: String, offset: usize },
    Files { path: String },
    File { path: String, offset: usize },
    Search { query: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceReadAnswer {
    pub text: String,
    pub next: Option<u64>,
    pub refused: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceReadFailure {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionForCall {
    pub conversation_id: ConversationId,
    pub title: String,
    pub blocking: bool,
    pub ask: OwnerAsk,
    pub chat: String,
    pub folder: bool,
}

fn stakes_rank(blocking: bool, ask: &OwnerAsk) -> u8 {
    if !blocking {
        return 3;
    }
    if ask.recommended_undo() == Some(nessa_protocol::conversation::view::AskUndo::No) {
        0
    } else {
        1
    }
}

impl ConversationService {
    async fn asked_of_caller(
        &self,
        caller: &ConversationCaller,
        conversation: &ConversationId,
        ask: &OwnerAsk,
    ) -> Result<bool, VoiceReadFailure> {
        let Some(record) =
            super::load_conversation(self.inner.metadata.as_ref(), conversation).await?
        else {
            return Ok(false);
        };
        if self.access().admit(&record, caller).is_err() {
            return Ok(false);
        }
        Ok(self
            .access()
            .asked_of(&record, ask.asked_of.as_deref(), caller)
            .map_err(ConversationError::from)?
            .is_some())
    }

    pub async fn decisions_for_call(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Vec<DecisionForCall>, VoiceReadFailure> {
        let mut waiting = self
            .inner
            .summaries
            .waiting_asks_for_person(&caller.organization_id, caller.answerer())
            .await?;
        waiting.retain(|entry| entry.ask.shown_at_ms.is_some() && entry.ask.access.is_none());
        waiting.sort_by_key(|entry| (stakes_rank(!entry.running, &entry.ask), entry.updated_at_ms));
        let mut decisions = Vec::new();
        for entry in waiting {
            if !self
                .asked_of_caller(caller, &entry.conversation, &entry.ask)
                .await?
            {
                continue;
            }
            let Ok(view) = self.read(entry.conversation.clone(), caller.clone()).await else {
                continue;
            };
            let folder = matches!(
                self.conversation_folder(&entry.conversation).await?,
                ConversationFolder::Folder(_)
            );
            decisions.push(DecisionForCall {
                conversation_id: entry.conversation,
                title: entry.title,
                blocking: !entry.running,
                ask: entry.ask,
                chat: chat_brief(&view),
                folder,
            });
        }
        Ok(decisions)
    }

    pub async fn ask_conversation(
        &self,
        caller: &ConversationCaller,
        ask_id: &str,
    ) -> Result<ConversationId, VoiceReadFailure> {
        let waiting = self
            .inner
            .summaries
            .waiting_asks_for_person(&caller.organization_id, caller.answerer())
            .await?;
        for entry in waiting {
            if entry.ask.ask_id != ask_id
                || entry.ask.shown_at_ms.is_none()
                || entry.ask.access.is_some()
            {
                continue;
            }
            if self
                .asked_of_caller(caller, &entry.conversation, &entry.ask)
                .await?
            {
                return Ok(entry.conversation);
            }
        }
        Err(VoiceReadFailure::NotWaiting)
    }

    pub async fn voice_read_ask(
        &self,
        caller: &ConversationCaller,
        ask_id: &str,
        read: VoiceRead,
    ) -> Result<(ConversationId, VoiceReadAnswer), VoiceReadFailure> {
        let id = self.ask_conversation(caller, ask_id).await?;
        let answer = self.voice_read(caller, &id, ask_id, read).await?;
        Ok((id, answer))
    }

    pub async fn voice_read(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        ask_id: &str,
        read: VoiceRead,
    ) -> Result<VoiceReadAnswer, VoiceReadFailure> {
        let ask = self.waiting_ask(caller, id, ask_id).await?;
        if ask.shown_at_ms.is_none() || ask.access.is_some() {
            return Err(VoiceReadFailure::NotWaiting);
        }
        match read {
            VoiceRead::Chat { skip } => {
                let view = self.read(id.clone(), caller.clone()).await?;
                let page = chat_page(&view, skip);
                Ok(if page.text.is_empty() {
                    told("No earlier turns are on hand.".into())
                } else {
                    paged(page)
                })
            }
            VoiceRead::Changes => self.voice_changes(caller, id).await,
            VoiceRead::Change { path, offset } => {
                self.voice_change(caller, id, &path, offset).await
            }
            VoiceRead::Files { path } => {
                self.in_folder(caller, id, move |files, root| list(files, root, &path))
                    .await
            }
            VoiceRead::File { path, offset } => {
                self.in_folder(caller, id, move |files, root| {
                    read_file(files, root, &path, offset)
                })
                .await
            }
            VoiceRead::Search { query } => {
                self.in_folder(caller, id, move |files, root| search(files, root, &query))
                    .await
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
            .decisions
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
        let ready = match self
            .read_changes(caller, id, None)
            .await
            .map_err(changes_failure)?
        {
            ConversationChanges::Read(ChangesRead::Ready(ready)) => ready,
            ConversationChanges::Read(_) | ConversationChanges::Elsewhere => {
                return Ok(refused(
                    "no_repository",
                    "This chat's folder is not in a repository on this computer.".into(),
                ));
            }
        };
        let files: Vec<_> = ready
            .listing
            .files()
            .iter()
            .filter(|file| folder_path(file.path.as_str()).is_ok())
            .collect();
        if files.is_empty() {
            return Ok(told(
                "Nothing has changed in this chat's repository.".into(),
            ));
        }
        let lines: Vec<String> = files
            .iter()
            .map(|file| {
                format!(
                    "{} {} +{} -{}",
                    file.status.as_str(),
                    file.path,
                    file.additions,
                    file.deletions
                )
            })
            .collect();
        Ok(told(whole_or_noted(
            &lines.join("\n"),
            ready.listing.truncated(),
            "(Not every change is listed.)",
        )))
    }

    async fn voice_change(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        path: &str,
        offset: usize,
    ) -> Result<VoiceReadAnswer, VoiceReadFailure> {
        if let Err(refusal) = folder_path(path) {
            return Ok(path_refused(refusal));
        }
        let ready = match self
            .read_changes(caller, id, None)
            .await
            .map_err(changes_failure)?
        {
            ConversationChanges::Read(ChangesRead::Ready(ready)) => ready,
            _ => {
                return Ok(refused(
                    "no_repository",
                    "This chat's folder is not in a repository on this computer.".into(),
                ))
            }
        };
        let Some(file) = ready
            .listing
            .files()
            .iter()
            .find(|file| file.path.as_str() == path)
        else {
            return Ok(refused(
                "not_changed",
                format!("{path} is not among the changed files."),
            ));
        };
        if file.binary {
            return Ok(refused("binary", format!("{path} is a binary file.")));
        }
        let version = ready.listing.version().as_str().to_owned();
        let old_blob = file.old_blob.as_ref().map(ToString::to_string);
        let new_blob = file.new_blob().map(ToString::to_string);
        let side = |side: FileSide, present: bool| {
            let version = version.clone();
            let old_blob = old_blob.clone();
            let new_blob = new_blob.clone();
            async move {
                if !present {
                    return Ok::<Side, VoiceReadFailure>(Side::Text(String::new()));
                }
                let mut data: Vec<u8> = Vec::new();
                loop {
                    let request = FileRequest {
                        version: version.clone(),
                        path: path.to_owned(),
                        side,
                        old_blob: old_blob.clone(),
                        new_blob: new_blob.clone(),
                        offset: data.len() as u64,
                        max_bytes: MAX_FILE_RANGE_BYTES,
                    };
                    match self
                        .read_change_file(caller, id, request)
                        .await
                        .map_err(changes_failure)?
                    {
                        FileAnswer::Ready {
                            size, data: part, ..
                        } => {
                            if size > MAX_DIFF_SIDE_BYTES {
                                return Ok(Side::Not(TOO_LARGE_CODE, TOO_LARGE));
                            }
                            let done =
                                part.is_empty() || data.len() as u64 + part.len() as u64 >= size;
                            data.extend_from_slice(&part);
                            if done {
                                break;
                            }
                        }
                        FileAnswer::Binary => return Ok(Side::Not("binary", "a binary file")),
                        FileAnswer::TooLarge { .. } => {
                            return Ok(Side::Not(TOO_LARGE_CODE, TOO_LARGE))
                        }
                        FileAnswer::Changed | FileAnswer::Moved => {
                            return Ok(Side::Not(
                                "changing",
                                "changing as it is read; ask again in a moment",
                            ))
                        }
                        FileAnswer::Missing => {
                            return Ok(Side::Not("missing_version", "missing its earlier version"))
                        }
                    }
                }
                Ok(match text(&data) {
                    Some(text) => Side::Text(text.to_owned()),
                    None => Side::Not("not_text", "not a text file"),
                })
            }
        };
        let still_there = !matches!(file.new_side, NewSide::Absent);
        let old = side(FileSide::Old, file.old_blob.is_some()).await?;
        let new = side(FileSide::New, still_there).await?;
        match (old, new) {
            (Side::Text(old), Side::Text(new)) => Ok(match line_diff(&old, &new) {
                Some(diff) => paged(clip(&diff, offset)),
                None => too_large(path, TOO_LONG_CODE, TOO_LONG, still_there),
            }),
            (Side::Not(code, why), _) | (_, Side::Not(code, why)) => {
                Ok(if code == TOO_LARGE_CODE {
                    too_large(path, code, why, still_there)
                } else {
                    refused(code, format!("{path} is {why}."))
                })
            }
        }
    }

    async fn in_folder<F>(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        read: F,
    ) -> Result<VoiceReadAnswer, VoiceReadFailure>
    where
        F: FnOnce(&dyn crate::application::DirectoryFiles, &str) -> VoiceReadAnswer
            + Send
            + 'static,
    {
        self.admit_changes(caller, id, AccessAction::ChangesRead)
            .await
            .map_err(changes_failure)?;
        let ConversationFolder::Folder(folder) = self.conversation_folder(id).await? else {
            return Ok(refused(
                "no_folder",
                "This chat has no folder on this computer.".into(),
            ));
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
            Err(_) => refused("no_folder", "This chat's folder is missing.".into()),
        })
        .await
        .map_err(|_| VoiceReadFailure::Unavailable)
    }
}

enum Side {
    Text(String),
    Not(&'static str, &'static str),
}

const TOO_LARGE: &str = "too large to show as a diff on a call";
const TOO_LARGE_CODE: &str = "too_large";
const TOO_LONG: &str = "too long to show as a diff on a call";
const TOO_LONG_CODE: &str = "too_long";

fn told(text: String) -> VoiceReadAnswer {
    VoiceReadAnswer {
        text,
        next: None,
        refused: None,
    }
}

fn paged(page: Page) -> VoiceReadAnswer {
    VoiceReadAnswer {
        text: page.text,
        next: page.next.map(|next| next as u64),
        refused: None,
    }
}

fn refused(code: &'static str, text: String) -> VoiceReadAnswer {
    VoiceReadAnswer {
        text,
        next: None,
        refused: Some(code),
    }
}

fn path_refused(refusal: PathRefusal) -> VoiceReadAnswer {
    refused(refusal.code(), path_refusal(refusal).into())
}

fn walk_refused(refusal: WalkRefusal) -> VoiceReadAnswer {
    let (code, text) = walk_refusal(refusal);
    refused(code, text.into())
}

fn too_large(path: &str, code: &'static str, why: &str, still_there: bool) -> VoiceReadAnswer {
    let hint = if still_there {
        " read_file reads it as it is now."
    } else {
        ""
    };
    refused(code, format!("{path} is {why}.{hint}"))
}

fn whole_or_noted(text: &str, cut: bool, note: &str) -> String {
    if !cut && text.len() <= MAX_ANSWER_BYTES {
        return text.to_owned();
    }
    let mut end = text.len().min(MAX_ANSWER_BYTES - note.len() - 1);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    if end < text.len() {
        end = text[..end].rfind('\n').unwrap_or(end);
    }
    format!("{}\n{note}", &text[..end])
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

fn walk_refusal(refused: WalkRefusal) -> (&'static str, &'static str) {
    match refused {
        WalkRefusal::Leaves => (
            "leaves_folder",
            "That path leads outside this chat's folder.",
        ),
        WalkRefusal::Missing => ("missing", "Nothing is at that path."),
        WalkRefusal::NotFolder => ("not_a_folder", "Part of that path is a file, not a folder."),
        WalkRefusal::Special => ("special_file", "That is not a regular file or folder."),
        WalkRefusal::TooLarge => (TOO_LARGE_CODE, "That file is too large to read on a call."),
        WalkRefusal::Io | WalkRefusal::Unsupported => ("unreadable", "That could not be read."),
    }
}

fn list(files: &dyn crate::application::DirectoryFiles, root: &str, path: &str) -> VoiceReadAnswer {
    let parts = match folder_path(path) {
        Ok(parts) => parts,
        Err(refusal) => return path_refused(refusal),
    };
    let entries = match files
        .walk(root, &parts.join("/"))
        .and_then(|walked| walked.list(MAX_LISTED * 5 + 1))
    {
        Ok(entries) => entries,
        Err(refusal) => return walk_refused(refusal),
    };
    let readable: Vec<String> = entries
        .iter()
        .filter(|entry| !secret(&entry.name))
        .map(|entry| {
            if entry.directory {
                format!("{}/", entry.name)
            } else {
                entry.name.clone()
            }
        })
        .collect();
    if readable.is_empty() {
        return told(if entries.is_empty() {
            "The folder is empty.".into()
        } else {
            "Nothing in this folder can be read on a call.".into()
        });
    }
    let more = readable.len() > MAX_LISTED || entries.len() > MAX_LISTED * 5;
    told(whole_or_noted(
        &readable[..readable.len().min(MAX_LISTED)].join("\n"),
        more,
        "(Not every entry is listed.)",
    ))
}

fn read_file(
    files: &dyn crate::application::DirectoryFiles,
    root: &str,
    path: &str,
    offset: usize,
) -> VoiceReadAnswer {
    let parts = match folder_path(path) {
        Ok(parts) if !parts.is_empty() => parts,
        Ok(_) => return refused("no_path", "Name a file to read.".into()),
        Err(refusal) => return path_refused(refusal),
    };
    let bytes = match files
        .walk(root, &parts.join("/"))
        .and_then(|walked| walked.read(MAX_DIRECTORY_READ_BYTES))
    {
        Ok(bytes) => bytes,
        Err(refusal) => return walk_refused(refusal),
    };
    match text(&bytes) {
        Some(text) => paged(clip(text, offset)),
        None => refused("not_text", "That is not a text file.".into()),
    }
}

fn search(
    files: &dyn crate::application::DirectoryFiles,
    root: &str,
    query: &str,
) -> VoiceReadAnswer {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return refused("no_query", "Say the words to look for.".into());
    }
    let mut hits: Vec<String> = Vec::new();
    let mut looked = 0;
    let mut read: u64 = 0;
    let mut folders: Vec<(String, usize)> = vec![(String::new(), 0)];
    let mut partial = false;
    let mut stop = false;
    while let Some((folder, depth)) = folders.pop() {
        let Ok(mut entries) = files
            .walk(root, &folder)
            .and_then(|walked| walked.list(MAX_LISTED * 5 + 1))
        else {
            continue;
        };
        if entries.len() > MAX_LISTED * 5 {
            entries.truncate(MAX_LISTED * 5);
            partial = true;
        }
        for entry in entries {
            if secret(&entry.name) || entry.name == "node_modules" || entry.name == "target" {
                continue;
            }
            let path = if folder.is_empty() {
                entry.name.clone()
            } else {
                format!("{folder}/{}", entry.name)
            };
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
                stop = true;
                break;
            }
            let Ok(bytes) = files
                .walk(root, &path)
                .and_then(|walked| walked.read(MAX_DIRECTORY_READ_BYTES))
            else {
                continue;
            };
            read += bytes.len() as u64;
            if read > MAX_SEARCHED_BYTES {
                stop = true;
                break;
            }
            let Some(contents) = text(&bytes) else {
                continue;
            };
            for (number, line) in contents.lines().enumerate() {
                if line.to_lowercase().contains(&needle) {
                    hits.push(format!("{path}:{}: {}", number + 1, line.trim()));
                    if hits.len() == MAX_HITS {
                        return told(whole_or_noted(
                            &hits.join("\n"),
                            true,
                            "(More lines match: use more words to narrow it.)",
                        ));
                    }
                }
            }
        }
        if stop {
            break;
        }
    }
    let unsearched = if partial || stop {
        "\n(Only part of the folder was searched.)"
    } else {
        ""
    };
    if hits.is_empty() {
        return told(format!(
            "No line in the folder searched has \"{query}\".{unsearched}"
        ));
    }
    let joined = hits.join("\n");
    told(if partial || stop {
        whole_or_noted(&joined, true, "(Only part of the folder was searched.)")
    } else {
        whole_or_noted(
            &joined,
            false,
            "(More lines match than fit: use more words to narrow it.)",
        )
    })
}

#[cfg(all(test, unix))]
#[path = "../../../tests/conversation/voice_reads.rs"]
mod tests;
