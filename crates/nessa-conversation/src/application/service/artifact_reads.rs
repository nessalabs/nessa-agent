use super::publish_file::{newest, PublishFileError, MAX_DOCUMENT_BYTES};
use super::ConversationService;
use crate::application::AgentToolSource;
use nessa_sdk::application::agent_execution::sessions::{is_document, published_files, ArtifactId};
use std::cmp::Reverse;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactText {
    pub artifact: ArtifactId,
    pub version: u32,
    pub newest: u32,
    pub name: String,
    pub media_type: String,
    pub text: String,
}

#[derive(Debug)]
pub enum ReadArtifactError {
    Publish(PublishFileError),
    TooLarge,
    NotText,
}

impl ReadArtifactError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Publish(error) => error.code(),
            Self::TooLarge => "too_large",
            Self::NotText => "not_text",
        }
    }
}

/// One artifact the chat shows, as `list_artifacts` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRow {
    pub artifact: ArtifactId,
    pub name: String,
    pub media_type: String,
    pub newest: u32,
    pub recorded_at_ms: u64,
    pub open_threads: u32,
}

impl ArtifactRow {
    fn key(&self) -> (Reverse<u64>, String) {
        (Reverse(self.recorded_at_ms), self.artifact.to_string())
    }

    /// The cursor that lists the rows after this one.
    pub fn cursor(&self) -> String {
        format!("{}.{}", self.recorded_at_ms, self.artifact)
    }
}

/// Rows of `list_artifacts`, the most recently versioned first (ties by
/// artifactId), and the cursor of the rest when more remain. The order is
/// a fact of each row, so a cursor names a place in it that versions made
/// or removed in between neither skip nor repeat, except the artifact that
/// moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactsPage {
    pub rows: Vec<ArtifactRow>,
    pub next: Option<String>,
}

impl ArtifactsPage {
    /// Most rows one page holds before it is fitted to one answer.
    pub const MAX_ROWS: usize = 256;
    /// Most bytes of a cursor: a 20-digit time, a dot and an artifactId.
    pub const MAX_CURSOR_BYTES: usize = 21 + ArtifactId::TEXT_BYTES;

    /// Read a cursor [`ArtifactRow::cursor`] wrote.
    pub fn read_cursor(cursor: &str) -> Option<(u64, ArtifactId)> {
        let (at, artifact) = cursor.split_once('.')?;
        if at.is_empty() || !at.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        Some((at.parse().ok()?, ArtifactId::read(artifact)?))
    }
}

impl ConversationService {
    /// The artifacts the agent's chat shows now, after `after` in the order
    /// [`ArtifactsPage`] keeps, each with how many of its comment threads
    /// are open.
    pub async fn agent_list_artifacts(
        &self,
        source: &AgentToolSource,
        after: Option<(u64, ArtifactId)>,
    ) -> Result<ArtifactsPage, ReadArtifactError> {
        let publish = ReadArtifactError::Publish;
        let live = self
            .live(&source.source)
            .await
            .ok_or(publish(PublishFileError::LeaseEnded))?;
        let records = live
            .agent
            .session_manager()
            .artifact_records()
            .await
            .ok_or(publish(PublishFileError::Unavailable))?;
        let open = match self.comment_store() {
            Ok(store) => store
                .open_threads(&source.source)
                .await
                .map_err(|_| publish(PublishFileError::Unavailable))?,
            Err(_) => Default::default(),
        };
        let mut rows: Vec<ArtifactRow> = published_files(&records)
            .into_iter()
            .map(|record| ArtifactRow {
                artifact: record.id,
                name: record.name.as_str().to_owned(),
                media_type: record.file.media_type().as_str().to_owned(),
                newest: record.version,
                recorded_at_ms: record.recorded_at_ms,
                open_threads: open.get(&record.id).copied().unwrap_or(0),
            })
            .collect();
        rows.sort_by_key(ArtifactRow::key);
        if let Some((at, artifact)) = after {
            let cut = (Reverse(at), artifact.to_string());
            rows.retain(|row| row.key() > cut);
        }
        let next = (rows.len() > ArtifactsPage::MAX_ROWS)
            .then(|| rows[ArtifactsPage::MAX_ROWS - 1].cursor());
        rows.truncate(ArtifactsPage::MAX_ROWS);
        Ok(ArtifactsPage { rows, next })
    }

    pub async fn agent_read_artifact(
        &self,
        source: &AgentToolSource,
        artifact: ArtifactId,
        version: Option<u32>,
    ) -> Result<ArtifactText, ReadArtifactError> {
        let publish = ReadArtifactError::Publish;
        let live = self
            .live(&source.source)
            .await
            .ok_or(publish(PublishFileError::LeaseEnded))?;
        let versions = live
            .agent
            .session_manager()
            .artifact_versions(&artifact)
            .await
            .ok_or(publish(PublishFileError::Unavailable))?;
        let newest = newest(&versions).ok_or(publish(PublishFileError::NotFound))?;
        let read = match version {
            Some(version) => versions
                .iter()
                .find(|record| record.version == version)
                .ok_or(publish(PublishFileError::NotFound))?,
            None => newest,
        };
        if !is_document(read.file.media_type()) {
            return Err(publish(PublishFileError::NotADocument));
        }
        if read.file.size() > MAX_DOCUMENT_BYTES as u64 {
            return Err(ReadArtifactError::TooLarge);
        }
        let bytes = self
            .held_text(source, &read.file, MAX_DOCUMENT_BYTES)
            .await
            .map_err(publish)?;
        let text = String::from_utf8(bytes).map_err(|_| ReadArtifactError::NotText)?;
        Ok(ArtifactText {
            artifact,
            version: read.version,
            newest: newest.version,
            name: read.name.as_str().to_owned(),
            media_type: read.file.media_type().as_str().to_owned(),
            text,
        })
    }
}
