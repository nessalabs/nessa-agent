use super::{
    not_available::refuse,
    read_access::library_reader,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::live_docs::{DocDesk, DocOwner, PIECE_BYTES};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_cloud::shapes::{
    DocChangeParams, DocChangeResult, DocDoneParams, DocDoneResult, DocErrorCode, DocJoinParams,
    DocJoinResult, DocKeepParams, DocKeepResult, DocLeaveParams, DocPartParams, DocPartResult,
    DocPersonKeyResult, DocPresenceParams,
};
use nessa_docs::application::{Piece, MAX_KEPT_NUMBERS};
use nessa_docs::domain::DocRefusal;
use nessa_product_values::shapes::EmptyResult;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

pub(super) fn owner(session: &AuthenticatedSession) -> DocOwner {
    let context = session.context();
    DocOwner {
        organization: context.organization_id().clone(),
        principal: context.principal_id().clone(),
        app: context.app_namespace().clone(),
        surface: context.credential_id().as_str().to_owned(),
    }
}

fn code(refusal: DocRefusal) -> DocErrorCode {
    match refusal {
        DocRefusal::NotFound => DocErrorCode::ArtifactNotFound,
        DocRefusal::NotADocument => DocErrorCode::NotADocument,
        DocRefusal::ReadOnly => DocErrorCode::ReadOnly,
        DocRefusal::MissingChanges => DocErrorCode::MissingChanges,
        DocRefusal::InvalidChange => DocErrorCode::InvalidChange,
        DocRefusal::TooLarge => DocErrorCode::TooLarge,
        DocRefusal::Full => DocErrorCode::LiveFull,
        DocRefusal::Ended => DocErrorCode::LiveEnded,
        DocRefusal::NoRoom(_) | DocRefusal::SavedWithoutVersion => DocErrorCode::VersionCap,
        DocRefusal::Edit(_)
        | DocRefusal::Stale
        | DocRefusal::ReplaceRequired
        | DocRefusal::RequestConflict
        | DocRefusal::ThreadGone => DocErrorCode::InvalidRequest,
        DocRefusal::Unavailable => DocErrorCode::TemporarilyUnavailable,
    }
}

fn params<T: DeserializeOwned>(params: Value) -> Result<T, DocErrorCode> {
    serde_json::from_value(params).map_err(|_| DocErrorCode::InvalidRequest)
}

fn bytes(data: &str) -> Result<Vec<u8>, DocErrorCode> {
    let bytes = STANDARD.decode(data).ok();
    let bytes = bytes.filter(|bytes| bytes.len() <= PIECE_BYTES);
    bytes.ok_or(DocErrorCode::InvalidRequest)
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
    desk: Option<&DocDesk>,
) -> OutgoingMessage {
    if let Err(code) = library_reader(state, session).await {
        return failure(&frame.id, code);
    }
    let Some(desk) = desk else {
        return refuse(
            frame,
            DocErrorCode::InvalidRequest.as_str(),
            DocErrorCode::NotAvailableYet.as_str(),
        );
    };
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let answer = match method.as_str() {
        nessa_contract_cloud::methods::names::DOC_JOIN => answered(&id, join(desk, params).await),
        nessa_contract_cloud::methods::names::DOC_KEEP => answered(&id, keep(desk, params).await),
        nessa_contract_cloud::methods::names::DOC_PERSON_KEY => answered(&id, person_key(desk)),
        nessa_contract_cloud::methods::names::DOC_PART => answered(&id, part(desk, params)),
        nessa_contract_cloud::methods::names::DOC_CHANGE => {
            answered(&id, change(desk, params).await)
        }
        nessa_contract_cloud::methods::names::DOC_PRESENCE => {
            answered(&id, presence(desk, params).await)
        }
        nessa_contract_cloud::methods::names::DOC_DONE => answered(&id, done(desk, params).await),
        nessa_contract_cloud::methods::names::DOC_LEAVE => answered(&id, leave(desk, params).await),
        _ => Err(DocErrorCode::InvalidRequest),
    };
    answer.unwrap_or_else(|code| failure(&id, code.as_str()))
}

fn answered<T: Serialize>(
    id: &str,
    result: Result<T, DocErrorCode>,
) -> Result<OutgoingMessage, DocErrorCode> {
    result.map(|result| success(id, &result))
}

async fn join(desk: &DocDesk, asked: Value) -> Result<DocJoinResult, DocErrorCode> {
    let asked: DocJoinParams = params(asked)?;
    let have = asked.have.as_deref().map(bytes).transpose()?;
    let joined = desk.join(&asked.artifact_id, have.as_deref()).await;
    let joined = joined.map_err(code)?;
    Ok(DocJoinResult {
        live_id: joined.live_id,
        writer_id: joined.writer.into(),
        can_write: joined.can_write,
        head: joined.head,
        parts: joined.parts as u64,
    })
}

async fn keep(desk: &DocDesk, asked: Value) -> Result<DocKeepResult, DocErrorCode> {
    let asked: DocKeepParams = params(asked)?;
    let numbers = usize::try_from(asked.numbers)
        .ok()
        .filter(|numbers| *numbers <= MAX_KEPT_NUMBERS)
        .ok_or(DocErrorCode::InvalidRequest)?;
    let kept = desk.keep(&asked.artifact_id, numbers).await.map_err(code)?;
    Ok(DocKeepResult {
        can_write: kept.can_write,
        writers: kept.writers.iter().map(|one| one.get().into()).collect(),
    })
}

fn person_key(desk: &DocDesk) -> Result<DocPersonKeyResult, DocErrorCode> {
    let key = desk.person_key().ok_or(DocErrorCode::NotAvailableYet)?;
    Ok(DocPersonKeyResult {
        key: STANDARD.encode(key),
    })
}

fn part(desk: &DocDesk, asked: Value) -> Result<DocPartResult, DocErrorCode> {
    let asked: DocPartParams = params(asked)?;
    let part = usize::try_from(asked.part).map_err(|_| DocErrorCode::InvalidRequest)?;
    let read = desk.part(&asked.live_id, part);
    let read = read.map_err(code)?.ok_or(DocErrorCode::InvalidRequest)?;
    Ok(DocPartResult {
        data: STANDARD.encode(read),
    })
}

async fn change(desk: &DocDesk, asked: Value) -> Result<DocChangeResult, DocErrorCode> {
    let asked: DocChangeParams = params(asked)?;
    let data = bytes(&asked.data)?;
    let piece = Piece {
        at: u32::try_from(asked.piece).map_err(|_| DocErrorCode::InvalidRequest)?,
        data: &data,
        more: asked.more.unwrap_or_default(),
    };
    let seq = desk.change(&asked.live_id, piece).await.map_err(code)?;
    Ok(DocChangeResult { seq })
}

async fn presence(desk: &DocDesk, asked: Value) -> Result<EmptyResult, DocErrorCode> {
    let asked: DocPresenceParams = params(asked)?;
    let shown = desk.presence(&asked.live_id, bytes(&asked.data)?).await;
    shown.map_err(code)?;
    Ok(EmptyResult {})
}

async fn done(desk: &DocDesk, asked: Value) -> Result<DocDoneResult, DocErrorCode> {
    let asked: DocDoneParams = params(asked)?;
    let version = desk.done(&asked.live_id).await.map_err(code)?;
    Ok(DocDoneResult {
        version: version.into(),
    })
}

async fn leave(desk: &DocDesk, asked: Value) -> Result<EmptyResult, DocErrorCode> {
    let asked: DocLeaveParams = params(asked)?;
    desk.leave(&asked.live_id).await;
    Ok(EmptyResult {})
}
