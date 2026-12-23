use super::StorageError;

/// The name a session store gives to one lifetime of a conversation's stream.
/// Erasing the stream ends it, and the next one gets another. The text is the
/// store's own; nothing here reads meaning from it.
/// It is not a permission to read or write.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StreamIncarnation(Box<str>);

impl StreamIncarnation {
    /// Maximum UTF-8 byte length of the text.
    pub const MAX_BYTES: usize = 128;

    /// Keep `value` exactly, including Unicode and surrounding whitespace.
    ///
    /// # Errors
    /// Returns [`StorageError::Corrupt`] for blank text or more than
    /// [`Self::MAX_BYTES`] bytes.
    pub fn new(value: impl AsRef<str>) -> Result<Self, StorageError> {
        let value = value.as_ref();
        if value.len() > Self::MAX_BYTES || value.trim().is_empty() {
            return Err(StorageError::Corrupt(format!(
                "a stream incarnation must be 1 to {} bytes and not blank",
                Self::MAX_BYTES
            )));
        }
        Ok(Self(value.into()))
    }

    /// Borrow the exact text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
#[path = "../../../../tests/application/agent_execution/sessions/storage/stream_incarnation.rs"]
mod tests;
