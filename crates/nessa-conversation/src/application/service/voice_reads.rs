//! What a decision call reads (`voice.read`) and what its brief is written
//! from (`voice.startCall` with an ask): the waiting ask as this service
//! holds it, the chat, its changes and its folder. Every read is admitted
//! only while the ask still waits, and as the caller's own read: the chat
//! as `conversation.read` admits it, its changes and its folder as the
//! Changes view's `changes.read` does.
use super::directory_tools::MAX_DIRECTORY_READ_BYTES;
use super::{
    ConversationCaller, ConversationChanges, ConversationError, ConversationFolder,
    ConversationService,
};
use crate::application::AccessAction;
use crate::application::{ChangesFailure, WalkRefusal};
use crate::domain::voice_reading::{
    chat_brief, chat_page, clip, folder_path, line_diff, secret, text, PathRefusal,
    MAX_DIFF_SIDE_BYTES, MAX_HITS, MAX_LISTED, MAX_SEARCHED_BYTES, MAX_SEARCHED_FILES,
    MAX_SEARCH_DEPTH,
};
use nessa_changes::application::{
    ChangesRead, FileAnswer, FileRequest, FileSide, MAX_FILE_RANGE_BYTES,
};
use nessa_changes::domain::NewSide;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::OwnerAsk;
use std::sync::Arc;

/// One read a decision call asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceRead {
    Chat { skip: usize },
    Changes,
    Change { path: String, offset: usize },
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
                Ok(answer(
                    if text.is_empty() {
                        "No earlier turns are on hand.".into()
                    } else {
                        text
                    },
                    more,
                ))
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
                return Ok(answer(
                    "This chat's folder is not in a repository on this computer.".into(),
                    false,
                ));
            }
        };
        let files = ready.listing.files();
        if files.is_empty() {
            return Ok(answer(
                "Nothing has changed in this chat's repository.".into(),
                false,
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
        let (text, more) = clip(&lines.join("\n"), 0);
        Ok(answer(text, more || ready.listing.truncated()))
    }

    async fn voice_change(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        path: &str,
        offset: usize,
    ) -> Result<VoiceReadAnswer, VoiceReadFailure> {
        if let Err(refused) = folder_path(path) {
            return Ok(answer(path_refusal(refused).into(), false));
        }
        let ready = match self
            .read_changes(caller, id, None)
            .await
            .map_err(changes_failure)?
        {
            ConversationChanges::Read(ChangesRead::Ready(ready)) => ready,
            _ => {
                return Ok(answer(
                    "This chat's folder is not in a repository on this computer.".into(),
                    false,
                ))
            }
        };
        let Some(file) = ready
            .listing
            .files()
            .iter()
            .find(|file| file.path.as_str() == path)
        else {
            return Ok(answer(
                format!("{path} is not among the changed files."),
                false,
            ));
        };
        if file.binary {
            return Ok(answer(format!("{path} is a binary file."), false));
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
                                return Ok(Side::Not(
                                    "too large to show as a diff on a call; read_file reads it",
                                ));
                            }
                            let done =
                                part.is_empty() || data.len() as u64 + part.len() as u64 >= size;
                            data.extend_from_slice(&part);
                            if done {
                                break;
                            }
                        }
                        FileAnswer::Binary => return Ok(Side::Not("a binary file")),
                        FileAnswer::TooLarge { .. } => {
                            return Ok(Side::Not(
                                "too large to show as a diff on a call; read_file reads it",
                            ))
                        }
                        FileAnswer::Changed | FileAnswer::Moved => {
                            return Ok(Side::Not("changing as it is read; ask again in a moment"))
                        }
                        FileAnswer::Missing => return Ok(Side::Not("missing its earlier version")),
                    }
                }
                Ok(match text(&data) {
                    Some(text) => Side::Text(text.to_owned()),
                    None => Side::Not("not a text file"),
                })
            }
        };
        let old = side(FileSide::Old, file.old_blob.is_some()).await?;
        let new = side(FileSide::New, !matches!(file.new_side, NewSide::Absent)).await?;
        match (old, new) {
            (Side::Text(old), Side::Text(new)) => {
                let (text, more) = clip(&line_diff(&old, &new), offset);
                Ok(answer(text, more))
            }
            (Side::Not(why), _) | (_, Side::Not(why)) => {
                Ok(answer(format!("{path} is {why}."), false))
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
            return Ok(answer(
                "This chat has no folder on this computer.".into(),
                false,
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
            Err(_) => answer("This chat's folder is missing.".into(), false),
        })
        .await
        .map_err(|_| VoiceReadFailure::Unavailable)
    }
}

