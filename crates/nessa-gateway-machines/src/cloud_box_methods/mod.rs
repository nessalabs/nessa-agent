use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    BoxesCreate, BoxesCreateError, BoxesDelete, BoxesDeleteError, BoxesEnsure, BoxesEnsureError,
    BoxesList, BoxesListError, BoxesRemove, BoxesRemoveError, BoxesRename, BoxesRenameError,
    BoxesSleep, BoxesSleepError, BoxesWake, BoxesWakeError,
};
use nessa_contract_machines::shapes::{
    BoxesCreateParams, BoxesDeleteResult, BoxesEnsureParams, BoxesListResult, BoxesRemoveParams,
    BoxesRemoveResult, BoxesRenameParams, BoxesWakeResult, CloudBoxCreateResult, CloudBoxIdParams,
    CloudBoxResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::NoParams;

use crate::workspaces::application::CloudBoxes;
use crate::workspaces::domain::{CloudBoxId, CloudBoxName};

mod refusals;
mod told;

pub struct CloudBoxesArea {
    pub boxes: Arc<CloudBoxes>,
}

impl CloudBoxesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<BoxesList, _>(&area)
            .on::<BoxesCreate, _>(&area)
            .on::<BoxesEnsure, _>(&area)
            .on::<BoxesWake, _>(&area)
            .on::<BoxesSleep, _>(&area)
            .on::<BoxesRename, _>(&area)
            .on::<BoxesDelete, _>(&area)
            .on::<BoxesRemove, _>(&area)
    }
}

#[async_trait]
impl Handle<BoxesList> for CloudBoxesArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<BoxesListResult, Refused<BoxesListError>> {
        Ok(told::list(self.boxes.list().await?))
    }
}

#[async_trait]
impl Handle<BoxesCreate> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: BoxesCreateParams,
    ) -> Result<CloudBoxCreateResult, Refused<BoxesCreateError>> {
        let name = CloudBoxName::new(params.name)?;
        let id = CloudBoxId::parse(&params.box_id)?;
        let cloud = told::from_wire_cloud(params.cloud);
        let by = caller.principal().as_str();
        let enrolled = self.boxes.create(id, name, cloud, by).await?;
        Ok(told::enrollment(enrolled))
    }
}

#[async_trait]
impl Handle<BoxesEnsure> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: BoxesEnsureParams,
    ) -> Result<CloudBoxCreateResult, Refused<BoxesEnsureError>> {
        let cloud = told::from_wire_cloud(params.cloud);
        let by = caller.principal().as_str();
        Ok(told::enrollment(self.boxes.ensure(cloud, by).await?))
    }
}

#[async_trait]
impl Handle<BoxesWake> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxIdParams,
    ) -> Result<BoxesWakeResult, Refused<BoxesWakeError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let endpoint = self.boxes.wake(&id, caller.principal().as_str()).await?;
        Ok(BoxesWakeResult {
            box_id: id.as_str().to_owned(),
            url: endpoint.url.as_str().to_owned(),
        })
    }
}

#[async_trait]
impl Handle<BoxesSleep> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxIdParams,
    ) -> Result<CloudBoxResult, Refused<BoxesSleepError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let slept = self.boxes.sleep(&id, caller.principal().as_str()).await?;
        Ok(told::one(slept))
    }
}

#[async_trait]
impl Handle<BoxesRename> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: BoxesRenameParams,
    ) -> Result<CloudBoxResult, Refused<BoxesRenameError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let name = CloudBoxName::new(params.name)?;
        let by = caller.principal().as_str();
        Ok(told::one(self.boxes.rename(&id, name, by).await?))
    }
}

#[async_trait]
impl Handle<BoxesDelete> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxIdParams,
    ) -> Result<BoxesDeleteResult, Refused<BoxesDeleteError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let deleted = self.boxes.delete(&id, caller.principal().as_str()).await?;
        Ok(BoxesDeleteResult {
            box_id: id.as_str().to_owned(),
            deleted,
        })
    }
}

#[async_trait]
impl Handle<BoxesRemove> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: BoxesRemoveParams,
    ) -> Result<BoxesRemoveResult, Refused<BoxesRemoveError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let by = caller.principal().as_str();
        self.boxes
            .take_off_the_list(&id, &params.request_id, by)
            .await?;
        Ok(BoxesRemoveResult {
            request_id: params.request_id,
            box_id: id.as_str().to_owned(),
        })
    }
}
