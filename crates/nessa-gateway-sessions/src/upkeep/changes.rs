use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_contract_sessions::methods::{
    SessionsArchive, SessionsDelete, SessionsRename, SessionsUnarchive,
};
use nessa_contract_sessions::shapes::{
    SessionsArchiveParams, SessionsDeleteParams, SessionsRenameParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::shapes::SessionMutationResult;
use nessa_product_values::{Method, SharedRefusal};
use nessa_session_view::domain::ConversationTitle;

use super::UpkeepArea;
use crate::door::open;
use crate::failed::Failed;

type Changed = Result<SessionMutationResult, Refused<SessionErrorCode>>;

fn answer(request_id: String, changed: Result<bool, Failed>) -> Changed {
    Ok(SessionMutationResult {
        request_id,
        applied: changed?,
    })
}

impl UpkeepArea {
    async fn file_away<M: Method>(
        &self,
        caller: &Caller,
        params: SessionsArchiveParams,
        archived: bool,
    ) -> Changed {
        let chat = open::<M>(
            self.door.as_ref(),
            caller,
            &params.session_id,
            &params.request_id,
        )
        .await?;
        answer(params.request_id, self.upkeep.archive(chat, archived).await)
    }
}

#[async_trait]
impl Handle<SessionsRename> for UpkeepArea {
    async fn handle(&self, caller: &Caller, params: SessionsRenameParams) -> Changed {
        let chat = open::<SessionsRename>(
            self.door.as_ref(),
            caller,
            &params.session_id,
            &params.request_id,
        )
        .await?;
        let title = ConversationTitle::new(&params.title)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        answer(params.request_id, self.upkeep.rename(chat, title).await)
    }
}

#[async_trait]
impl Handle<SessionsArchive> for UpkeepArea {
    async fn handle(&self, caller: &Caller, params: SessionsArchiveParams) -> Changed {
        self.file_away::<SessionsArchive>(caller, params, true)
            .await
    }
}

#[async_trait]
impl Handle<SessionsUnarchive> for UpkeepArea {
    async fn handle(&self, caller: &Caller, params: SessionsArchiveParams) -> Changed {
        self.file_away::<SessionsUnarchive>(caller, params, false)
            .await
    }
}

#[async_trait]
impl Handle<SessionsDelete> for UpkeepArea {
    async fn handle(&self, caller: &Caller, params: SessionsDeleteParams) -> Changed {
        let chat = open::<SessionsDelete>(
            self.door.as_ref(),
            caller,
            &params.session_id,
            &params.request_id,
        )
        .await?;
        let artifacts = if params.delete_artifacts.unwrap_or(false) {
            ChatArtifacts::Delete
        } else {
            ChatArtifacts::Keep
        };
        let gone = chat.chat.clone();
        let deleted = self.upkeep.delete(chat, artifacts).await;
        if deleted.is_ok() {
            self.set_aside
                .deleted(caller, &gone, &params.request_id)
                .await;
        }
        answer(params.request_id, deleted)
    }
}
