use std::sync::Arc;

use async_trait::async_trait;
use nessa_attachments::{
    application::{HeldReadError, HeldReads},
    domain::{Attachment, MediaType},
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_publish::application::{ArtifactProblem, ArtifactVersion, ArtifactVersions, Caller};
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

use crate::conversation::application::{
    CommentReader, ConversationCaller, ConversationError, ConversationService,
};

pub struct ConversationArtifacts {
    conversations: Arc<ConversationService>,
    files: HeldReads,
}

impl ConversationArtifacts {
    pub fn new(conversations: Arc<ConversationService>, files: HeldReads) -> Self {
        Self {
            conversations,
            files,
        }
    }
}

fn unavailable<Error>(_: Error) -> ArtifactProblem {
    ArtifactProblem::Unavailable
}

fn problem(error: ConversationError) -> ArtifactProblem {
    match error {
        ConversationError::ArtifactNotFound
        | ConversationError::NotFound
        | ConversationError::Deleted => ArtifactProblem::NotFound,
        _ => ArtifactProblem::Unavailable,
    }
}

fn reader(caller: &Caller) -> Result<ConversationCaller, ArtifactProblem> {
    Ok(ConversationCaller {
        organization_id: OrganizationId::new(&caller.organization).map_err(unavailable)?,
        principal_id: PrincipalId::new(&caller.principal).map_err(unavailable)?,
        surface_id: caller.credential.clone(),
        action_id: "page.publish".to_owned(),
        person: None,
    })
}

#[async_trait]
impl ArtifactVersions for ConversationArtifacts {
    async fn version(
        &self,
        caller: &Caller,
        artifact: &str,
        version: u32,
    ) -> Result<ArtifactVersion, ArtifactProblem> {
        let artifact = ArtifactId::read(artifact).ok_or(ArtifactProblem::NotFound)?;
        let reader = reader(caller)?;
        let home = self
            .conversations
            .artifact_home(&reader, &artifact)
            .await
            .map_err(problem)?;
        let record = self
            .conversations
            .artifact_versions(
                &home.conversation,
                &reader,
                CommentReader::Checked,
                &artifact,
            )
            .await
            .map_err(problem)?
            .versions
            .into_iter()
            .find(|record| record.version == version)
            .ok_or(ArtifactProblem::NotFound)?;
        let media_type = record.file.media_type().as_str().to_owned();
        let stored = Attachment::new(
            *record.file.digest(),
            MediaType::parse(&media_type).map_err(unavailable)?,
            record.file.size(),
        )
        .map_err(unavailable)?;
        let mut bytes = Vec::new();
        while (bytes.len() as u64) < stored.size() {
            let part = self
                .files
                .read_admitted(
                    &reader.organization_id,
                    &home.conversation,
                    &stored,
                    bytes.len() as u64,
                    HeldReads::MAX_RANGE_BYTES,
                )
                .await
                .map_err(|error| match error {
                    HeldReadError::NotHeld
                    | HeldReadError::ConversationNotFound
                    | HeldReadError::ConversationDeleted => ArtifactProblem::NotFound,
                    _ => ArtifactProblem::Unavailable,
                })?;
            if part.as_bytes().is_empty() {
                return Err(ArtifactProblem::Unavailable);
            }
            bytes.extend_from_slice(part.as_bytes());
        }
        Ok(ArtifactVersion {
            title: record.name.as_str().to_owned(),
            media_type,
            bytes,
        })
    }

    async fn title(
        &self,
        caller: &Caller,
        artifact: &str,
    ) -> Result<Option<String>, ArtifactProblem> {
        let artifact = ArtifactId::read(artifact).ok_or(ArtifactProblem::NotFound)?;
        match self
            .conversations
            .artifact_home(&reader(caller)?, &artifact)
            .await
            .map_err(problem)
        {
            Ok(home) => Ok(Some(home.name)),
            Err(ArtifactProblem::NotFound) => Ok(None),
            Err(problem) => Err(problem),
        }
    }
}
