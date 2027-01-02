use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_changes::application::{FileRequest, FileSide};
use nessa_changes::domain::PullName;
use nessa_contract_sessions::methods::{
    ChangesGetGuide, ChangesList, ChangesListTurns, ChangesReadFile, ChangesSetGuide, PullGuidesGet,
};
use nessa_contract_sessions::shapes::ChangesErrorDetails;
use nessa_contract_sessions::shapes::{
    ChangeGuide, ChangesErrorCode, ChangesGetGuideParams, ChangesGetGuideResult, ChangesListParams,
    ChangesListTurnsParams, ChangesReadFileParams, ChangesSetGuideParams, ChangesSetGuideResult,
    PullGuidesGetParams, PullGuidesGetResult,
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
        ChangesFailure::NotFound => (ChangesErrorCode::SessionNotFound, None),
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
impl Handle<ChangesList> for ChangesArea {
    async fn handle(&self, caller: &Caller, params: ChangesListParams) -> Answer<ChangesList> {
        let chat = chat(&params.session_id)?;
        let (version, offset) = match &params.page {
            Some(page) => (Some(page.version.as_str()), page.offset),
            None => (None, 0),
        };
        let by = this_request(caller);
        let read = match (&params.turn_id, version) {
            (Some(turn), None) => {
                let turn = ExecutionId::new(turn.as_str()).map_err(|_| invalid())?;
                self.changes.turn(&by, &chat, &turn).await
            }
            _ => self.changes.read(&by, &chat, version).await,
        };
        let page = match read.map_err(refused)? {
            ConversationChanges::Elsewhere => changes_wire::read_result(None, offset),
            ConversationChanges::Read(read) => changes_wire::read_result(Some(&read), offset),
        };
        page.ok_or_else(invalid)
    }
}

#[async_trait]
impl Handle<ChangesListTurns> for ChangesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChangesListTurnsParams,
    ) -> Answer<ChangesListTurns> {
        let chat = chat(&params.session_id)?;
        let turns = self.changes.turns(&this_request(caller), &chat).await;
        Ok(changes_wire::turns_result(&turns.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<ChangesReadFile> for ChangesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChangesReadFileParams,
    ) -> Answer<ChangesReadFile> {
        let chat = chat(&params.session_id)?;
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
impl Handle<ChangesGetGuide> for ChangesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChangesGetGuideParams,
    ) -> Answer<ChangesGetGuide> {
        let chat = chat(&params.session_id)?;
        let kept = self.changes.guide(&this_request(caller), &chat).await;
        let mut answer = ChangesGetGuideResult {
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
impl Handle<PullGuidesGet> for ChangesArea {
    async fn handle(&self, _: &Caller, params: PullGuidesGetParams) -> Answer<PullGuidesGet> {
        let pull = PullName::new(&params.repository, params.number);
        let kept = self
            .changes
            .pull_guide(&pull)
            .await
            .map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?;
        let current = kept
            .as_ref()
            .is_some_and(|kept| kept.version == pull.version(&params.head, &params.base));
        let guide = kept.and_then(|kept| serde_json::from_value::<ChangeGuide>(kept.guide).ok());
        Ok(PullGuidesGetResult {
            current: current && guide.is_some(),
            guide,
        })
    }
}

#[async_trait]
impl Handle<ChangesSetGuide> for ChangesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChangesSetGuideParams,
    ) -> Answer<ChangesSetGuide> {
        let chat = chat(&params.session_id)?;
        let guide = serde_json::to_value(&params.guide).map_err(|_| invalid())?;
        let by = this_request(caller);
        let set = self
            .changes
            .set_guide(&by, &chat, &params.if_version, guide);
        let (root, version) = set.await.map_err(refused)?;
        Ok(ChangesSetGuideResult {
            root: root.to_string_lossy().into_owned(),
            version: version.to_string(),
        })
    }
}
