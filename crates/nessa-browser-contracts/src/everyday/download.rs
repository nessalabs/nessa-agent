//! Downloads. A finished one is listed once. A failed one is not listed as saved.

use std::fmt;

use crate::caps::{MAX_DOWNLOAD_DESTINATION_BYTES, MAX_DOWNLOAD_NAME_BYTES, MAX_REQUEST_ID_BYTES};
use crate::identity::{graphic_token, IdentityError};

/// A download's identity.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct DownloadId(String);

impl DownloadId {
    /// A visible ASCII token, at most [`MAX_REQUEST_ID_BYTES`] bytes.
    pub fn parse(text: &str) -> Result<Self, IdentityError> {
        graphic_token(text, MAX_REQUEST_ID_BYTES).map(Self)
    }

    /// The id as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why handoff metadata was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandoffError {
    /// The suggested name is empty, too long, or has a path separator or NUL.
    Name,
    /// The destination is empty, too long, or has a NUL.
    Destination,
}

impl fmt::Display for HandoffError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Name => "download name",
            Self::Destination => "download destination",
        })
    }
}

impl std::error::Error for HandoffError {}

/// Where a finished download was handed off. This is metadata, not a file read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DownloadHandoff {
    suggested_name: String,
    destination: String,
}

impl DownloadHandoff {
    /// A file name and the destination the person chose.
    pub fn new(suggested_name: &str, destination: &str) -> Result<Self, HandoffError> {
        if suggested_name.is_empty()
            || suggested_name.len() > MAX_DOWNLOAD_NAME_BYTES
            || suggested_name
                .chars()
                .any(|character| character == '\0' || character == '/' || character == '\\')
        {
            return Err(HandoffError::Name);
        }
        if destination.is_empty()
            || destination.len() > MAX_DOWNLOAD_DESTINATION_BYTES
            || destination.chars().any(|character| character == '\0')
        {
            return Err(HandoffError::Destination);
        }
        Ok(Self {
            suggested_name: suggested_name.to_string(),
            destination: destination.to_string(),
        })
    }

    /// The file name suggested for the download.
    pub fn suggested_name(&self) -> &str {
        &self.suggested_name
    }

    /// The destination the person chose.
    pub fn destination(&self) -> &str {
        &self.destination
    }
}

/// Whether a download finished or failed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DownloadRecord {
    /// The file was handed off.
    Saved(DownloadHandoff),
    /// The download failed and is not listed as saved.
    Failed,
}

/// A saved download in the list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SavedDownload {
    id: DownloadId,
    handoff: DownloadHandoff,
}

impl SavedDownload {
    /// A saved row. The registry is what lists it; this only pairs the id and the handoff.
    pub fn new(id: DownloadId, handoff: DownloadHandoff) -> Self {
        Self { id, handoff }
    }

    /// The download id.
    pub fn id(&self) -> &DownloadId {
        &self.id
    }

    /// The handoff metadata.
    pub fn handoff(&self) -> &DownloadHandoff {
        &self.handoff
    }
}

/// Whether `record` stored a new row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Recorded {
    /// This id was not in the registry.
    Stored,
    /// This id was already recorded, and the first record stands.
    AlreadyStored,
}

/// The download list.
pub trait DownloadRegistry: Send {
    /// Record `id`. A second record for the same id does not replace the first.
    fn record(&mut self, id: DownloadId, status: DownloadRecord) -> Recorded;

    /// Finished downloads, in the order they were first recorded.
    fn saved(&self) -> Vec<SavedDownload>;
}

/// In-memory download list.
#[cfg(any(test, feature = "test-doubles"))]
#[derive(Clone, Debug, Default)]
pub struct FakeDownloadRegistry {
    entries: Vec<(DownloadId, DownloadRecord)>,
}

#[cfg(any(test, feature = "test-doubles"))]
impl FakeDownloadRegistry {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(any(test, feature = "test-doubles"))]
impl DownloadRegistry for FakeDownloadRegistry {
    fn record(&mut self, id: DownloadId, status: DownloadRecord) -> Recorded {
        if self.entries.iter().any(|(existing, _)| existing == &id) {
            return Recorded::AlreadyStored;
        }
        self.entries.push((id, status));
        Recorded::Stored
    }

    fn saved(&self) -> Vec<SavedDownload> {
        self.entries
            .iter()
            .filter_map(|(id, status)| match status {
                DownloadRecord::Saved(handoff) => Some(SavedDownload {
                    id: id.clone(),
                    handoff: handoff.clone(),
                }),
                DownloadRecord::Failed => None,
            })
            .collect()
    }
}
