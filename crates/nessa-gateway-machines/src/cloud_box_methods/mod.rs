use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    CloudBoxesCreate, CloudBoxesCreateError, CloudBoxesDelete, CloudBoxesDeleteError,
    CloudBoxesEnsure, CloudBoxesEnsureError, CloudBoxesList, CloudBoxesListError, CloudBoxesRemove,
    CloudBoxesRemoveError, CloudBoxesRename, CloudBoxesRenameError, CloudBoxesSleep,
    CloudBoxesSleepError, CloudBoxesWake, CloudBoxesWakeError,
};
use nessa_contract_machines::shapes::{
    CloudBoxCreateParams, CloudBoxCreateResult, CloudBoxDeleteResult, CloudBoxEnsureParams,
    CloudBoxIdParams, CloudBoxRemoveParams, CloudBoxRemoveResult, CloudBoxRenameParams,
    CloudBoxResult, CloudBoxWakeResult, CloudBoxesListResult,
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
            .on::<CloudBoxesList, _>(&area)
            .on::<CloudBoxesCreate, _>(&area)
            .on::<CloudBoxesEnsure, _>(&area)
            .on::<CloudBoxesWake, _>(&area)
            .on::<CloudBoxesSleep, _>(&area)
            .on::<CloudBoxesRename, _>(&area)
            .on::<CloudBoxesDelete, _>(&area)
            .on::<CloudBoxesRemove, _>(&area)
    }
}

#[async_trait]
impl Handle<CloudBoxesList> for CloudBoxesArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<CloudBoxesListResult, Refused<CloudBoxesListError>> {
        Ok(told::list(self.boxes.list().await?))
    }
}

#[async_trait]
impl Handle<CloudBoxesCreate> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxCreateParams,
    ) -> Result<CloudBoxCreateResult, Refused<CloudBoxesCreateError>> {
        let name = CloudBoxName::new(params.name)?;
        let id = CloudBoxId::parse(&params.box_id)?;
        let cloud = told::from_wire_cloud(params.cloud);
        let by = caller.principal().as_str();
        let enrolled = self.boxes.create(id, name, cloud, by).await?;
        Ok(told::enrollment(enrolled))
    }
}

#[async_trait]
impl Handle<CloudBoxesEnsure> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxEnsureParams,
    ) -> Result<CloudBoxCreateResult, Refused<CloudBoxesEnsureError>> {
        let cloud = told::from_wire_cloud(params.cloud);
        let by = caller.principal().as_str();
        Ok(told::enrollment(self.boxes.ensure(cloud, by).await?))
    }
}

#[async_trait]
impl Handle<CloudBoxesWake> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxIdParams,
    ) -> Result<CloudBoxWakeResult, Refused<CloudBoxesWakeError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let endpoint = self.boxes.wake(&id, caller.principal().as_str()).await?;
        Ok(CloudBoxWakeResult {
            box_id: id.as_str().to_owned(),
            url: endpoint.url.as_str().to_owned(),
        })
    }
}

#[async_trait]
impl Handle<CloudBoxesSleep> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxIdParams,
    ) -> Result<CloudBoxResult, Refused<CloudBoxesSleepError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let slept = self.boxes.sleep(&id, caller.principal().as_str()).await?;
        Ok(told::one(slept))
    }
}

#[async_trait]
impl Handle<CloudBoxesRename> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxRenameParams,
    ) -> Result<CloudBoxResult, Refused<CloudBoxesRenameError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let name = CloudBoxName::new(params.name)?;
        let by = caller.principal().as_str();
        Ok(told::one(self.boxes.rename(&id, name, by).await?))
    }
}

#[async_trait]
impl Handle<CloudBoxesDelete> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxIdParams,
    ) -> Result<CloudBoxDeleteResult, Refused<CloudBoxesDeleteError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let deleted = self.boxes.delete(&id, caller.principal().as_str()).await?;
        Ok(CloudBoxDeleteResult {
            box_id: id.as_str().to_owned(),
            deleted,
        })
    }
}

#[async_trait]
impl Handle<CloudBoxesRemove> for CloudBoxesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CloudBoxRemoveParams,
    ) -> Result<CloudBoxRemoveResult, Refused<CloudBoxesRemoveError>> {
        let id = CloudBoxId::parse(&params.box_id)?;
        let by = caller.principal().as_str();
        self.boxes
            .take_off_the_list(&id, &params.request_id, by)
            .await?;
        Ok(CloudBoxRemoveResult {
            request_id: params.request_id,
            box_id: id.as_str().to_owned(),
        })
    }
}
