use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_attachments::application::{
    AttachmentCaller, BeginError, BeginOutcome, BeginUpload, TicketSecret, UploadError,
    UploadRejection,
};
use nessa_attachments::domain::{Attachment, MediaType};
use nessa_attachments::entrypoint::socket::{PieceError, PieceOutcome};
use nessa_gateway_frame::Caller;
use nessa_session_view::domain::ConversationId;

use crate::attachments::{Piece, UploadDoor, Uploads};
use crate::door::Shut;

pub const EXPIRES_AT_MS: u64 = 1_700_000_300_000;

struct Arriving {
    file: Attachment,
    chat: String,
    received: u64,
}

#[derive(Default)]
struct Kept {
    arriving: HashMap<String, Arriving>,
    held: Vec<(String, Attachment)>,
    not_begun: Option<BeginError>,
    not_written: Option<PieceError>,
    begun_by: Vec<AttachmentCaller>,
    made: u8,
}

#[derive(Default)]
pub struct StandInUploads(Mutex<Kept>);

impl StandInUploads {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn refuse_to_begin(&self, why: BeginError) {
        self.kept().not_begun = Some(why);
    }

    pub fn refuse_the_piece(&self, why: PieceError) {
        self.kept().not_written = Some(why);
    }

    pub fn begun_by(&self) -> Vec<AttachmentCaller> {
        self.kept().begun_by.clone()
    }

    pub fn held(&self) -> Vec<Attachment> {
        self.kept()
            .held
            .iter()
            .map(|(_, file)| file.clone())
            .collect()
    }
}

fn file(asked: &BeginUpload) -> Option<Attachment> {
    let digest = Sha256Digest::parse(&asked.digest).ok()?;
    let kind = MediaType::parse(&asked.media_type).ok()?;
    Attachment::new(digest, kind, asked.size).ok()
}

#[async_trait]
impl Uploads for StandInUploads {
    async fn begin(
        &self,
        by: AttachmentCaller,
        asked: BeginUpload,
    ) -> Result<BeginOutcome, BeginError> {
        let mut kept = self.kept();
        if let Some(why) = kept.not_begun.take() {
            return Err(why);
        }
        let file = file(&asked).ok_or(BeginError::InvalidRequest)?;
        kept.begun_by.push(by);
        let chat = asked.conversation_id;
        if kept.held.contains(&(chat.clone(), file.clone())) {
            return Ok(BeginOutcome::Stored(file));
        }
        kept.made += 1;
        let ticket = TicketSecret::from_bytes([kept.made; 32]);
        let arriving = Arriving {
            file,
            chat,
            received: 0,
        };
        kept.arriving.insert(ticket.expose(), arriving);
        Ok(BeginOutcome::UploadRequired {
            ticket,
            expires_at_ms: EXPIRES_AT_MS,
        })
    }

    async fn write(&self, piece: Piece) -> Result<PieceOutcome, PieceError> {
        let mut kept = self.kept();
        if let Some(why) = kept.not_written.take() {
            kept.arriving.remove(&piece.ticket);
            return Err(why);
        }
        if TicketSecret::parse(&piece.ticket).is_none() {
            return Err(PieceError::TicketInvalid);
        }
        let Some(arriving) = kept.arriving.get_mut(&piece.ticket) else {
            return Err(match piece.offset {
                0 => PieceError::Upload(UploadError::TicketInvalid),
                _ => PieceError::OutOfOrder,
            });
        };
        if piece.offset != arriving.received {
            kept.arriving.remove(&piece.ticket);
            return Err(PieceError::OutOfOrder);
        }
        arriving.received += piece.bytes.len() as u64;
        let received = arriving.received;
        let too_much = received > arriving.file.size();
        if !piece.last && !too_much {
            return Ok(PieceOutcome::Taken { received });
        }
        let Some(arrived) = kept.arriving.remove(&piece.ticket) else {
            return Err(PieceError::OutOfOrder);
        };
        if received != arrived.file.size() {
            return Err(PieceError::Upload(UploadError::Rejected {
                reason: UploadRejection::SizeMismatch,
                evidence: nessa_attachments::application::AuditDelivery::Recorded,
            }));
        }
        kept.held.push((arrived.chat, arrived.file.clone()));
        Ok(PieceOutcome::Stored(arrived.file))
    }
}

#[derive(Debug, Default)]
pub struct StandInUploadDoor {
    pub shuts: Option<Shut>,
    asked: Mutex<Vec<(String, ConversationId)>>,
}

impl StandInUploadDoor {
    pub fn shut(why: Shut) -> Self {
        Self {
            shuts: Some(why),
            asked: Mutex::default(),
        }
    }

    pub fn asked(&self) -> Vec<(String, ConversationId)> {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.clone()
    }
}

#[async_trait]
impl UploadDoor for StandInUploadDoor {
    async fn may_upload(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        let asked = (caller.principal().as_str().to_owned(), chat.clone());
        let mut kept = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        kept.push(asked);
        self.shuts.map_or(Ok(()), Err)
    }
}
