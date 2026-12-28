mod answers;
mod handlers;
mod service;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_attachments::application::{AttachmentCaller, BeginError, BeginOutcome, BeginUpload};
use nessa_attachments::entrypoint::socket::{PieceError, PieceOutcome};
use nessa_contract_sessions::methods::{AttachmentsBeginUpload, AttachmentsWriteUpload};
use nessa_gateway_frame::{Caller, Routes};
use nessa_session_view::domain::ConversationId;

use crate::door::Shut;

pub use service::ServiceUploads;

#[async_trait]
pub trait UploadDoor: Send + Sync {
    async fn may_upload(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut>;
}

#[derive(Clone, PartialEq, Eq)]
pub struct Piece {
    pub ticket: String,
    pub offset: u64,
    pub bytes: Vec<u8>,
    pub last: bool,
}

#[async_trait]
pub trait Uploads: Send + Sync {
    async fn begin(
        &self,
        by: AttachmentCaller,
        asked: BeginUpload,
    ) -> Result<BeginOutcome, BeginError>;

    async fn write(&self, piece: Piece) -> Result<PieceOutcome, PieceError>;
}

pub struct AttachmentsArea {
    pub door: Arc<dyn UploadDoor>,
    pub uploads: Option<Arc<dyn Uploads>>,
}

impl AttachmentsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<AttachmentsBeginUpload, _>(&area)
            .on::<AttachmentsWriteUpload, _>(&area)
    }
}
