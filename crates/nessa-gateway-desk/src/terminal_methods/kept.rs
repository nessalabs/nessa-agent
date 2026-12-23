use async_trait::async_trait;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::product::generated::{
    EmptyResult, TerminalCloseParams, TerminalForgetSavedParams, TerminalRenameParams,
    TerminalResumeSettings as SettingsOnTheWire, TerminalResumeState,
};
use nessa_protocol::product::methods::{
    TerminalClose, TerminalCloseError, TerminalForgetSaved, TerminalForgetSavedError,
    TerminalRename, TerminalRenameError, TerminalResumeSettings, TerminalResumeSettingsError,
    TerminalSetResumeSettings, TerminalSetResumeSettingsError,
};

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
impl Handle<TerminalClose> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        TerminalCloseParams { terminal_id }: TerminalCloseParams,
    ) -> Result<EmptyResult, Refused<TerminalCloseError>> {
        self.on_its_link(caller, move |link| {
            link.close(&terminal_id).map_err(not_closed)?;
            tracing::info!(
                target: "nessa::terminal",
                terminal = %terminal_id,
                principal = %link.owner().principal,
                "terminal closed"
            );
            Ok(EmptyResult {})
        })
        .await
        .unwrap_or(Err(Refused::Because(
            TerminalCloseError::TerminalUnavailable,
        )))
    }
}

#[async_trait]
impl Handle<TerminalRename> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalRenameParams,
    ) -> Result<EmptyResult, Refused<TerminalRenameError>> {
        let title = named(&params.title).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        self.on_its_link(caller, move |link| link.rename(&params.terminal_id, title))
            .await
            .ok_or(Refused::Because(TerminalRenameError::TerminalUnavailable))?
            .map_err(not_renamed)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<TerminalResumeSettings> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<TerminalResumeState, Refused<TerminalResumeSettingsError>> {
        self.on_its_link(caller, state)
            .await
            .flatten()
            .ok_or(Refused::Because(
                TerminalResumeSettingsError::TerminalUnavailable,
            ))
    }
}

#[async_trait]
impl Handle<TerminalSetResumeSettings> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SettingsOnTheWire,
    ) -> Result<TerminalResumeState, Refused<TerminalSetResumeSettingsError>> {
        const UNAVAILABLE: TerminalSetResumeSettingsError =
            TerminalSetResumeSettingsError::TerminalUnavailable;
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
impl Handle<TerminalForgetSaved> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        TerminalForgetSavedParams { terminal_id }: TerminalForgetSavedParams,
    ) -> Result<TerminalResumeState, Refused<TerminalForgetSavedError>> {
        const UNAVAILABLE: TerminalForgetSavedError = TerminalForgetSavedError::TerminalUnavailable;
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
