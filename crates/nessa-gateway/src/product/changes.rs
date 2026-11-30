//! `changes.read`, `changes.file`, `changes.guide.read` and
//! `changes.guide.set` (#1568, `docs/design/change-review.md`): the owner's
//! read-only view of the repository that holds a conversation's folder, and
//! the guide kept for it. Cedar `changes.read` and `changes.guide_write`
//! decide inside the conversation service.
use super::{socket::success, state::ProductRouteState};
use crate::conversation::application::{ChangesFailure, ConversationChanges, ConversationService};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_changes::application::{ChangesError, FileRequest, FileSide};
use nessa_changes::infrastructure::wire as changes_wire;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::generated::{
    ChangeGuide, ChangesErrorCode, ChangesFileParams, ChangesGuideReadParams,
    ChangesGuideReadResult, ChangesGuideSetParams, ChangesGuideSetResult, ChangesReadParams,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame};
use serde::de::DeserializeOwned;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(service) = state.conversation.service.as_ref() else {
        return refuse(&frame.id, "temporarily_unavailable", None);
    };
    let caller = super::conversation::caller(session, frame.id.clone());
    let answer = match frame.method.as_str() {
        "changes.read" => read(service, &caller, &frame).await,
        "changes.file" => file(service, &caller, &frame).await,
        "changes.guide.read" => guide_read(service, &caller, &frame).await,
        "changes.guide.set" => guide_set(service, &caller, &frame).await,
        _ => Err(Refused::Invalid),
    };
    match answer {
        Ok(message) => message,
        Err(refused) => refused.answer(&frame.id),
    }
}

type Caller = crate::conversation::application::ConversationCaller;

enum Refused {
    Invalid,
    Failure(ChangesFailure),
}

impl From<ChangesFailure> for Refused {
    fn from(failure: ChangesFailure) -> Self {
        Self::Failure(failure)
    }
}

impl Refused {
    fn answer(self, id: &str) -> OutgoingMessage {
        match self {
            Self::Invalid => refuse(id, ChangesErrorCode::InvalidRequest.as_str(), None),
            Self::Failure(ChangesFailure::NotFound) => {
                refuse(id, ChangesErrorCode::ConversationNotFound.as_str(), None)
            }
            Self::Failure(ChangesFailure::Unavailable) => {
                refuse(id, "temporarily_unavailable", None)
            }
            Self::Failure(ChangesFailure::Changes(error)) => changes_refusal(id, &error),
        }
    }
}

fn changes_refusal(id: &str, error: &ChangesError) -> OutgoingMessage {
    match changes_wire::error_code(error) {
        Some(code) => refuse(id, code.as_str(), Some(&changes_wire::error_message(error))),
        None => refuse(id, "temporarily_unavailable", None),
    }
}

fn refuse(id: &str, code: &str, message: Option<&str>) -> OutgoingMessage {
    OutgoingMessage::Response(ResponseFrame::failure(id, code, message.unwrap_or(code)))
}

fn params<T: DeserializeOwned>(frame: &RequestFrame) -> Result<T, Refused> {
    serde_json::from_value(frame.params.clone()).map_err(|_| Refused::Invalid)
}

fn conversation(id: &str) -> Result<ConversationId, Refused> {
    ConversationId::new(id).map_err(|_| Refused::Invalid)
}

async fn read(
    service: &ConversationService,
    caller: &Caller,
    frame: &RequestFrame,
) -> Result<OutgoingMessage, Refused> {
    let params: ChangesReadParams = params(frame)?;
    let id = conversation(&params.conversation_id)?;
    let (version, offset) = match &params.page {
        Some(page) => (Some(page.version.as_str()), page.offset),
        None => (None, 0),
    };
    let result = match service.read_changes(caller, &id, version).await? {
        ConversationChanges::Elsewhere => changes_wire::read_result(None, offset),
        ConversationChanges::Read(read) => changes_wire::read_result(Some(&read), offset),
    };
    let result = result.ok_or(Refused::Invalid)?;
    Ok(success(&frame.id, &result))
}

async fn file(
    service: &ConversationService,
    caller: &Caller,
    frame: &RequestFrame,
) -> Result<OutgoingMessage, Refused> {
    let params: ChangesFileParams = params(frame)?;
    let id = conversation(&params.conversation_id)?;
    let side = match params.side.as_str() {
        "old" => FileSide::Old,
        "new" => FileSide::New,
        _ => return Err(Refused::Invalid),
    };
    let request = FileRequest {
        version: params.version,
        path: params.path,
        side,
        old_blob: params.old_blob,
        new_blob: params.new_blob,
        offset: params.offset,
        max_bytes: params.max_bytes,
    };
    let answer = service.read_change_file(caller, &id, request).await?;
    Ok(success(&frame.id, &changes_wire::file_result(answer)))
}

async fn guide_read(
    service: &ConversationService,
    caller: &Caller,
    frame: &RequestFrame,
) -> Result<OutgoingMessage, Refused> {
    let params: ChangesGuideReadParams = params(frame)?;
    let id = conversation(&params.conversation_id)?;
    let mut result = ChangesGuideReadResult {
        root: None,
        guide: None,
        version: None,
    };
    if let Some((root, stored)) = service.read_change_guide(caller, &id).await? {
        result.root = Some(root.to_string_lossy().into_owned());
        if let Some(stored) = stored {
            if let Ok(guide) = serde_json::from_value::<ChangeGuide>(stored.guide) {
                result.guide = Some(guide);
                result.version = Some(stored.version.to_string());
            }
        }
    }
    Ok(success(&frame.id, &result))
}

async fn guide_set(
    service: &ConversationService,
    caller: &Caller,
    frame: &RequestFrame,
) -> Result<OutgoingMessage, Refused> {
    let params: ChangesGuideSetParams = params(frame)?;
    let id = conversation(&params.conversation_id)?;
    let guide = serde_json::to_value(&params.guide).map_err(|_| Refused::Invalid)?;
    let (root, version) = service
        .set_change_guide(caller, &id, &params.version, guide)
        .await?;
    Ok(success(
        &frame.id,
        &ChangesGuideSetResult {
            root: root.to_string_lossy().into_owned(),
            version: version.to_string(),
        },
    ))
}
