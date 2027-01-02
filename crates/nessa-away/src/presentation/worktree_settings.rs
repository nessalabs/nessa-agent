use super::handovers::is_request;
use crate::{
    application::{GatewayChoice, NotAnswered, Setups},
    domain::{AwayError, SetupAnswer},
};
use async_trait::async_trait;
use nessa_contract_machines::{
    methods::{
        WorktreesGetSettings, WorktreesGetSettingsError, WorktreesListSetups,
        WorktreesListSetupsError, WorktreesSetSettings, WorktreesSetSettingsError,
        WorktreesSetSetup, WorktreesSetSetupError,
    },
    shapes::{
        WorktreeSettings, WorktreeSettingsChange, WorktreeSetup, WorktreesListSetupsResult,
        WorktreesSetSetupParams,
    },
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use std::{path::Path, sync::Arc};

const MOST_LISTED: usize = 1_000;

#[derive(Clone)]
pub struct WorktreeSettingsArea {
    pub sharing: Arc<GatewayChoice>,
    pub clearing: Arc<GatewayChoice>,
    pub setups: Arc<Setups>,
}

fn unavailable(error: &AwayError) -> SharedRefusal {
    tracing::warn!(%error, "how worktrees are made can't be read or changed");
    SharedRefusal::Unavailable
}

impl WorktreeSettingsArea {
    pub fn not_set_up() -> Routes {
        Routes::new()
            .not_set_up::<WorktreesGetSettings>()
            .not_set_up::<WorktreesSetSettings>()
            .not_set_up::<WorktreesListSetups>()
            .not_set_up::<WorktreesSetSetup>()
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<WorktreesGetSettings, _>(&area)
            .on::<WorktreesSetSettings, _>(&area)
            .on::<WorktreesListSetups, _>(&area)
            .on::<WorktreesSetSetup, _>(&area)
    }

    fn settings(&self) -> Result<WorktreeSettings, AwayError> {
        Ok(WorktreeSettings {
            share_disk_space: self.sharing.is_on()?,
            clear_old_worktrees: self.clearing.is_on()?,
        })
    }
}

#[async_trait]
impl Handle<WorktreesGetSettings> for WorktreeSettingsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<WorktreeSettings, Refused<WorktreesGetSettingsError>> {
        self.settings()
            .map_err(|error| Refused::Shared(unavailable(&error)))
    }
}

#[async_trait]
impl Handle<WorktreesSetSettings> for WorktreeSettingsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorktreeSettingsChange,
    ) -> Result<WorktreeSettings, Refused<WorktreesSetSettingsError>> {
        is_request(&params.request_id)?;
        let who = caller.principal().as_str();
        let mut has_changed = false;
        for (choice, wanted) in [
            (&self.sharing, params.share_disk_space),
            (&self.clearing, params.clear_old_worktrees),
        ] {
            let Some(wanted) = wanted else {
                continue;
            };
            choice
                .change(wanted, who)
                .map_err(|error| match choice.is_on() {
                    Ok(is_on) if is_on != wanted && !has_changed => {
                        Refused::Shared(unavailable(&error))
                    }
                    _ => Refused::UnknownShared(unavailable(&error)),
                })?;
            has_changed = true;
        }
        self.settings()
            .map_err(|error| Refused::UnknownShared(unavailable(&error)))
    }
}

fn listed(answer: SetupAnswer) -> WorktreeSetup {
    WorktreeSetup {
        folder: answer.folder.to_string_lossy().into_owned(),
        commands: answer.commands,
        is_on: answer.is_on,
    }
}

#[async_trait]
impl Handle<WorktreesListSetups> for WorktreeSettingsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<WorktreesListSetupsResult, Refused<WorktreesListSetupsError>> {
        let answers = self.setups.answers();
        let mut answers = answers.map_err(|error| Refused::Shared(unavailable(&error)))?;
        let truncated = answers.len() > MOST_LISTED;
        answers.truncate(MOST_LISTED);
        Ok(WorktreesListSetupsResult {
            items: answers.into_iter().map(listed).collect(),
            truncated,
        })
    }
}

#[async_trait]
impl Handle<WorktreesSetSetup> for WorktreeSettingsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorktreesSetSetupParams,
    ) -> Result<WorktreeSetup, Refused<WorktreesSetSetupError>> {
        is_request(&params.request_id)?;
        let who = caller.principal().as_str();
        let folder = Path::new(&params.folder);
        let set = self.setups.set(folder, params.commands, params.is_on, who);
        match set.await {
            Ok(answer) => Ok(listed(answer)),
            Err(NotAnswered::Failed(error)) => Err(Refused::UnknownShared(unavailable(&error))),
            Err(
                NotAnswered::NothingToAsk
                | NotAnswered::OtherCommands
                | NotAnswered::NotCommands
                | NotAnswered::NotFailed
                | NotAnswered::TurnedOff,
            ) => Err(Refused::Shared(SharedRefusal::InvalidRequest)),
        }
    }
}
