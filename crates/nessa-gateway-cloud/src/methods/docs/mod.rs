mod seat;

use std::sync::Arc;

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_contract_cloud::shapes::{
    DocChangeParams, DocChangeResult, DocDoneParams, DocDoneResult, DocErrorCode, DocJoinParams,
    DocJoinResult, DocKeepParams, DocKeepResult, DocLeaveParams, DocPartParams, DocPartResult,
    DocPersonKeyResult, DocPresenceParams,
};
use nessa_docs::application::{Piece, MAX_KEPT_NUMBERS};
use nessa_docs::domain::DocRefusal;
use nessa_gateway_frame::{Caller, OnConnection, Opened, PerConnection, UntilItEnds};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::{NoParams, SharedRefusal};

use super::answers;
use super::refusal::Refusal;
use crate::live_docs::{DocHub, PIECE_BYTES};
use seat::{Desk, Seat};

#[async_trait]
pub trait LibraryDoor: Send + Sync {
    async fn open(&self, caller: &Caller) -> Result<(), SharedRefusal>;
}

pub struct DocsArea {
    hub: Option<DocHub>,
    door: Arc<dyn LibraryDoor>,
    seats: PerConnection<Seat>,
}

answers! {
    DocsArea {
        DocJoin => join,
        DocKeep => keep,
        DocPersonKey => person_key,
        DocPart => part,
        DocChange => change,
        DocPresence => presence,
        DocDone => done,
        DocLeave => leave,
    }
}

impl DocsArea {
    pub fn new(hub: Option<DocHub>, door: Arc<dyn LibraryDoor>) -> Arc<Self> {
        Arc::new(Self {
            hub,
            door,
            seats: PerConnection::default(),
        })
    }

    async fn desk(&self, caller: &Caller) -> Result<Desk, Refusal> {
        self.door.open(caller).await.map_err(Refusal::shared)?;
        let hub = self.hub.as_ref().ok_or_else(not_available_yet)?;
        let seat = self.seats.find(caller.connection());
        seat.ok_or_else(not_available_yet)?
            .desk(hub, caller)
            .ok_or_else(not_available_yet)
    }
}

impl OnConnection for DocsArea {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        self.seats.keep(connection.id, Seat::of(connection.tell))
    }
}

fn not_available_yet() -> Refusal {
    own(DocErrorCode::NotAvailableYet)
}

fn own(code: DocErrorCode) -> Refusal {
    Refusal::own(code.as_str())
}

fn refused(refusal: DocRefusal) -> Refusal {
    own(match refusal {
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
        | DocRefusal::ThreadGone => return Refusal::INVALID,
        DocRefusal::Unavailable => return Refusal::shared(SharedRefusal::Unavailable),
    })
}

fn not_changed(refusal: DocRefusal) -> Refusal {
    let may_be_done = matches!(
        refusal,
        DocRefusal::Unavailable | DocRefusal::Ended | DocRefusal::SavedWithoutVersion
    );
    let refusal = refused(refusal);
    if may_be_done {
        refusal.perhaps_done()
    } else {
        refusal
    }
}

fn bytes(data: &str) -> Result<Vec<u8>, Refusal> {
    let bytes = STANDARD.decode(data).ok();
    let bytes = bytes.filter(|bytes| bytes.len() <= PIECE_BYTES);
    bytes.ok_or(Refusal::INVALID)
}

async fn join(
    area: &DocsArea,
    caller: &Caller,
    asked: DocJoinParams,
) -> Result<DocJoinResult, Refusal> {
    let desk = area.desk(caller).await?;
    let have = asked.have.as_deref().map(bytes).transpose()?;
    let joined = desk.join(&asked.artifact_id, have.as_deref()).await;
    let joined = joined.map_err(not_changed)?;
    Ok(DocJoinResult {
        live_id: joined.live_id,
        writer_id: joined.writer.into(),
        can_write: joined.can_write,
        head: joined.head,
        parts: joined.parts as u64,
    })
}

async fn keep(
    area: &DocsArea,
    caller: &Caller,
    asked: DocKeepParams,
) -> Result<DocKeepResult, Refusal> {
    let desk = area.desk(caller).await?;
    let numbers = usize::try_from(asked.numbers)
        .ok()
        .filter(|numbers| *numbers <= MAX_KEPT_NUMBERS)
        .ok_or(Refusal::INVALID)?;
    let kept = desk.keep(&asked.artifact_id, numbers).await;
    let kept = kept.map_err(not_changed)?;
    Ok(DocKeepResult {
        can_write: kept.can_write,
        writers: kept.writers.iter().map(|one| one.get().into()).collect(),
    })
}

async fn person_key(
    area: &DocsArea,
    caller: &Caller,
    _: NoParams,
) -> Result<DocPersonKeyResult, Refusal> {
    let desk = area.desk(caller).await?;
    let key = desk.person_key().ok_or_else(not_available_yet)?;
    Ok(DocPersonKeyResult {
        key: STANDARD.encode(key),
    })
}

async fn part(
    area: &DocsArea,
    caller: &Caller,
    asked: DocPartParams,
) -> Result<DocPartResult, Refusal> {
    let desk = area.desk(caller).await?;
    let part = usize::try_from(asked.part).map_err(|_| Refusal::INVALID)?;
    let read = desk.part(&asked.live_id, part).map_err(refused)?;
    Ok(DocPartResult {
        data: STANDARD.encode(read.ok_or(Refusal::INVALID)?),
    })
}

async fn change(
    area: &DocsArea,
    caller: &Caller,
    asked: DocChangeParams,
) -> Result<DocChangeResult, Refusal> {
    let desk = area.desk(caller).await?;
    let data = bytes(&asked.data)?;
    let piece = Piece {
        at: u32::try_from(asked.piece).map_err(|_| Refusal::INVALID)?,
        data: &data,
        more: asked.more.unwrap_or_default(),
    };
    let seq = desk.change(&asked.live_id, piece).await;
    Ok(DocChangeResult {
        seq: seq.map_err(not_changed)?,
    })
}

async fn presence(
    area: &DocsArea,
    caller: &Caller,
    asked: DocPresenceParams,
) -> Result<EmptyResult, Refusal> {
    let desk = area.desk(caller).await?;
    let shown = desk.presence(&asked.live_id, bytes(&asked.data)?).await;
    shown.map_err(not_changed)?;
    Ok(EmptyResult {})
}

async fn done(
    area: &DocsArea,
    caller: &Caller,
    asked: DocDoneParams,
) -> Result<DocDoneResult, Refusal> {
    let desk = area.desk(caller).await?;
    let version = desk.done(&asked.live_id).await.map_err(not_changed)?;
    Ok(DocDoneResult {
        version: version.into(),
    })
}

async fn leave(
    area: &DocsArea,
    caller: &Caller,
    asked: DocLeaveParams,
) -> Result<EmptyResult, Refusal> {
    area.desk(caller).await?.leave(&asked.live_id).await;
    Ok(EmptyResult {})
}
