use async_trait::async_trait;
use nessa_contract_people::{
    methods::{
        FolderAsksAnswer, FolderAsksAnswerError, LinkedFoldersAdd, LinkedFoldersAddError,
        LinkedFoldersList, LinkedFoldersListError, LinkedFoldersRemove, LinkedFoldersRemoveError,
    },
    shapes::{
        FolderAsksAnswerParams, LinkedFolder, LinkedFolderList, LinkedFoldersAddParams,
        LinkedFoldersListParams, LinkedFoldersRemoveParams,
    },
};
use nessa_conversation::{application::FolderGrantError, domain::ChannelId};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{shapes::EmptyResult, SharedRefusal};

use super::{invalid, refusals::FromFolders, FolderAsk, FoldersArea};

#[async_trait]
pub trait LinkedFolders: Send + Sync {
    async fn link(
        &self,
        ask: FolderAsk<'_>,
        project: &ChannelId,
        path: String,
    ) -> Result<String, FolderGrantError>;

    async fn unlink(
        &self,
        ask: FolderAsk<'_>,
        project: &ChannelId,
        path: &str,
    ) -> Result<(), FolderGrantError>;

    async fn links(
        &self,
        ask: FolderAsk<'_>,
        project: &ChannelId,
    ) -> Result<Vec<String>, FolderGrantError>;

    async fn answer(
        &self,
        ask: FolderAsk<'_>,
        id: &str,
        allow: bool,
    ) -> Result<(), FolderGrantError>;
}

fn project<E>(id: &str) -> Result<ChannelId, Refused<E>> {
    let id = ChannelId::new(id).map_err(|_| invalid())?;
    if id.is_default() {
        return Err(invalid());
    }
    Ok(id)
}

impl FoldersArea {
    fn links<E>(&self) -> Result<&dyn LinkedFolders, Refused<E>> {
        let links = self.links.as_deref();
        links.ok_or(Refused::Shared(SharedRefusal::Unavailable))
    }
}

#[async_trait]
impl Handle<LinkedFoldersAdd> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: LinkedFoldersAddParams,
    ) -> Result<LinkedFolder, Refused<LinkedFoldersAddError>> {
        let project = project(&params.project_id)?;
        let ask = self.ask(caller, params.request_id).await?;
        let linked = self.links()?.link(ask, &project, params.path).await;
        let path = linked.map_err(LinkedFoldersAddError::asked)?;
        Ok(LinkedFolder { path })
    }
}

#[async_trait]
impl Handle<LinkedFoldersRemove> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: LinkedFoldersRemoveParams,
    ) -> Result<EmptyResult, Refused<LinkedFoldersRemoveError>> {
        let project = project(&params.project_id)?;
        let ask = self.ask(caller, params.request_id).await?;
        let unlinked = self.links()?.unlink(ask, &project, &params.path).await;
        unlinked.map_err(LinkedFoldersRemoveError::asked)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<LinkedFoldersList> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: LinkedFoldersListParams,
    ) -> Result<LinkedFolderList, Refused<LinkedFoldersListError>> {
        let project = project(&params.project_id)?;
        let ask = self.ask(caller, caller.frame().to_owned()).await?;
        let links = self.links()?.links(ask, &project).await;
        let links = links.map_err(LinkedFoldersListError::asked)?;
        let items = links.into_iter().map(|path| LinkedFolder { path });
        Ok(LinkedFolderList {
            items: items.collect(),
        })
    }
}

#[async_trait]
impl Handle<FolderAsksAnswer> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderAsksAnswerParams,
    ) -> Result<EmptyResult, Refused<FolderAsksAnswerError>> {
        let ask = self.ask(caller, params.request_id).await?;
        let answered = self.links()?.answer(ask, &params.ask_id, params.allow);
        answered.await.map_err(FolderAsksAnswerError::asked)?;
        Ok(EmptyResult {})
    }
}
