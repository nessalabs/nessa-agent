use std::sync::Arc;

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, PublishedFile};
use nessa_contract_work::methods::{ArtifactRead, ArtifactReadError};
use nessa_contract_work::shapes::{ArtifactReadParams, ArtifactReadResult};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

use super::malformed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldBy {
    Chat(ConversationId),
    Artifact(ArtifactId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedRange {
    pub held_by: HeldBy,
    pub file: PublishedFile,
    pub offset: u64,
    pub max_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRange {
    Because(ArtifactReadError),
    Shared(SharedRefusal),
}

fn shared(code: &str) -> SharedRefusal {
    SharedRefusal::from_code(code).unwrap_or_else(|| {
        tracing::warn!(
            code,
            "a file was not read for a reason artifact.read does not list"
        );
        SharedRefusal::Unavailable
    })
}

impl NoRange {
    pub fn told(code: &str) -> Self {
        Self::Because(match code {
            "conversation_not_found" => ArtifactReadError::ConversationNotFound,
            "conversation_deleted" => ArtifactReadError::ConversationDeleted,
            "capabilities_refused" => ArtifactReadError::CapabilitiesRefused,
            "attachment_not_found" => ArtifactReadError::AttachmentNotFound,
            "attachment_unavailable" => ArtifactReadError::AttachmentUnavailable,
            "artifact_not_found" => ArtifactReadError::ArtifactNotFound,
            "conversations_not_configured" => return Self::Shared(SharedRefusal::NotSupported),
            code => return Self::Shared(shared(code)),
        })
    }
}

#[async_trait]
pub trait HeldFiles: Send + Sync {
    async fn range(&self, caller: &Caller, asked: AskedRange) -> Result<Vec<u8>, NoRange>;
}

pub struct FilesArea {
    pub files: Arc<dyn HeldFiles>,
}

impl FilesArea {
    pub fn routes(self) -> Routes {
        Routes::new().on::<ArtifactRead, _>(&Arc::new(self))
    }
}

fn asked(params: &ArtifactReadParams) -> Option<AskedRange> {
    let held_by = match (&params.conversation_id, &params.artifact_id) {
        (Some(chat), None) => HeldBy::Chat(ConversationId::new(chat).ok()?),
        (None, Some(artifact)) => HeldBy::Artifact(ArtifactId::parse(artifact).ok()?),
        _ => return None,
    };
    let file = PublishedFile::new(
        Sha256Digest::parse(&params.digest).ok()?,
        MediaType::parse(&params.mime_type).ok()?,
        params.size,
    );
    Some(AskedRange {
        held_by,
        file: file.ok()?,
        offset: params.offset,
        max_bytes: usize::try_from(params.max_bytes).ok()?,
    })
}

#[async_trait]
impl Handle<ArtifactRead> for FilesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactReadParams,
    ) -> Result<ArtifactReadResult, Refused<ArtifactReadError>> {
        let asked = asked(&params).ok_or_else(malformed)?;
        match self.files.range(caller, asked).await {
            Ok(bytes) => Ok(ArtifactReadResult {
                offset: params.offset,
                data: STANDARD.encode(bytes),
            }),
            Err(NoRange::Because(error)) => Err(Refused::Because(error)),
            Err(NoRange::Shared(shared)) => Err(Refused::Shared(shared)),
        }
    }
}