/// One side of a change as the diff takes it, or why it cannot.
enum Side {
    Text(String),
    Not(&'static str),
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
    let entries = match files
        .walk(root, &parts.join("/"))
        .and_then(|walked| walked.list(MAX_LISTED + 1))
    {
        Ok(entries) => entries,
        Err(refused) => return answer(walk_refusal(refused).into(), false),
    };
    let more = entries.len() > MAX_LISTED;
    let lines: Vec<String> = entries
        .iter()
        .take(MAX_LISTED)
        .filter(|entry| !secret(&entry.name))
        .map(|entry| {
            if entry.directory {
                format!("{}/", entry.name)
            } else {
                entry.name.clone()
            }
        })
        .collect();
    if lines.is_empty() {
        return answer("The folder is empty.".into(), false);
    }
    let (text, cut) = clip(&lines.join("\n"), 0);
    answer(text, more || cut)
}

fn read_file(
    files: &dyn crate::application::DirectoryFiles,
    root: &str,
    path: &str,
    offset: usize,
) -> VoiceReadAnswer {
    let parts = match folder_path(path) {
        Ok(parts) if !parts.is_empty() => parts,
        Ok(_) => return answer("Name a file to read.".into(), false),
        Err(refused) => return answer(path_refusal(refused).into(), false),
    };
    let bytes = match files
        .walk(root, &parts.join("/"))
        .and_then(|walked| walked.read(MAX_DIRECTORY_READ_BYTES))
    {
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

fn search(
    files: &dyn crate::application::DirectoryFiles,
    root: &str,
    query: &str,
) -> VoiceReadAnswer {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return answer("Say the words to look for.".into(), false);
    }
    let mut hits: Vec<String> = Vec::new();
    let mut looked = 0;
    let mut read: u64 = 0;
    let mut folders: Vec<(String, usize)> = vec![(String::new(), 0)];
    let mut cut = false;
    while let Some((folder, depth)) = folders.pop() {
        let Ok(mut entries) = files
            .walk(root, &folder)
            .and_then(|walked| walked.list(MAX_LISTED * 5 + 1))
        else {
            continue;
        };
        if entries.len() > MAX_LISTED * 5 {
            entries.truncate(MAX_LISTED * 5);
            cut = true;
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
                cut = true;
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
                cut = true;
                break;
            }
            let Some(contents) = text(&bytes) else {
                continue;
            };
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
        return answer(
            format!("No line in this chat's folder has \"{query}\"."),
            cut,
        );
    }
    let (text, more) = clip(&hits.join("\n"), 0);
    answer(text, more || cut)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::application::DirectoryFiles;
    use crate::infrastructure::LocalDirectoryFiles;

    fn folder() -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(base.join("billing")).unwrap();
        std::fs::create_dir_all(base.join(".git")).unwrap();
        std::fs::write(
            base.join("billing/webhook.rs"),
            "fn handle() {\n    retry_three_times();\n}\n",
        )
        .unwrap();
        std::fs::write(base.join(".env"), "STRIPE_KEY=sk_live_1").unwrap();
        std::fs::write(base.join(".git/config"), "retry_three_times").unwrap();
        std::fs::write(base.join("logo.png"), [0x89, b'P', b'N', b'G', 0, 0, 1]).unwrap();
        std::os::unix::fs::symlink("/etc/hostname", base.join("outside")).unwrap();
        let root = LocalDirectoryFiles.folder(base.to_str().unwrap()).unwrap();
        (dir, root)
    }

    #[test]
    fn dvoice_002_a_listing_leaves_out_hidden_and_secret_entries() {
        let (_dir, root) = folder();
        let listed = list(&LocalDirectoryFiles, &root, "");
        assert!(
            listed.text.contains("billing/") && listed.text.contains("logo.png"),
            "{listed:?}"
        );
        assert!(
            !listed.text.contains(".env") && !listed.text.contains(".git"),
            "{listed:?}"
        );
    }

    #[test]
    fn dvoice_002_a_read_refuses_secrets_binaries_links_and_the_outside() {
        let (_dir, root) = folder();
        let files = LocalDirectoryFiles;
        let read = |path: &str| read_file(&files, &root, path, 0).text;
        assert!(read("billing/webhook.rs").contains("retry_three_times"));
        assert_eq!(
            read(".env"),
            "That file may hold secrets, so it is not read on a call."
        );
        assert_eq!(
            read(".git/config"),
            "That file may hold secrets, so it is not read on a call."
        );
        assert_eq!(read("logo.png"), "That is not a text file.");
        assert_eq!(read("../x"), "That path is outside this chat's folder.");
        assert_eq!(
            read("/etc/hostname"),
            "That path is outside this chat's folder."
        );
        assert!(
            read("outside").starts_with("That "),
            "a link is never followed"
        );
        assert_eq!(read(""), "Name a file to read.");
    }

    #[test]
    fn dvoice_002_a_search_finds_lines_and_never_looks_in_secrets() {
        let (_dir, root) = folder();
        let found = search(&LocalDirectoryFiles, &root, "RETRY_three");
        assert_eq!(found.text, "billing/webhook.rs:2: retry_three_times();");
        assert!(!found.more);
        assert_eq!(
            search(&LocalDirectoryFiles, &root, "  ").text,
            "Say the words to look for."
        );
        assert!(search(&LocalDirectoryFiles, &root, "sk_live")
            .text
            .starts_with("No line"));
    }
}
