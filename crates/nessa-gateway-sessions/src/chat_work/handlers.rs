use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    SessionsAddWork, SessionsAddWorkError, SessionsGetWork, SessionsGetWorkError, SessionsUndoWork,
    SessionsUndoWorkError,
};
use nessa_contract_sessions::shapes::{
    SessionWorkOutcome as Wire, SessionWorkStanding, SessionsAddWorkParams, SessionsGetWorkParams,
    SessionsGetWorkResult, SessionsUndoWorkParams, SessionsWorkResult,
};
use nessa_conversation::application::{WorkChange, WorkOutcome};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{Method, ReadBack};

use super::{ChatWorkArea, MOST_FILES};
use crate::door::{open, NotOpened, Opened};
use crate::failed::{told, Failed};

fn refused<E: ReadBack>(failed: Failed) -> Refused<E> {
    told(failed.code.as_str(), None, failed.applied)
}

fn answer(request_id: String, outcome: WorkOutcome) -> SessionsWorkResult {
    let (outcome, mut files) = match outcome {
        WorkOutcome::Conflict(files) => (Wire::Conflict, files),
        WorkOutcome::OpenEdits(files) => (Wire::OpenEdits, files),
        WorkOutcome::Done => (Wire::Done, Vec::new()),
        WorkOutcome::NothingNew => (Wire::NothingNew, Vec::new()),
        WorkOutcome::NothingToUndo => (Wire::NothingToUndo, Vec::new()),
        WorkOutcome::NoWorktree => (Wire::NoWorktree, Vec::new()),
        WorkOutcome::OtherRepository => (Wire::OtherRepository, Vec::new()),
        WorkOutcome::WorktreeUnfinished => (Wire::WorktreeUnfinished, Vec::new()),
        WorkOutcome::WorktreeUnreadable => (Wire::WorktreeUnreadable, Vec::new()),
        WorkOutcome::BranchGone => (Wire::BranchGone, Vec::new()),
        WorkOutcome::BranchInUse => (Wire::BranchInUse, Vec::new()),
        WorkOutcome::BranchMoving => (Wire::BranchMoving, Vec::new()),
        WorkOutcome::ProjectUnfinished => (Wire::ProjectUnfinished, Vec::new()),
    };
    files.truncate(MOST_FILES);
    SessionsWorkResult {
        request_id,
        outcome,
        files,
    }
}

impl ChatWorkArea {
    async fn opened<M: Method>(
        &self,
        caller: &Caller,
        chat: &str,
        request: &str,
    ) -> Result<Opened, Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        open::<M>(self.door.as_ref(), caller, chat, request)
            .await
            .map_err(NotOpened::told)
    }
}

#[async_trait]
impl Handle<SessionsGetWork> for ChatWorkArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsGetWorkParams,
    ) -> Result<SessionsGetWorkResult, Refused<SessionsGetWorkError>> {
        let chat = self
            .opened::<SessionsGetWork>(caller, &params.session_id, caller.frame())
            .await?;
        let work = self.work.standing(chat).await.map_err(refused)?;
        Ok(SessionsGetWorkResult {
            work: work.map(|work| SessionWorkStanding {
                into: work.into,
                can_add: work.can_add,
                can_undo: work.can_undo,
            }),
        })
    }
}

#[async_trait]
impl Handle<SessionsAddWork> for ChatWorkArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsAddWorkParams,
    ) -> Result<SessionsWorkResult, Refused<SessionsAddWorkError>> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self
            .opened::<SessionsAddWork>(caller, chat, &request)
            .await?;
        let outcome = self.work.change(chat, WorkChange::Add).await;
        Ok(answer(request, outcome.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<SessionsUndoWork> for ChatWorkArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsUndoWorkParams,
    ) -> Result<SessionsWorkResult, Refused<SessionsUndoWorkError>> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self
            .opened::<SessionsUndoWork>(caller, chat, &request)
            .await?;
        let outcome = self.work.change(chat, WorkChange::Undo).await;
        Ok(answer(request, outcome.map_err(refused)?))
    }
}
