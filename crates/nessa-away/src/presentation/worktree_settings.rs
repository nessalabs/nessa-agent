use super::handovers::is_request;
use crate::{application::DiskSharing, domain::AwayError};
use async_trait::async_trait;
use nessa_contract_machines::{
    methods::{
        WorktreesGetSettings, WorktreesGetSettingsError, WorktreesSetSettings,
        WorktreesSetSettingsError,
    },
    shapes::{WorktreeSettings, WorktreeSettingsChange},
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use std::sync::Arc;

pub struct WorktreeSettingsArea {
    pub sharing: Arc<DiskSharing>,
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
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<WorktreesGetSettings, _>(&area)
            .on::<WorktreesSetSettings, _>(&area)
    }

    fn settings(&self) -> Result<WorktreeSettings, AwayError> {
        Ok(WorktreeSettings {
            share_disk_space: self.sharing.is_on()?,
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
        let wanted = params.share_disk_space;
        let changed = self.sharing.change(wanted, caller.principal().as_str());
        changed.map_err(|error| match self.sharing.is_on() {
            Ok(is_on) if is_on != wanted => Refused::Shared(unavailable(&error)),
            _ => Refused::UnknownShared(unavailable(&error)),
        })?;
        Ok(WorktreeSettings {
            share_disk_space: wanted,
        })
    }
}
