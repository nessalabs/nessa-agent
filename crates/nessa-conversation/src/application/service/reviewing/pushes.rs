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
use std::future::Future;
use std::path::PathBuf;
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

#[derive(Clone, Default)]
struct Turn(Arc<tokio::sync::Mutex<()>>);

#[derive(Default)]
pub(in crate::application::service) struct ShownPushes {
    shown: Mutex<Shown>,
    admitting: Turn,
    reading: Turn,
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
        let until = nessa_timer::clock::now() + PUSH_READ_LIMIT;
        let may = self.may_read_push(id, caller, &live.shown_pushes.admitting);
        let may = matches!(
            nessa_timer::clock::timeout_at(until, may).await,
            Ok(Some(true))
        );
        if offset > 0 {
            let before = live.shown_pushes.shown().get(&reader).cloned();
            return match before.ok_or(ConversationError::InvalidInput)? {
                Some(_) if !may => Err(ConversationError::InvalidInput),
                before => Ok(before),
            };
        }
        let push = match may {
            true => {
                let read = self.read_push(id, &live.shown_pushes.reading, asked);
                let read = nessa_timer::clock::timeout_at(until, read).await;
                read.unwrap_or_else(|_| {
                    tracing::warn!("a waiting push was not read in time");
                    None
                })
            }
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
