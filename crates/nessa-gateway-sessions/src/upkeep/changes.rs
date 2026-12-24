use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_contract_sessions::methods::{
    ConversationArchive, ConversationDelete, ConversationRename, ConversationUnarchive,
};
use nessa_contract_sessions::shapes::{
    ConversationArchiveParams, ConversationDeleteParams, ConversationRenameParams,
};
use nessa_conversation::application::AccessAction;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::shapes::ConversationMutationResult;
use nessa_product_values::{Method, SharedRefusal};
use nessa_session_view::domain::ConversationTitle;

use super::UpkeepArea;
use crate::door::open;
use crate::failed::Failed;

type Changed = Result<ConversationMutationResult, Refused<ConversationErrorCode>>;

fn answer(request_id: String, changed: Result<bool, Failed>) -> Changed {
    Ok(ConversationMutationResult {
        request_id,
        applied: changed?,
    })
}

impl UpkeepArea {
    async fn file_away<M: Method>(
        &self,
        caller: &Caller,
        params: ConversationArchiveParams,
        archived: bool,
    ) -> Changed {
        let chat = open::<M>(
            self.door.as_ref(),
            caller,
            &params.conversation_id,
            &params.request_id,
            AccessAction::Act,
        )
        .await?;
        answer(params.request_id, self.upkeep.archive(chat, archived).await)
    }
}

#[async_trait]
impl Handle<ConversationRename> for UpkeepArea {
    async fn handle(&self, caller: &Caller, params: ConversationRenameParams) -> Changed {
        let chat = open::<ConversationRename>(
            self.door.as_ref(),
            caller,
            &params.conversation_id,
            &params.request_id,
            AccessAction::Act,
        )
        .await?;
        let title = ConversationTitle::new(&params.title)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        answer(params.request_id, self.upkeep.rename(chat, title).await)
    }
}

#[async_trait]
impl Handle<ConversationArchive> for UpkeepArea {
    async fn handle(&self, caller: &Caller, params: ConversationArchiveParams) -> Changed {
        self.file_away::<ConversationArchive>(caller, params, true)
            .await
    }
}

#[async_trait]
impl Handle<ConversationUnarchive> for UpkeepArea {
    async fn handle(&self, caller: &Caller, params: ConversationArchiveParams) -> Changed {
        self.file_away::<ConversationUnarchive>(caller, params, false)
            .await
    }
}

#[async_trait]
impl Handle<ConversationDelete> for UpkeepArea {
    async fn handle(&self, caller: &Caller, params: ConversationDeleteParams) -> Changed {
        let chat = open::<ConversationDelete>(
            self.door.as_ref(),
            caller,
            &params.conversation_id,
            &params.request_id,
            AccessAction::Erase,
        )
        .await?;
        let artifacts = if params.delete_artifacts.unwrap_or(false) {
            ChatArtifacts::Delete
        } else {
            ChatArtifacts::Keep
        };
        answer(params.request_id, self.upkeep.delete(chat, artifacts).await)
    }
}
