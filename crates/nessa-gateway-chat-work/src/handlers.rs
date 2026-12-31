use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    SessionsAddWork, SessionsAddWorkError, SessionsGetWork, SessionsGetWorkError, SessionsUndoWork,
    SessionsUndoWorkError,
};
use nessa_contract_sessions::shapes::{
    SessionWorkOutcome as Wire, SessionWorkStanding, SessionsAddWorkParams, SessionsGetWorkParams,
    SessionsGetWorkResult, SessionsUndoWorkParams, SessionsWorkResult,
};
use nessa_conversation::application::{ConversationCaller, WorkChange, WorkOutcome};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{Applied, Method, ReadBack, Reason, SharedRefusal};
use nessa_session_view::domain::ConversationId;

use crate::{ChatWorkArea, Failed, MOST_FILES};

fn reason<E: ReadBack>(code: &str) -> Reason<E> {
    E::from_wire(code, None).map_or_else(
        || Reason::Shared(SharedRefusal::from_code(code).unwrap_or(SharedRefusal::Unavailable)),
        Reason::Own,
    )
}

pub(crate) fn refused<E: ReadBack>(Failed { code, applied }: Failed) -> Refused<E> {
    let reason = reason(code.as_str());
    match applied {
        Applied::No => Refused::nothing_done(reason),
        Applied::Unknown => Refused::maybe_done(reason),
    }
}

fn answer(request_id: String, outcome: WorkOutcome) -> SessionsWorkResult {
    let (outcome, mut files) = match outcome {
        WorkOutcome::Conflict(files) => (Wire::Conflict, files),
        WorkOutcome::Combining(files) => (Wire::Combining, files),
        WorkOutcome::OpenEdits(files) => (Wire::OpenEdits, files),
        WorkOutcome::Done => (Wire::Done, Vec::new()),
        WorkOutcome::NothingNew => (Wire::NothingNew, Vec::new()),
        WorkOutcome::NothingToUndo => (Wire::NothingToUndo, Vec::new()),
        WorkOutcome::NoWorktree => (Wire::NoWorktree, Vec::new()),
        WorkOutcome::OtherRepository => (Wire::OtherRepository, Vec::new()),
        WorkOutcome::WorktreeUnfinished => (Wire::WorktreeUnfinished, Vec::new()),
        WorkOutcome::WorktreeUnreadable => (Wire::WorktreeUnreadable, Vec::new()),
        WorkOutcome::WorktreeOnOtherBranch => (Wire::WorktreeOnOtherBranch, Vec::new()),
        WorkOutcome::BranchGone => (Wire::BranchGone, Vec::new()),
        WorkOutcome::BranchInUse => (Wire::BranchInUse, Vec::new()),
        WorkOutcome::BranchMoving => (Wire::BranchMoving, Vec::new()),
        WorkOutcome::BeingSetUp => (Wire::BeingSetUp, Vec::new()),
        WorkOutcome::ProjectUnfinished => (Wire::ProjectUnfinished, Vec::new()),
    };
    let truncated = files.len() > MOST_FILES;
    files.truncate(MOST_FILES);
    SessionsWorkResult {
        request_id,
        outcome,
        files,
        truncated,
    }
}

impl ChatWorkArea {
    pub(crate) async fn opened<M: Method>(
        &self,
        caller: &Caller,
        chat: &str,
        request: &str,
    ) -> Result<(ConversationId, ConversationCaller), Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        let chat = ConversationId::new(chat)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        let by = self.door.open(M::NAME, caller, &chat, request.to_owned());
        let by = by.await;
        Ok((
            chat,
            by.map_err(|code| Refused::nothing_done(reason(code)))?,
        ))
    }
}

#[async_trait]
impl Handle<SessionsGetWork> for ChatWorkArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsGetWorkParams,
    ) -> Result<SessionsGetWorkResult, Refused<SessionsGetWorkError>> {
        let (chat, by) = self
            .opened::<SessionsGetWork>(caller, &params.session_id, caller.frame())
            .await?;
        let work = self.work.standing(chat, by).await.map_err(refused)?;
        Ok(SessionsGetWorkResult {
            work: work.map(|mut work| {
                work.unsolved.truncate(MOST_FILES);
                SessionWorkStanding {
                    into: work.into,
                    can_add: work.can_add,
                    can_undo: work.can_undo,
                    combining: work.combining,
                    unsolved: work.unsolved,
                }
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
        let (chat, by) = self
            .opened::<SessionsAddWork>(caller, chat, &request)
            .await?;
        let outcome = self.work.change(chat, by, WorkChange::Add).await;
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
        let (chat, by) = self
            .opened::<SessionsUndoWork>(caller, chat, &request)
            .await?;
        let outcome = self.work.change(chat, by, WorkChange::Undo).await;
        Ok(answer(request, outcome.map_err(refused)?))
    }
}
