use super::{
    Attachment, AttachmentCaller, BeginError, BeginUpload, Caller, ConversationId, MediaType,
    Sha256Digest,
};

pub(super) struct DescribedUpload {
    pub(super) conversation_id: ConversationId,
    pub(super) uploaded: Attachment,
    pub(super) initiator: Caller,
}

pub(super) fn describe_upload(
    caller: &AttachmentCaller,
    request: &BeginUpload,
) -> Result<DescribedUpload, BeginError> {
    Ok(DescribedUpload {
        conversation_id: ConversationId::new(&request.conversation_id)
            .map_err(|_| BeginError::InvalidRequest)?,
        uploaded: Attachment::new(
            Sha256Digest::parse(&request.digest).map_err(|_| BeginError::InvalidRequest)?,
            MediaType::parse(&request.media_type).map_err(|_| BeginError::InvalidRequest)?,
            request.size,
        )
        .map_err(|_| BeginError::InvalidRequest)?,
        initiator: Caller::new(
            caller.principal_id.clone(),
            &caller.surface_id,
            &request.request_id,
        )
        .map_err(|_| BeginError::InvalidRequest)?,
    })
}
