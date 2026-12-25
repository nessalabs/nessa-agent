use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use nessa_attachments::application::{AttachmentCaller, BeginUpload};
use nessa_attachments::entrypoint::socket::MAX_PIECE_BYTES;
use nessa_contract_sessions::methods::{AttachmentsBeginUpload, AttachmentsWriteUpload};
use nessa_contract_sessions::shapes::{AttachmentsBeginUploadParams, AttachmentsWriteUploadParams};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::{Applied, Method, ReadBack, SharedRefusal};
use nessa_session_view::domain::ConversationId;

use super::{answers, AttachmentsArea, Piece, Uploads};
use crate::failed::told;

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

fn refused<E: ReadBack>((code, applied): (Code, Applied)) -> Refused<E> {
    told(code.as_str(), None, applied)
}

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

impl AttachmentsArea {
    fn uploads<E: ReadBack>(&self) -> Result<&dyn Uploads, Refused<E>> {
        self.uploads
            .as_deref()
            .ok_or_else(|| refused((Code::NotSupported, Applied::No)))
    }
}

#[async_trait]
impl Handle<AttachmentsBeginUpload> for AttachmentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AttachmentsBeginUploadParams,
    ) -> Answer<AttachmentsBeginUpload> {
        let uploads = self.uploads()?;
        let chat = ConversationId::new(&params.session_id).map_err(|_| invalid())?;
        let door = self.door.may_upload(caller, &chat).await;
        door.map_err(|shut| shut.refused(|code| ReadBack::from_wire(code, None)))?;
        let by = AttachmentCaller {
            organization_id: caller.organization().clone(),
            principal_id: caller.principal().clone(),
            surface_id: caller.credential().as_str().to_owned(),
        };
        let asked = BeginUpload {
            conversation_id: params.session_id,
            request_id: params.request_id.clone(),
            digest: params.digest,
            media_type: params.media_type,
            size: params.size,
        };
        match uploads.begin(by, asked).await {
            Ok(outcome) => Ok(answers::begun(params.request_id, outcome)),
            Err(error) => Err(refused(answers::not_begun(error))),
        }
    }
}

#[async_trait]
impl Handle<AttachmentsWriteUpload> for AttachmentsArea {
    async fn handle(
        &self,
        _: &Caller,
        params: AttachmentsWriteUploadParams,
    ) -> Answer<AttachmentsWriteUpload> {
        let uploads = self.uploads()?;
        let bytes = STANDARD.decode(&params.data).map_err(|_| invalid())?;
        if bytes.len() > MAX_PIECE_BYTES || (bytes.is_empty() && !params.last) {
            return Err(invalid());
        }
        let up_to = params.offset.saturating_add(bytes.len() as u64);
        let piece = Piece {
            ticket: params.ticket,
            offset: params.offset,
            bytes,
            last: params.last,
        };
        match uploads.write(piece).await {
            Ok(outcome) => Ok(answers::written(up_to, outcome)),
            Err(error) => Err(refused(answers::not_written(error))),
        }
    }
}
