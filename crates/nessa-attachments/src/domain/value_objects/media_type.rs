use crate::domain::AttachmentError;
use nessa_agent_domain::common::value_objects::{ImageMediaType, MediaType as Declared};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MediaType(Declared);
impl MediaType {
    pub const MAX_BYTES: usize = Declared::MAX_BYTES;

    pub fn parse(value: &str) -> Result<Self, AttachmentError> {
        Declared::parse(value)
            .map(Self)
            .map_err(|_| AttachmentError::MediaType)
    }
    pub fn of_image(image: ImageMediaType) -> Self {
        Self(Declared::of_image(image))
    }
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
    pub fn is_image(&self) -> bool {
        self.as_str().starts_with("image/")
    }
}
impl fmt::Display for MediaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
