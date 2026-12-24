use async_trait::async_trait;
use nessa_contract_desk::methods::{
    TerminalsClose, TerminalsDeleteSaved, TerminalsGetResumeSettings, TerminalsRename,
    TerminalsSetResumeSettings,
};
use nessa_contract_desk::methods::{
    TerminalsCloseError, TerminalsDeleteSavedError, TerminalsGetResumeSettingsError,
    TerminalsRenameError, TerminalsSetResumeSettingsError,
};
use nessa_contract_desk::shapes::{
    TerminalResumeState, TerminalsCloseParams, TerminalsDeleteSavedParams, TerminalsRenameParams,
    TerminalsSetResumeSettingsParams as SettingsOnTheWire,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::{NoParams, SharedRefusal};

use super::refusals::{not_closed, not_forgotten, not_renamed, not_set};
use super::shapes::{resume_state, settings_from_wire};
use super::TerminalsArea;
use crate::terminal::{named, TerminalLink};

fn state(link: &TerminalLink) -> Option<TerminalResumeState> {
    let hub = link.hub().ok()?;
    let settings = hub.resume_settings()?;
    Some(resume_state(&settings, hub.saved_programs(link.owner())))
}

#[async_trait]
impl Handle<TerminalsClose> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        TerminalsCloseParams { terminal_id }: TerminalsCloseParams,
    ) -> Result<EmptyResult, Refused<TerminalsCloseError>> {
        let by = caller.principal().as_str().to_owned();
        self.on_its_link(caller, move |link| {
            link.close(&terminal_id).map_err(not_closed)?;
            tracing::info!(
                terminal = %terminal_id,
                principal = %link.owner().principal,
                %by,
                "terminal closed"
            );
            Ok(EmptyResult {})
        })
        .await
        .unwrap_or(Err(Refused::Because(TerminalsCloseError::Unavailable)))
    }
}

#[async_trait]
impl Handle<TerminalsRename> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalsRenameParams,
    ) -> Result<EmptyResult, Refused<TerminalsRenameError>> {
        let title = named(&params.title).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        self.on_its_link(caller, move |link| link.rename(&params.terminal_id, title))
            .await
            .ok_or(Refused::Because(TerminalsRenameError::Unavailable))?
            .map_err(not_renamed)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<TerminalsGetResumeSettings> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<TerminalResumeState, Refused<TerminalsGetResumeSettingsError>> {
        self.on_its_link(caller, state)
            .await
            .flatten()
            .ok_or(Refused::Because(
                TerminalsGetResumeSettingsError::Unavailable,
            ))
    }
}

#[async_trait]
impl Handle<TerminalsSetResumeSettings> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SettingsOnTheWire,
    ) -> Result<TerminalResumeState, Refused<TerminalsSetResumeSettingsError>> {
        const UNAVAILABLE: TerminalsSetResumeSettingsError =
            TerminalsSetResumeSettingsError::Unavailable;
        self.on_its_link(caller, move |link| {
            let hub = link.hub().map_err(|_| Refused::Because(UNAVAILABLE))?;
            hub.set_resume_settings(link.owner(), settings_from_wire(params))
                .map_err(not_set)?;
            state(link).ok_or(Refused::Unknown(UNAVAILABLE))
        })
        .await
        .unwrap_or(Err(Refused::Because(UNAVAILABLE)))
    }
}

#[async_trait]
impl Handle<TerminalsDeleteSaved> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        TerminalsDeleteSavedParams { terminal_id }: TerminalsDeleteSavedParams,
    ) -> Result<TerminalResumeState, Refused<TerminalsDeleteSavedError>> {
        const UNAVAILABLE: TerminalsDeleteSavedError = TerminalsDeleteSavedError::Unavailable;
        self.on_its_link(caller, move |link| {
            let hub = link.hub().map_err(|_| Refused::Because(UNAVAILABLE))?;
            hub.forget_saved(link.owner(), &terminal_id)
                .map_err(not_forgotten)?;
            state(link).ok_or(Refused::Unknown(UNAVAILABLE))
        })
        .await
        .unwrap_or(Err(Refused::Because(UNAVAILABLE)))
    }
}
