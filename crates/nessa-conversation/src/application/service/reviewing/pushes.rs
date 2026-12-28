use super::super::{
    ConversationCaller, ConversationError, ConversationFolder, ConversationService,
};
use crate::application::drive_tools::{command_argv, literal_argv};
use crate::application::AccessAction;
use nessa_auth_ports::domain::PrincipalId;
use nessa_changes::domain::{Push, PushCommand};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::{
    ConversationPermission, ConversationPermissionAsk, ConversationPermissionOrigin,
    ConversationPush, ConversationPushedCommit,
};
use std::collections::HashMap;
use std::path::{Component, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const PUSH_READ_LIMIT: Duration = Duration::from_secs(3);
const SHELLS: [&str; 3] = ["bash", "sh", "zsh"];

const FOLDER_ARGUMENTS: [&str; 3] = ["cwd", "workdir", "working_directory"];

type Shown = HashMap<Reader, Option<ConversationPush>>;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Reader {
    review: String,
    principal: PrincipalId,
    surface: String,
}

#[derive(Default)]
pub(in crate::application::service) struct ShownPushes {
    shown: Mutex<Shown>,
    turn: Arc<tokio::sync::Mutex<()>>,
}

struct AskedPush {
    command: PushCommand,
    folder: Option<PathBuf>,
}

impl ShownPushes {
    fn shown(&self) -> MutexGuard<'_, Shown> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ConversationService {
    pub(super) async fn push_shown(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        review: &ConversationPermission,
        offset: u64,
    ) -> Result<Option<ConversationPush>, ConversationError> {
        let Some(asked) = asked_push(review) else {
            return Ok(None);
        };
        let Some(live) = self.live_now(id, caller).await? else {
            return Ok(None);
        };
        let reader = Reader {
            review: review.review.clone(),
            principal: caller.principal_id.clone(),
            surface: caller.surface_id.clone(),
        };
        let may = self.admit_changes(caller, id, AccessAction::ChangesRead);
        let may = may.await.is_ok();
        let before = live.shown_pushes.shown().get(&reader).cloned();
        if let (true, Some(before)) = (offset > 0, before) {
            return Ok(before.filter(|_| may));
        }
        let push = match may {
            true => self.read_push(id, &live.shown_pushes.turn, asked).await,
            false => None,
        };
        let push = push.map(push_view);
        let waits = |reader: &Reader| {
            live.permission(|pending| pending.content.key() == reader.review)
                .is_some()
        };
        let mut shown = live.shown_pushes.shown();
        shown.insert(reader, push.clone());
        shown.retain(|reader, _| waits(reader));
        Ok(push)
    }

    async fn read_push(
        &self,
        id: &ConversationId,
        turn: &Arc<tokio::sync::Mutex<()>>,
        asked: AskedPush,
    ) -> Option<Push> {
        let changes = self.inner.reading.changes()?;
        let ConversationFolder::Folder(folder) = self.conversation_folder(id).await.ok()? else {
            return None;
        };
        let folder = within(folder, asked.folder)?;
        let turn = turn.clone();
        let read = async move {
            let held = turn.lock_owned().await;
            let read = nessa_telemetry::spawn(async move {
                let _held = held;
                changes.push(&folder, &asked.command).await
            });
            read.await
        };
        match nessa_timer::clock::timeout(PUSH_READ_LIMIT, read).await {
            Ok(Ok(Ok(push))) => push,
            unread => {
                tracing::warn!(?unread, "the commits of a waiting push could not be read");
                None
            }
        }
    }
}

fn within(chat: PathBuf, named: Option<PathBuf>) -> Option<PathBuf> {
    let Some(named) = named else {
        return Some(chat);
    };
    let folder = chat.join(named);
    let goes_up = folder.components().any(|part| part == Component::ParentDir);
    (!goes_up && folder.starts_with(&chat)).then_some(folder)
}

fn asked_push(review: &ConversationPermission) -> Option<AskedPush> {
    if review.ask != ConversationPermissionAsk::Tool
        || review.origin != ConversationPermissionOrigin::Harness
    {
        return None;
    }
    let arguments: serde_json::Value = serde_json::from_str(&review.arguments_json).ok()?;
    let argv = command_argv(&review.tool_name, &arguments)?;
    let command = match argv.as_slice() {
        [shell, flag, line] if is_shell(shell) && matches!(flag.as_str(), "-c" | "-lc") => {
            PushCommand::read(&literal_argv(line)?)
        }
        argv => PushCommand::read(argv),
    }?;
    let named = FOLDER_ARGUMENTS
        .iter()
        .find_map(|name| arguments.get(name).filter(|folder| !folder.is_null()));
    let folder = match named {
        Some(folder) => Some(folder.as_str()?.into()),
        None => None,
    };
    Some(AskedPush { command, folder })
}

fn is_shell(program: &str) -> bool {
    let name = program.rsplit('/').next().unwrap_or(program);
    SHELLS.contains(&name)
}

fn push_view(push: Push) -> ConversationPush {
    ConversationPush {
        remote: push.remote,
        branch: push.branch,
        commits: push
            .commits
            .into_iter()
            .map(|commit| ConversationPushedCommit {
                id: commit.id.to_string(),
                title: commit.title,
            })
            .collect(),
        more: push.more,
    }
}
