use async_trait::async_trait;
use nessa_changes::application::{FileRequest, FileSide};
use nessa_contract_sessions::methods::{
    ChangesFile, ChangesGuideRead, ChangesGuideSet, ChangesRead,
};
use nessa_contract_sessions::shapes::ChangesErrorDetails;
use nessa_contract_sessions::shapes::{
    ChangeGuide, ChangesErrorCode, ChangesFileParams, ChangesGuideReadParams,
    ChangesGuideReadResult, ChangesGuideSetParams, ChangesGuideSetResult, ChangesReadParams,
};
use nessa_conversation::application::{ChangesFailure, ConversationChanges};
use nessa_conversation::changes_wire;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{Applied, Method, ReadBack, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use serde_json::json;

use super::{ChangesArea, ChangesRefused};
use crate::door::this_request;
use crate::failed::told;

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn chat<E>(id: &str) -> Result<ConversationId, Refused<E>> {
    ConversationId::new(id).map_err(|_| invalid())
}

fn refused<E: ReadBack>(refused: ChangesRefused) -> Refused<E> {
    let unavailable = || match refused.applied {
        Applied::No => Refused::Shared(SharedRefusal::Unavailable),
        Applied::Unknown => Refused::UnknownShared(SharedRefusal::Unavailable),
    };
    let (code, details) = match &refused.why {
        ChangesFailure::Unavailable => return unavailable(),
        ChangesFailure::NotFound => (ChangesErrorCode::ConversationNotFound, None),
        ChangesFailure::Changes(error) => {
            let Some(code) = changes_wire::error_code(error) else {
                return unavailable();
            };
            let details = ChangesErrorDetails {
                message: changes_wire::error_message(error),
            };
            (code, Some(json!(details)))
        }
    };
    told(code.as_str(), details, refused.applied)
}

#[async_trait]
impl Handle<ChangesRead> for ChangesArea {
    async fn handle(&self, caller: &Caller, params: ChangesReadParams) -> Answer<ChangesRead> {
        let chat = chat(&params.conversation_id)?;
        let (version, offset) = match &params.page {
            Some(page) => (Some(page.version.as_str()), page.offset),
            None => (None, 0),
        };
        let by = this_request(caller);
        let read = self.changes.read(&by, &chat, version).await;
        let page = match read.map_err(refused)? {
            ConversationChanges::Elsewhere => changes_wire::read_result(None, offset),
            ConversationChanges::Read(read) => changes_wire::read_result(Some(&read), offset),
        };
        page.ok_or_else(invalid)
    }
}

#[async_trait]
impl Handle<ChangesFile> for ChangesArea {
    async fn handle(&self, caller: &Caller, params: ChangesFileParams) -> Answer<ChangesFile> {
        let chat = chat(&params.conversation_id)?;
        let side = match params.side.as_str() {
            "old" => FileSide::Old,
            "new" => FileSide::New,
            _ => return Err(invalid()),
        };
        let asked = FileRequest {
            version: params.version,
            path: params.path,
            side,
            old_blob: params.old_blob,
            new_blob: params.new_blob,
            offset: params.offset,
            max_bytes: params.max_bytes,
        };
        let file = self.changes.file(&this_request(caller), &chat, asked).await;
        Ok(changes_wire::file_result(file.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<ChangesGuideRead> for ChangesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChangesGuideReadParams,
    ) -> Answer<ChangesGuideRead> {
        let chat = chat(&params.conversation_id)?;
        let kept = self.changes.guide(&this_request(caller), &chat).await;
        let mut answer = ChangesGuideReadResult {
            root: None,
            guide: None,
            version: None,
        };
        if let Some((root, stored)) = kept.map_err(refused)? {
            answer.root = Some(root.to_string_lossy().into_owned());
            let guide = stored.and_then(|stored| {
                let guide = serde_json::from_value::<ChangeGuide>(stored.guide).ok()?;
                Some((guide, stored.version.to_string()))
            });
            (answer.guide, answer.version) = guide.unzip();
        }
        Ok(answer)
    }
}

#[async_trait]
impl Handle<ChangesGuideSet> for ChangesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChangesGuideSetParams,
    ) -> Answer<ChangesGuideSet> {
        let chat = chat(&params.conversation_id)?;
        let guide = serde_json::to_value(&params.guide).map_err(|_| invalid())?;
        let by = this_request(caller);
        let set = self.changes.set_guide(&by, &chat, &params.version, guide);
        let (root, version) = set.await.map_err(refused)?;
        Ok(ChangesGuideSetResult {
            root: root.to_string_lossy().into_owned(),
            version: version.to_string(),
        })
    }
}
