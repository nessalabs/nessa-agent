use async_trait::async_trait;
use nessa_attachments::application::{
    AttachmentCaller, AttachmentService, BeginError, BeginOutcome, BeginUpload,
};
use nessa_attachments::entrypoint::socket::{PieceError, PieceOutcome, SocketUploads};

use super::{Piece, Uploads};

pub struct ServiceUploads {
    pub service: AttachmentService,
    pub in_pieces: SocketUploads,
}

#[async_trait]
impl Uploads for ServiceUploads {
    async fn begin(
        &self,
        by: AttachmentCaller,
        asked: BeginUpload,
    ) -> Result<BeginOutcome, BeginError> {
        self.service.begin(by, asked).await
    }

    async fn write(&self, piece: Piece) -> Result<PieceOutcome, PieceError> {
        let Piece {
            ticket,
            offset,
            bytes,
            last,
        } = piece;
        self.in_pieces
            .write(&self.service, &ticket, offset, bytes, last)
            .await
    }
}
