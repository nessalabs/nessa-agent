use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    SessionsAnswerSetup, SessionsAnswerSetupError, SessionsCloseSetup, SessionsCloseSetupError,
    SessionsGetSetup, SessionsGetSetupError, SessionsRetrySetup, SessionsRetrySetupError,
};
use nessa_contract_sessions::shapes::{
    SessionWorktreeSetup, SessionWorktreeSetupCause as Cause, SessionWorktreeSetupOutcome as Wire,
    SessionWorktreeSetupState as State, SessionsAnswerSetupParams, SessionsCloseSetupParams,
    SessionsGetSetupParams, SessionsGetSetupResult, SessionsRetrySetupParams, SessionsSetupResult,
};
use nessa_conversation::application::{SetupChange, SetupOutcome};
use nessa_conversation::domain::{ChatSetup, SetupStands, SetupTrouble};
use nessa_gateway_frame::{Caller, Handle, Refused};

use crate::{handlers::refused, ChatWorkArea};

fn cause(trouble: SetupTrouble) -> Cause {
    match trouble {
        SetupTrouble::ToolMissing => Cause::ToolMissing,
        SetupTrouble::LockFileOld => Cause::LockFileOld,
        SetupTrouble::NoNetwork => Cause::NoNetwork,
        SetupTrouble::DiskFull => Cause::DiskFull,
        SetupTrouble::TookTooLong => Cause::TookTooLong,
        SetupTrouble::NessaStopped => Cause::NessaStopped,
        SetupTrouble::Unknown => Cause::Unknown,
    }
}

fn shown(setup: ChatSetup) -> SessionWorktreeSetup {
    let (state, at, trouble, said) = match setup.stands {
        SetupStands::Asks => (State::Asks, None, None, None),
        SetupStands::Running { at } => (State::Running, Some(at), None, None),
        SetupStands::Done => (State::Done, None, None, None),
        SetupStands::Failed { at, trouble, said } => {
            (State::Failed, Some(at), Some(trouble), Some(said))
        }
    };
    SessionWorktreeSetup {
        state,
        commands: setup.commands,
        step: at.and_then(|at| at.try_into().ok()),
        cause: trouble.map(cause),
        said: said.filter(|said| !said.is_empty()),
    }
}

fn answer(request_id: String, changed: SetupOutcome) -> SessionsSetupResult {
    SessionsSetupResult {
        request_id,
        outcome: match changed {
            SetupOutcome::Done => Wire::Done,
            SetupOutcome::NothingToAsk => Wire::NothingToAsk,
            SetupOutcome::OtherCommands => Wire::OtherCommands,
            SetupOutcome::NotFailed => Wire::NotFailed,
            SetupOutcome::TurnedOff => Wire::TurnedOff,
        },
    }
}

#[async_trait]
impl Handle<SessionsGetSetup> for ChatWorkArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsGetSetupParams,
    ) -> Result<SessionsGetSetupResult, Refused<SessionsGetSetupError>> {
        let (chat, by) = self
            .opened::<SessionsGetSetup>(caller, &params.session_id, caller.frame())
            .await?;
        let setup = self.work.setup(chat, by).await.map_err(refused)?;
        Ok(SessionsGetSetupResult {
            setup: setup.map(shown),
        })
    }
}

#[async_trait]
impl Handle<SessionsAnswerSetup> for ChatWorkArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsAnswerSetupParams,
    ) -> Result<SessionsSetupResult, Refused<SessionsAnswerSetupError>> {
        let (chat, by) = self
            .opened::<SessionsAnswerSetup>(caller, &params.session_id, &params.request_id)
            .await?;
        let step = SetupChange::Answer {
            commands: params.commands,
            allows: params.allows,
        };
        let changed = self.work.change_setup(chat, by, step).await;
        Ok(answer(params.request_id, changed.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<SessionsRetrySetup> for ChatWorkArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsRetrySetupParams,
    ) -> Result<SessionsSetupResult, Refused<SessionsRetrySetupError>> {
        let (chat, by) = self
            .opened::<SessionsRetrySetup>(caller, &params.session_id, &params.request_id)
            .await?;
        let changed = self
            .work
            .change_setup(chat, by, SetupChange::TryAgain)
            .await;
        Ok(answer(params.request_id, changed.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<SessionsCloseSetup> for ChatWorkArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsCloseSetupParams,
    ) -> Result<SessionsSetupResult, Refused<SessionsCloseSetupError>> {
        let (chat, by) = self
            .opened::<SessionsCloseSetup>(caller, &params.session_id, &params.request_id)
            .await?;
        let changed = self.work.change_setup(chat, by, SetupChange::Close).await;
        Ok(answer(params.request_id, changed.map_err(refused)?))
    }
}
