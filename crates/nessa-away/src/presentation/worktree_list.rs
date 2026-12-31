use super::chat_of;
use crate::{
    application::{CopyListed, CopyStands, HeldWork, NotBroughtBack, NotCleared, OwnCopies},
    domain::AwayError,
};
use async_trait::async_trait;
use nessa_contract_machines::{
    methods::{
        WorktreesGetContents, WorktreesGetContentsError, WorktreesList, WorktreesListError,
        WorktreesRemove, WorktreesRemoveError, WorktreesRestore, WorktreesRestoreError,
    },
    shapes::{
        Worktree, WorktreeContents, WorktreeHeldBy, WorktreeRemoval, WorktreeRestoral,
        WorktreeStands, WorktreesGetContentsParams, WorktreesListResult, WorktreesRemoveParams,
        WorktreesRemoveResult, WorktreesRestoreParams, WorktreesRestoreResult,
    },
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use std::sync::Arc;

const MOST_LISTED: usize = 1_000;

pub struct WorktreeListArea {
    pub copies: Arc<OwnCopies>,
}

fn unavailable(error: &AwayError) -> SharedRefusal {
    tracing::warn!(%error, "the worktrees can't be read or changed");
    SharedRefusal::Unavailable
}

impl WorktreeListArea {
    pub fn not_set_up() -> Routes {
        Routes::new()
            .not_set_up::<WorktreesList>()
            .not_set_up::<WorktreesGetContents>()
            .not_set_up::<WorktreesRemove>()
            .not_set_up::<WorktreesRestore>()
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<WorktreesList, _>(&area)
            .on::<WorktreesGetContents, _>(&area)
            .on::<WorktreesRemove, _>(&area)
            .on::<WorktreesRestore, _>(&area)
    }
}

fn held_by(work: HeldWork) -> WorktreeHeldBy {
    match work {
        HeldWork::OtherRepository => WorktreeHeldBy::OtherRepository,
        HeldWork::GitAtWork => WorktreeHeldBy::GitAtWork,
        HeldWork::NoCommit => WorktreeHeldBy::HiddenChanges,
        HeldWork::NoBranch | HeldWork::NotWhole => WorktreeHeldBy::NotWhole,
    }
}

fn listed(CopyListed { copy, stands }: CopyListed) -> Worktree {
    let (stands, removed_at_ms, goes_at_ms) = match stands {
        CopyStands::Used => (WorktreeStands::Used, None, None),
        CopyStands::Kept { goes_at_ms } => (WorktreeStands::Kept, None, goes_at_ms),
        CopyStands::Removed { at_ms } => (WorktreeStands::Removed, Some(at_ms), None),
    };
    Worktree {
        session_id: copy.chat,
        project: copy.project.to_string_lossy().into_owned(),
        branch: copy.branch,
        folder: copy.folder.to_string_lossy().into_owned(),
        stands,
        removed_at_ms,
        goes_at_ms,
    }
}

#[async_trait]
impl Handle<WorktreesList> for WorktreeListArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<WorktreesListResult, Refused<WorktreesListError>> {
        let all = self.copies.list().await;
        let mut all = all.map_err(|error| Refused::Shared(unavailable(&error)))?;
        let truncated = all.len() > MOST_LISTED;
        all.truncate(MOST_LISTED);
        Ok(WorktreesListResult {
            items: all.into_iter().map(listed).collect(),
            truncated,
        })
    }
}

#[async_trait]
impl Handle<WorktreesGetContents> for WorktreeListArea {
    async fn handle(
        &self,
        _: &Caller,
        params: WorktreesGetContentsParams,
    ) -> Result<WorktreeContents, Refused<WorktreesGetContentsError>> {
        let chat = chat_of("look", &params.session_id)?;
        match self.copies.look_into(&chat).await {
            Ok(Some(look)) => Ok(WorktreeContents {
                frees_bytes: Some(look.frees_bytes),
                held_by: look.held_by.map(held_by),
            }),
            Ok(None) => Ok(WorktreeContents {
                frees_bytes: None,
                held_by: None,
            }),
            Err(error) => Err(Refused::Shared(unavailable(&error))),
        }
    }
}

#[async_trait]
impl Handle<WorktreesRemove> for WorktreeListArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorktreesRemoveParams,
    ) -> Result<WorktreesRemoveResult, Refused<WorktreesRemoveError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let who = caller.principal().as_str();
        let outcome = match self.copies.clear_kept(&chat, who).await {
            Ok(()) => WorktreeRemoval::Done,
            Err(NotCleared::NotKept) => WorktreeRemoval::NotKept,
            Err(NotCleared::Held(held)) => match held_by(held) {
                WorktreeHeldBy::OtherRepository => WorktreeRemoval::OtherRepository,
                WorktreeHeldBy::GitAtWork => WorktreeRemoval::GitAtWork,
                WorktreeHeldBy::HiddenChanges => WorktreeRemoval::HiddenChanges,
                WorktreeHeldBy::NotWhole => WorktreeRemoval::NotWhole,
            },
            Err(NotCleared::Failed(error)) => {
                return Err(Refused::UnknownShared(unavailable(&error)))
            }
        };
        Ok(WorktreesRemoveResult { outcome })
    }
}

#[async_trait]
impl Handle<WorktreesRestore> for WorktreeListArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorktreesRestoreParams,
    ) -> Result<WorktreesRestoreResult, Refused<WorktreesRestoreError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let who = caller.principal().as_str();
        let outcome = match self.copies.bring_back(&chat, who).await {
            Ok(()) => WorktreeRestoral::Done,
            Err(NotBroughtBack::NotRemoved) => WorktreeRestoral::NotRemoved,
            Err(NotBroughtBack::NoProject) => WorktreeRestoral::NoProject,
            Err(NotBroughtBack::FolderTaken) => WorktreeRestoral::FolderTaken,
            Err(NotBroughtBack::Failed(error)) => {
                return Err(Refused::UnknownShared(unavailable(&error)))
            }
        };
        Ok(WorktreesRestoreResult { outcome })
    }
}
