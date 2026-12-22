use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_publish::application::{ArtifactProblem, ArtifactVersion, ArtifactVersions, Caller};
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

use crate::conversation::application::{
    ConversationCaller, ConversationError, ConversationService,
};

pub struct ConversationArtifacts {
    conversations: Arc<ConversationService>,
}

impl ConversationArtifacts {
    pub fn new(conversations: Arc<ConversationService>) -> Self {
        Self { conversations }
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
        let (artifact, version, bytes) = self
            .conversations
            .readable_artifact_version(&reader(caller)?, artifact, version)
            .await
            .map_err(problem)?;
        Ok(ArtifactVersion {
            title: artifact.name.as_str().to_owned(),
            media_type: version.file.media_type().as_str().to_owned(),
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
            .readable_artifact(&reader(caller)?, artifact)
            .await
            .map_err(problem)
        {
            Ok(artifact) => Ok(Some(artifact.name.as_str().to_owned())),
            Err(ArtifactProblem::NotFound) => Ok(None),
            Err(problem) => Err(problem),
        }
    }
}
