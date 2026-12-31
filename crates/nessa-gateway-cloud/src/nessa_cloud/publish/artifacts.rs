use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_chat_artifacts::ChatArtifacts;
use nessa_chat_ports::{ChatCaller, ChatPortError};
use nessa_publish::application::{ArtifactProblem, ArtifactVersion, ArtifactVersions, Caller};

pub struct ConversationArtifacts {
    artifacts: Arc<ChatArtifacts>,
}

impl ConversationArtifacts {
    pub fn new(artifacts: Arc<ChatArtifacts>) -> Self {
        Self { artifacts }
    }
}

fn unavailable<Error>(_: Error) -> ArtifactProblem {
    ArtifactProblem::Unavailable
}

fn problem(error: ChatPortError) -> ArtifactProblem {
    match error {
        ChatPortError::ArtifactNotFound
        | ChatPortError::NotFound
        | ChatPortError::Deleted
        | ChatPortError::Unauthorized => ArtifactProblem::NotFound,
        _ => ArtifactProblem::Unavailable,
    }
}

fn reader(caller: &Caller) -> Result<ChatCaller, ArtifactProblem> {
    Ok(ChatCaller {
        organization_id: OrganizationId::new(&caller.organization).map_err(unavailable)?,
        principal_id: PrincipalId::new(&caller.principal).map_err(unavailable)?,
        surface_id: caller.credential.clone(),
        action_id: "pages.publish".to_owned(),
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
            .artifacts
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
            .artifacts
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
