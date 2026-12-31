use std::sync::Arc;

use async_trait::async_trait;
use nessa_artifacts::application::Keeping;
use nessa_chat_artifacts::ChatArtifacts;
use nessa_chat_ports::{ChatCaller, ChatPortError};
use nessa_contract_work::methods::{
    KeptPagesAdd, KeptPagesAddError, KeptPagesRemove, KeptPagesRemoveError,
};
use nessa_contract_work::shapes::{KeptPagesAddParams, KeptPagesRemoveParams};
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_frame::{reason, Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::SharedRefusal;

use super::{artifact, malformed, LibraryDoor};

pub struct KeptPagesArea {
    pub door: Arc<dyn LibraryDoor>,
    pub artifacts: Option<Arc<ChatArtifacts>>,
}

impl KeptPagesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<KeptPagesAdd, _>(&area)
            .on::<KeptPagesRemove, _>(&area)
    }

    async fn acting<E>(
        &self,
        caller: &Caller,
        request: String,
    ) -> Result<(ChatCaller, &ChatArtifacts), Refused<E>> {
        self.door.open(caller).await.map_err(Refused::Shared)?;
        let artifacts = self
            .artifacts
            .as_deref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let who = ConversationCaller::signed_in(caller.session(), request);
        Ok((ChatCaller::from(&who), artifacts))
    }
}

fn lost<E>(why: &ChatPortError) -> Refused<E> {
    match why {
        ChatPortError::MethodUnavailable => Refused::Shared(SharedRefusal::NotSupported),
        ChatPortError::InvalidInput => malformed(),
        _ => Refused::UnknownShared(SharedRefusal::Unavailable),
    }
}

#[async_trait]
impl Handle<KeptPagesAdd> for KeptPagesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: KeptPagesAddParams,
    ) -> Result<EmptyResult, Refused<KeptPagesAddError>> {
        let (who, artifacts) = self.acting(caller, params.request_id).await?;
        let id = artifact(&params.artifact_id)?;
        let version = u32::try_from(params.version).map_err(|_| malformed())?;
        match artifacts.keep_page(&who, id, version, &params.title).await {
            Ok(Keeping::Kept) => Ok(EmptyResult {}),
            Ok(Keeping::Full) => Err(Refused::nothing_done(reason!(
                KeptPagesAddError,
                KeptPageLimitReached
            ))),
            Err(
                ChatPortError::ArtifactNotFound
                | ChatPortError::NotFound
                | ChatPortError::Unauthorized,
            ) => Err(Refused::nothing_done(reason!(
                KeptPagesAddError,
                ArtifactNotFound
            ))),
            Err(why) => Err(lost(&why)),
        }
    }
}

#[async_trait]
impl Handle<KeptPagesRemove> for KeptPagesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: KeptPagesRemoveParams,
    ) -> Result<EmptyResult, Refused<KeptPagesRemoveError>> {
        let (who, artifacts) = self.acting(caller, params.request_id).await?;
        let id = artifact(&params.artifact_id)?;
        let dropped = artifacts.drop_page(&who, id).await;
        dropped.map_err(|why| lost(&why))?;
        Ok(EmptyResult {})
    }
}
