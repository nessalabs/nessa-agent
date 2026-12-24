use async_trait::async_trait;
use nessa_contract_machines::methods::{
    BoatCancelSignIn, BoatConnect, BoatDisconnect, BoatGetStatus, BoatSignIn,
};
use nessa_contract_machines::methods::{
    BoatCancelSignInError, BoatConnectError, BoatDisconnectError, BoatGetStatusError,
    BoatSignInError,
};
use nessa_contract_machines::shapes::{BoatConnectParams, BoatSignInState, BoatStatus as Status};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{ErrorCode, NoParams};

use super::CloudAccountsArea;
use crate::refusing::already_changed;
use crate::workspaces::application::{SignInFailure, SignInState};
use crate::workspaces::domain::{Cloud, CloudConnection, Failure};

fn saving_failed(failure: Failure) -> &'static str {
    match Refused::<BoatConnectError>::from(failure) {
        Refused::Because(code) | Refused::Unknown(code) => code.code(),
        Refused::Shared(code) | Refused::UnknownShared(code) => code.code(),
    }
}

fn sign_in(state: SignInState) -> Option<BoatSignInState> {
    match state {
        SignInState::Idle => None,
        SignInState::Waiting { url } => Some(BoatSignInState {
            state: "waiting".to_owned(),
            url: Some(url),
            cause: None,
        }),
        SignInState::Failed(failure) => {
            let cause = match failure {
                SignInFailure::Denied => "denied",
                SignInFailure::Expired => "expired",
                SignInFailure::Rejected => "rejected",
                SignInFailure::Unreachable => "boat_unreachable",
                SignInFailure::Saving(failure) => saving_failed(failure),
            };
            Some(BoatSignInState {
                state: "failed".to_owned(),
                url: None,
                cause: Some(cause.to_owned()),
            })
        }
    }
}

impl CloudAccountsArea {
    async fn boat(&self) -> Result<Status, Failure> {
        let settings = self.workspaces.settings(Cloud::Boat);
        let settings = settings.ok_or(Failure::Storage)?;
        let door = self.workspaces.boat_sign_in();
        let bare = |state: &str| Status {
            state: state.to_owned(),
            environment: None,
            image: None,
            via: None,
            login: None,
            sign_in_available: Some(door.is_some_and(|door| door.available())),
            sign_in: door.and_then(|door| sign_in(door.state())),
        };
        match settings.read().await {
            Ok(CloudConnection::Boat(saved)) => {
                let via = match &saved.grant {
                    Some(_) => "signIn",
                    None => "token",
                };
                Ok(Status {
                    environment: Some(saved.environment),
                    image: Some(saved.image),
                    via: Some(via.to_owned()),
                    login: saved.grant.map(|grant| grant.login),
                    ..bare("connected")
                })
            }
            Ok(CloudConnection::Agent37(_)) => Err(Failure::Storage),
            Err(Failure::Locked) => Ok(bare("locked")),
            Err(Failure::NotConfigured) => Ok(bare("disconnected")),
            Err(failure) => Err(failure),
        }
    }
}

#[async_trait]
impl Handle<BoatGetStatus> for CloudAccountsArea {
    async fn handle(&self, _: &Caller, _: NoParams) -> Result<Status, Refused<BoatGetStatusError>> {
        Ok(self.boat().await?)
    }
}

#[async_trait]
impl Handle<BoatConnect> for CloudAccountsArea {
    async fn handle(
        &self,
        _: &Caller,
        params: BoatConnectParams,
    ) -> Result<Status, Refused<BoatConnectError>> {
        self.workspaces.save_token(params.token).await?;
        let now = self.boat().await;
        now.map_err(|failure| already_changed(failure.into()))
    }
}

#[async_trait]
impl Handle<BoatSignIn> for CloudAccountsArea {
    async fn handle(&self, _: &Caller, _: NoParams) -> Result<Status, Refused<BoatSignInError>> {
        let door = self.workspaces.boat_sign_in();
        let door = door.ok_or(Refused::Because(BoatSignInError::BoatSignInUnavailable))?;
        door.start().await?;
        let now = self.boat().await;
        now.map_err(|failure| already_changed(failure.into()))
    }
}

#[async_trait]
impl Handle<BoatCancelSignIn> for CloudAccountsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<Status, Refused<BoatCancelSignInError>> {
        if let Some(door) = self.workspaces.boat_sign_in() {
            door.cancel();
        }
        let now = self.boat().await;
        now.map_err(|failure| already_changed(failure.into()))
    }
}

#[async_trait]
impl Handle<BoatDisconnect> for CloudAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<Status, Refused<BoatDisconnectError>> {
        let by = caller.principal().as_str();
        self.workspaces.disconnect(Cloud::Boat, by).await?;
        let now = self.boat().await;
        now.map_err(|failure| already_changed(failure.into()))
    }
}
