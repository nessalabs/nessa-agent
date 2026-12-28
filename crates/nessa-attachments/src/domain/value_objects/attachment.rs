use super::MediaType;
use crate::domain::AttachmentError;
use nessa_agent_domain::{
    agent_execution::prompts::ImageReference,
    common::value_objects::{ImageMediaType, Sha256Digest},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Attachment {
    digest: Sha256Digest,
    media_type: MediaType,
    size: u64,
}
impl Attachment {
    pub const MAX_BYTES: u64 =
        nessa_agent_domain::agent_execution::prompts::UploadedFileReference::MAX_BYTES;

    pub fn new(
        digest: Sha256Digest,
        media_type: MediaType,
        size: u64,
    ) -> Result<Self, AttachmentError> {
        if size == 0 || size > Self::MAX_BYTES {
            return Err(AttachmentError::Size);
        }
        Ok(Self {
            digest,
            media_type,
            size,
        })
    }
    pub fn of_image(image: &ImageReference) -> Self {
        Self {
            digest: image.digest(),
            media_type: MediaType::of_image(image.media_type()),
            size: image.size(),
        }
    }
    pub fn as_image(&self) -> Option<ImageReference> {
        let media_type = ImageMediaType::parse(self.media_type.as_str()).ok()?;
        ImageReference::new(self.digest, media_type, self.size).ok()
    }
    pub fn digest(&self) -> Sha256Digest {
        self.digest
    }
    pub fn media_type(&self) -> &MediaType {
        &self.media_type
    }
    pub fn size(&self) -> u64 {
        self.size
    }
}
