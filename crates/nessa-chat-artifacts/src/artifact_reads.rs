use crate::artifacts::ChatAgentSource;
use crate::publish_file::{PublishFileError, MAX_DOCUMENT_BYTES};
use crate::ChatArtifacts;
use nessa_agent_ports::agent_execution::sessions::{is_document, ArtifactId};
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

    pub fn cursor(&self) -> String {
        format!("{}.{}", self.recorded_at_ms, self.artifact)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactsPage {
    pub rows: Vec<ArtifactRow>,
    pub next: Option<String>,
}

impl ArtifactsPage {
    pub const MAX_ROWS: usize = 256;
    pub const MAX_CURSOR_BYTES: usize = 21 + ArtifactId::TEXT_BYTES;

    pub fn read_cursor(cursor: &str) -> Option<(u64, ArtifactId)> {
        let (at, artifact) = cursor.split_once('.')?;
        if at.is_empty() || !at.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        Some((at.parse().ok()?, ArtifactId::read(artifact)?))
    }
}

impl ChatArtifacts {
    pub async fn agent_list_artifacts(
        &self,
        source: &ChatAgentSource,
        after: Option<(u64, ArtifactId)>,
    ) -> Result<ArtifactsPage, ReadArtifactError> {
        let publish = |error| ReadArtifactError::Publish(PublishFileError::of_port(error));
        if !self.facts().is_running(&source.conversation).await {
            return Err(ReadArtifactError::Publish(PublishFileError::LeaseEnded));
        }
        let linked = self.linked(&source.conversation).await.map_err(publish)?;
        let open = match self.artifact_store() {
            Some(store) => store
                .open_threads(source.conversation.clone())
                .await
                .map_err(|error| ReadArtifactError::Publish(PublishFileError::of_store(error)))?,
            None => Default::default(),
        };
        let mut rows: Vec<ArtifactRow> = linked
            .into_iter()
            .map(|linked| {
                let artifact = linked.artifact;
                ArtifactRow {
                    artifact: artifact.id,
                    name: artifact.name.as_str().to_owned(),
                    media_type: artifact.newest.file.media_type().as_str().to_owned(),
                    newest: artifact.newest.number,
                    recorded_at_ms: artifact.newest.recorded_at_ms,
                    open_threads: open.get(&artifact.id).copied().unwrap_or(0),
                }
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
        source: &ChatAgentSource,
        artifact: ArtifactId,
        version: Option<u32>,
    ) -> Result<ArtifactText, ReadArtifactError> {
        let publish = |error| ReadArtifactError::Publish(PublishFileError::of_port(error));
        if !self.facts().is_running(&source.conversation).await {
            return Err(ReadArtifactError::Publish(PublishFileError::LeaseEnded));
        }
        let listed = self
            .linked_artifact(&source.conversation, artifact)
            .await
            .map_err(publish)?;
        let asked = version.unwrap_or(listed.newest.number);
        let (read, bytes) = self
            .artifacts()
            .map_err(publish)?
            .read(artifact, asked, 0, MAX_DOCUMENT_BYTES)
            .await
            .map_err(|error| ReadArtifactError::Publish(PublishFileError::of_store(error)))?;
        if !is_document(read.file.media_type()) {
            return Err(ReadArtifactError::Publish(PublishFileError::NotADocument));
        }
        if read.file.size() > MAX_DOCUMENT_BYTES as u64 {
            return Err(ReadArtifactError::TooLarge);
        }
        let text = String::from_utf8(bytes).map_err(|_| ReadArtifactError::NotText)?;
        Ok(ArtifactText {
            artifact,
            version: read.number,
            newest: listed.newest.number.max(read.number),
            name: listed.name.as_str().to_owned(),
            media_type: read.file.media_type().as_str().to_owned(),
            text,
        })
    }
}
