use super::publish_file::{newest, PublishFileError, MAX_DOCUMENT_BYTES};
use super::ConversationService;
use crate::application::AgentToolSource;
use nessa_sdk::application::agent_execution::sessions::{is_document, ArtifactId};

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

impl ConversationService {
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
