use super::super::{ConversationFolder, ConversationService};
use crate::application::FolderFileRefusal;
use nessa_changes::domain::{blob_id, BlobHasher, ObjectFormat, ObjectId};
use nessa_conversation_core::ConversationId;
use std::{
    collections::{HashMap, VecDeque},
    path::Path,
    sync::Mutex,
};

const MAX_WATCHED_CONVERSATIONS: usize = 256;
const MAX_HASHED_FILE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
enum DiskBlobState {
    Present(ObjectId),
    Missing,
}

#[derive(Clone, Debug)]
struct TrackedTurnEdits {
    turn_id: String,
    turn_number: u32,
    files: Vec<(String, DiskBlobState)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::application::service) struct RevertedTurnFile {
    pub turn_id: String,
    pub turn_number: u32,
    pub path: String,
}

#[derive(Default)]
pub(super) struct RevertWatch {
    entries: Mutex<(
        VecDeque<ConversationId>,
        HashMap<ConversationId, TrackedTurnEdits>,
    )>,
}

impl RevertWatch {
    fn store(&self, conversation: ConversationId, edits: TrackedTurnEdits) {
        let Ok(mut guard) = self.entries.lock() else {
            return;
        };
        let (order, map) = &mut *guard;
        if !map.contains_key(&conversation) {
            if order.len() >= MAX_WATCHED_CONVERSATIONS {
                if let Some(evicted) = order.pop_front() {
                    map.remove(&evicted);
                }
            }
            order.push_back(conversation.clone());
        }
        map.insert(conversation, edits);
    }

    fn take(&self, conversation: &ConversationId) -> Option<TrackedTurnEdits> {
        let Ok(mut guard) = self.entries.lock() else {
            return None;
        };
        let (order, map) = &mut *guard;
        let removed = map.remove(conversation);
        if removed.is_some() {
            order.retain(|id| id != conversation);
        }
        removed
    }
}

impl ConversationService {
    #[cfg(test)]
    pub(in crate::application::service) async fn snapshot_non_worktree_turn_edits(
        &self,
        id: &ConversationId,
        record: &nessa_agent_ports::agent_execution::sessions::InvocationRecord,
        turn_number: u32,
    ) {
        if self.uses_own_worktree_copy(id) {
            return;
        }
        let Ok(ConversationFolder::Folder(folder)) = self.conversation_folder(id).await else {
            return;
        };
        let paths = nessa_chat_ports::scorecard::edited_relative_paths(&folder, record);
        self.snapshot_non_worktree_turn_edit_paths(
            id,
            &folder,
            record.request.execution_id.as_str(),
            turn_number,
            paths,
        )
        .await;
    }

    pub(in crate::application::service) async fn snapshot_non_worktree_turn_edit_paths(
        &self,
        id: &ConversationId,
        folder: &Path,
        turn_id: &str,
        turn_number: u32,
        paths: Vec<String>,
    ) {
        if paths.is_empty() {
            return;
        }
        let mut files = Vec::with_capacity(paths.len());
        for rel in paths {
            if let Some(state) = self.hash_folder_file(folder, &rel).await {
                files.push((rel, state));
            }
        }
        if !files.is_empty() {
            self.inner.scorecard.revert_watch.store(
                id.clone(),
                TrackedTurnEdits {
                    turn_id: turn_id.to_owned(),
                    turn_number,
                    files,
                },
            );
        }
    }

    pub(in crate::application::service) async fn detect_manual_reverts_before_turn(
        &self,
        id: &ConversationId,
    ) -> Vec<RevertedTurnFile> {
        if self.uses_own_worktree_copy(id) {
            return Vec::new();
        }
        let Some(tracked) = self.inner.scorecard.revert_watch.take(id) else {
            return Vec::new();
        };
        let Ok(ConversationFolder::Folder(folder)) = self.conversation_folder(id).await else {
            return Vec::new();
        };
        let mut reverted = Vec::new();
        for (rel, after_turn) in tracked.files {
            if let Some(now_state) = self.hash_folder_file(&folder, &rel).await {
                if now_state != after_turn {
                    reverted.push(RevertedTurnFile {
                        turn_id: tracked.turn_id.clone(),
                        turn_number: tracked.turn_number,
                        path: rel,
                    });
                }
            }
        }
        reverted
    }

    pub(super) fn uses_own_worktree_copy(&self, id: &ConversationId) -> bool {
        let Some(copies) = self.inner.environment.working_copies() else {
            return false;
        };
        let family = self.thread_family(id);
        copies.keeps(&family).unwrap_or(false)
    }

    async fn hash_folder_file(&self, folder: &Path, relative: &str) -> Option<DiskBlobState> {
        let files = self.inner.publishing.folder_files.as_ref()?;
        match files.open(folder, relative).await {
            Ok(mut file) => {
                if file.size > MAX_HASHED_FILE_BYTES {
                    return None;
                }
                let mut hasher = BlobHasher::new(ObjectFormat::Sha1, file.size);
                loop {
                    match file.chunks.next().await {
                        Ok(Some(chunk)) => hasher.update(&chunk),
                        Ok(None) => break,
                        Err(_) => return None,
                    }
                }
                Some(DiskBlobState::Present(hasher.finish()?))
            }
            Err(FolderFileRefusal::Empty) => {
                Some(DiskBlobState::Present(blob_id(ObjectFormat::Sha1, b"")))
            }
            Err(FolderFileRefusal::NotFound) => Some(DiskBlobState::Missing),
            Err(_) => None,
        }
    }
}
