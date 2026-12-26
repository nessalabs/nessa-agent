use std::sync::Arc;

use async_trait::async_trait;
use nessa_aws_setup::application::{
    Asker, BrowserReturn, BrowserReturns, SignIn, SignInError, SignInView, Visit,
};
use nessa_aws_setup::domain::{AwsAccount, SignInCause, SignInStage};
use nessa_contract_machines::methods::{
    AwsSignInAnswer, AwsSignInAnswerError, AwsSignInBegin, AwsSignInBeginError, AwsSignInCancel,
    AwsSignInCancelError, AwsSignInGet, AwsSignInGetError, AwsSignInRenew, AwsSignInRenewError,
};
use nessa_contract_machines::shapes::{
    AwsSignInAccount, AwsSignInAnswerParams, AwsSignInBeginParams, AwsSignInCancelParams,
    AwsSignInCause, AwsSignInGetResult, AwsSignInRenewParams, AwsSignInResult, AwsSignInStep,
    AwsSignInView,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use tokio::sync::oneshot;

use crate::workspaces::application::{CallbackPage, PendingCallback, SignInCallbacks};
use crate::workspaces::infrastructure::{LoopbackCallbacks, AWS};

pub struct AwsSignInArea {
    pub sign_in: Option<Arc<SignIn>>,
}

impl AwsSignInArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<AwsSignInBegin, _>(&area)
            .on::<AwsSignInRenew, _>(&area)
            .on::<AwsSignInGet, _>(&area)
            .on::<AwsSignInAnswer, _>(&area)
            .on::<AwsSignInCancel, _>(&area)
    }

    fn offered<E>(&self) -> Result<&SignIn, Refused<E>> {
        self.sign_in
            .as_deref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))
    }
}

fn never<E>() -> Refused<E> {
    Refused::UnknownShared(SharedRefusal::Unavailable)
}

fn asker(caller: &Caller, request: String) -> Asker {
    Asker {
        person: caller.principal().as_str().to_owned(),
        request,
    }
}

#[async_trait]
impl Handle<AwsSignInBegin> for AwsSignInArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSignInBeginParams,
    ) -> Result<AwsSignInResult, Refused<AwsSignInBeginError>> {
        self.offered()?
            .begin(
                &params.region,
                params.start_url.as_deref(),
                &asker(caller, params.request_id),
            )
            .map(result)
            .map_err(|error| match error {
                SignInError::UnknownRegion => {
                    Refused::Because(AwsSignInBeginError::AwsRegionUnknown)
                }
                SignInError::Unrecorded(_) => {
                    Refused::Unknown(AwsSignInBeginError::AuditUnavailable)
                }
                SignInError::NoSignIn
                | SignInError::MovedOn
                | SignInError::UnknownProfile
                | SignInError::NoBrowserSignIn => never(),
            })
    }
}

#[async_trait]
impl Handle<AwsSignInRenew> for AwsSignInArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSignInRenewParams,
    ) -> Result<AwsSignInResult, Refused<AwsSignInRenewError>> {
        self.offered()?
            .renew(&params.profile, &asker(caller, params.request_id))
            .await
            .map(result)
            .map_err(|error| match error {
                SignInError::UnknownProfile => {
                    Refused::Because(AwsSignInRenewError::AwsProfileUnknown)
                }
                SignInError::NoBrowserSignIn => {
                    Refused::Because(AwsSignInRenewError::AwsNoBrowserSignIn)
                }
                SignInError::Unrecorded(_) => {
                    Refused::Unknown(AwsSignInRenewError::AuditUnavailable)
                }
                SignInError::NoSignIn | SignInError::MovedOn | SignInError::UnknownRegion => {
                    never()
                }
            })
    }
}

#[async_trait]
impl Handle<AwsSignInGet> for AwsSignInArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AwsSignInGetResult, Refused<AwsSignInGetError>> {
        Ok(AwsSignInGetResult {
            sign_in: self.offered()?.read().map(view),
        })
    }
}

macro_rules! not_taken {
    ($error:ident) => {
        |error| match error {
            SignInError::NoSignIn => Refused::Because($error::AwsSignInNotOpen),
            SignInError::MovedOn => Refused::Because($error::AwsSignInMovedOn),
            SignInError::Unrecorded(_) => Refused::Unknown($error::AuditUnavailable),
            SignInError::UnknownProfile
            | SignInError::NoBrowserSignIn
            | SignInError::UnknownRegion => never(),
        }
    };
}

