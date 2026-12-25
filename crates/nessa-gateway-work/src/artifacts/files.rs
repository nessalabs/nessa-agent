use std::sync::Arc;

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, PublishedFile};
use nessa_contract_work::methods::{ArtifactsRead, ArtifactsReadError};
use nessa_contract_work::shapes::{ArtifactsReadParams, ArtifactsReadResult};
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
    Because(ArtifactsReadError),
    Shared(SharedRefusal),
}

fn shared(code: &str) -> SharedRefusal {
    SharedRefusal::from_code(code).unwrap_or_else(|| {
        tracing::warn!(
            code,
            "a file was not read for a reason artifacts.read does not list"
        );
        SharedRefusal::Unavailable
    })
}

impl NoRange {
    pub fn told(code: &str) -> Self {
        Self::Because(match code {
            "session_not_found" => ArtifactsReadError::SessionNotFound,
            "session_deleted" => ArtifactsReadError::SessionDeleted,
            "capabilities_refused" => ArtifactsReadError::CapabilitiesRefused,
            "attachment_not_found" => ArtifactsReadError::AttachmentNotFound,
            "attachment_unavailable" => ArtifactsReadError::AttachmentUnavailable,
            "artifact_not_found" => ArtifactsReadError::ArtifactNotFound,
            "not_supported" => return Self::Shared(SharedRefusal::NotSupported),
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
        Routes::new().on::<ArtifactsRead, _>(&Arc::new(self))
    }
}

fn asked(params: &ArtifactsReadParams) -> Option<AskedRange> {
    let held_by = match (&params.session_id, &params.artifact_id) {
        (Some(chat), None) => HeldBy::Chat(ConversationId::new(chat).ok()?),
        (None, Some(artifact)) => HeldBy::Artifact(ArtifactId::parse(artifact).ok()?),
        _ => return None,
    };
    let file = PublishedFile::new(
        Sha256Digest::parse(&params.digest).ok()?,
        MediaType::parse(&params.media_type).ok()?,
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
impl Handle<ArtifactsRead> for FilesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactsReadParams,
    ) -> Result<ArtifactsReadResult, Refused<ArtifactsReadError>> {
        let asked = asked(&params).ok_or_else(malformed)?;
        match self.files.range(caller, asked).await {
            Ok(bytes) => Ok(ArtifactsReadResult {
                offset: params.offset,
                data: STANDARD.encode(bytes),
            }),
            Err(NoRange::Because(error)) => Err(Refused::Because(error)),
            Err(NoRange::Shared(shared)) => Err(Refused::Shared(shared)),
        }
    }
}
