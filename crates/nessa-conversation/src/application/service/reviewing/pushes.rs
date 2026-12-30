use super::super::{
    ConversationCaller, ConversationError, ConversationFolder, ConversationService,
};
use crate::application::drive_tools::{command_argv, literal_argv};
use crate::application::AccessAction;
use nessa_changes::domain::{forces_push, Push, PushCommand};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::{
    ConversationPermission, ConversationPermissionAsk, ConversationPermissionOrigin,
    ConversationPush, ConversationPushedCommit,
};
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const PUSH_READ_LIMIT: Duration = Duration::from_secs(3);
const SHELLS: [&str; 3] = ["bash", "sh", "zsh"];

const FOLDER_ARGUMENTS: [&str; 3] = ["cwd", "workdir", "working_directory"];

#[derive(Clone, Default)]
struct Turn(Arc<tokio::sync::Mutex<()>>);

#[derive(Default)]
pub(in crate::application::service) struct PushReads {
    admitting: Turn,
    reading: Turn,
}

pub(super) struct AskedPush {
    command: PushCommand,
    forced: bool,
    folder: Option<PathBuf>,
}

impl Turn {
    async fn take<T: Send + 'static>(
        &self,
        work: impl Future<Output = T> + Send + 'static,
    ) -> Option<T> {
        let held = self.0.clone().lock_owned().await;
        let work = nessa_telemetry::spawn(async move {
            let _held = held;
            work.await
        });
        work.await.ok()
    }
}

impl ConversationService {
    pub(super) async fn push_of(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        asked: AskedPush,
    ) -> Result<Option<ConversationPush>, ConversationError> {
        let Some(live) = self.live_now(id, caller).await? else {
            return Ok(None);
        };
        let forced = asked.forced;
        let read = async {
            let may = self.may_read_push(id, caller, &live.push_reads.admitting);
            match may.await {
                Some(true) => self.read_push(id, &live.push_reads.reading, asked).await,
                _ => None,
            }
        };
        let read = nessa_timer::clock::timeout(PUSH_READ_LIMIT, read).await;
        let push = read.unwrap_or_else(|_| {
            tracing::warn!("a waiting push was not read in time");
            None
        });
        Ok(push.map(|push| push_view(push, forced)))
    }

    async fn may_read_push(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        turn: &Turn,
    ) -> Option<bool> {
        let (service, id, caller) = (self.clone(), id.clone(), caller.clone());
        let admitted = async move {
            let asked = service.admit_changes(&caller, &id, AccessAction::ChangesRead);
            asked.await.is_ok()
        };
        turn.take(admitted).await
    }

    async fn read_push(&self, id: &ConversationId, turn: &Turn, asked: AskedPush) -> Option<Push> {
        let changes = self.inner.reading.changes()?;
        let ConversationFolder::Folder(folder) = self.conversation_folder(id).await.ok()? else {
            return None;
        };
        let read = async move {
            let named = asked.folder.as_deref();
            changes.push(&folder, named, &asked.command).await
        };
        match turn.take(read).await? {
            Ok(push) => push,
            Err(error) => {
                tracing::warn!(?error, "the commits of a waiting push could not be read");
                None
            }
        }
    }
}

pub(super) fn asked_push(review: &ConversationPermission) -> Option<AskedPush> {
    if review.ask != ConversationPermissionAsk::Tool
        || review.origin != ConversationPermissionOrigin::Harness
    {
        return None;
    }
    let arguments: serde_json::Value = serde_json::from_str(&review.arguments_json).ok()?;
    let argv = command_argv(&review.tool_name, &arguments)?;
    let argv = match argv.as_slice() {
        [shell, flag, line] if is_shell(shell) && matches!(flag.as_str(), "-c" | "-lc") => {
            literal_argv(line)?
        }
        _ => argv,
    };
    let command = PushCommand::read(&argv)?;
    let forced = forces_push(&argv);
    let named = FOLDER_ARGUMENTS
        .iter()
        .find_map(|name| arguments.get(name).filter(|folder| !folder.is_null()));
    let folder = match named {
        Some(folder) => Some(folder.as_str()?.into()),
        None => None,
    };
    Some(AskedPush {
        command,
        forced,
        folder,
    })
}

fn is_shell(program: &str) -> bool {
    let name = program.rsplit('/').next().unwrap_or(program);
    SHELLS.contains(&name)
}

fn push_view(push: Push, forced: bool) -> ConversationPush {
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
        forced,
    }
}