#[async_trait]
impl Handle<AwsSignInAnswer> for AwsSignInArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSignInAnswerParams,
    ) -> Result<AwsSignInResult, Refused<AwsSignInAnswerError>> {
        self.offered()?
            .choose(
                params.attempt,
                &params.account,
                params.role.as_deref(),
                &asker(caller, params.request_id),
            )
            .map(result)
            .map_err(not_taken!(AwsSignInAnswerError))
    }
}

#[async_trait]
impl Handle<AwsSignInCancel> for AwsSignInArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AwsSignInCancelParams,
    ) -> Result<AwsSignInResult, Refused<AwsSignInCancelError>> {
        self.offered()?
            .cancel(params.attempt, &asker(caller, params.request_id))
            .map(result)
            .map_err(not_taken!(AwsSignInCancelError))
    }
}

fn result(sign_in: SignInView) -> AwsSignInResult {
    AwsSignInResult {
        sign_in: view(sign_in),
    }
}

fn account(account: AwsAccount) -> AwsSignInAccount {
    AwsSignInAccount {
        id: account.id,
        name: account.name,
    }
}

fn cause(cause: SignInCause) -> AwsSignInCause {
    match cause {
        SignInCause::Cancelled => AwsSignInCause::Cancelled,
        SignInCause::Expired => AwsSignInCause::Expired,
        SignInCause::NotAllowed => AwsSignInCause::NotAllowed,
        SignInCause::Refused => AwsSignInCause::Refused,
        SignInCause::Unreachable => AwsSignInCause::Unreachable,
        SignInCause::UnknownAddress => AwsSignInCause::UnknownAddress,
        SignInCause::NoAccess => AwsSignInCause::NoAccess,
        SignInCause::NotSaved => AwsSignInCause::NotSaved,
    }
}

fn view(sign_in: SignInView) -> AwsSignInView {
    let at = |step| AwsSignInView {
        attempt: sign_in.attempt,
        step,
        url: None,
        accounts: None,
        truncated: None,
        account: None,
        roles: None,
        profile: None,
        cause: None,
    };
    match sign_in.stage {
        SignInStage::Opening => at(AwsSignInStep::Opening),
        SignInStage::Waiting { url } => AwsSignInView {
            url: Some(url),
            ..at(AwsSignInStep::Waiting)
        },
        SignInStage::Finishing | SignInStage::Saving => at(AwsSignInStep::Finishing),
        SignInStage::Account {
            accounts,
            truncated,
        } => AwsSignInView {
            accounts: Some(accounts.into_iter().map(account).collect()),
            truncated: Some(truncated),
            ..at(AwsSignInStep::Account)
        },
        SignInStage::Role {
            account: chosen,
            roles,
            truncated,
        } => AwsSignInView {
            account: Some(account(chosen)),
            roles: Some(roles),
            truncated: Some(truncated),
            ..at(AwsSignInStep::Role)
        },
        SignInStage::Done { profile } => AwsSignInView {
            profile: Some(profile),
            ..at(AwsSignInStep::Done)
        },
        SignInStage::Failed(why) => AwsSignInView {
            cause: Some(cause(why)),
            ..at(AwsSignInStep::Failed)
        },
    }
}

pub struct AwsBrowserReturns;

struct AwsReturn(Box<dyn PendingCallback>);

#[async_trait]
impl BrowserReturns for AwsBrowserReturns {
    async fn open(&self) -> std::io::Result<Box<dyn BrowserReturn>> {
        let pending = LoopbackCallbacks(AWS).open().await?;
        Ok(Box::new(AwsReturn(pending)))
    }
}

#[async_trait]
impl BrowserReturn for AwsReturn {
    fn redirect_uri(&self) -> String {
        self.0.redirect_uri()
    }

    async fn arrived(&mut self) -> Option<Visit> {
        let (query, page) = self.0.arrived().await?;
        let (signed_in, told) = oneshot::channel();
        nessa_telemetry::spawn(async move {
            let _ = page.send(match told.await {
                Ok(true) => CallbackPage::Connected,
                Ok(false) | Err(_) => CallbackPage::Failed,
            });
        });
        Some(Visit {
            state: query.state,
            code: query.code,
            error: query.error,
            signed_in,
        })
    }
}
