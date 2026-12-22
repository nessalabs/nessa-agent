use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use nessa_artifacts::application::{Artifact, ArtifactStore, ArtifactStoreError};
use nessa_auth::domain::{OrganizationId, Owner, PrincipalId};
use nessa_copies::application::{CopySource, OwnedArtifact, SourceArtifact, SourceVersion};
use nessa_copies::domain::SourceProblem;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

#[async_trait]
pub trait ChatTitles: Send + Sync {
    async fn title(&self, conversation: &str) -> Option<String>;
}

struct Bound {
    store: ArtifactStore,
    organization: OrganizationId,
    titles: Arc<dyn ChatTitles>,
}

#[derive(Default)]
pub struct StoredArtifacts {
    bound: OnceLock<Bound>,
}

impl StoredArtifacts {
    pub fn bind(
        &self,
        store: ArtifactStore,
        organization: OrganizationId,
        titles: Arc<dyn ChatTitles>,
    ) {
        let _ = self.bound.set(Bound {
            store,
            organization,
            titles,
        });
    }

    fn bound(&self) -> Result<&Bound, SourceProblem> {
        let bound = self.bound.get();
        bound.ok_or_else(|| SourceProblem::Unavailable("the artifact store is not open".into()))
    }
}

impl Bound {
    fn owner(&self, person: &str) -> Result<Owner, SourceProblem> {
        let person = PrincipalId::new(person)
            .map_err(|_| SourceProblem::Unavailable("not a person".into()))?;
        Ok(Owner::person(self.organization.clone(), person))
    }

    async fn of(&self, person: &str, artifact: &str) -> Result<Option<Artifact>, SourceProblem> {
        let owner = self.owner(person)?;
        let found = self.store.artifact(read_id(artifact)?).await;
        Ok(found.map_err(problem_of)?.filter(|one| one.owner == owner))
    }
}

fn read_id(artifact: &str) -> Result<ArtifactId, SourceProblem> {
    ArtifactId::read(artifact).ok_or(SourceProblem::Gone)
}

fn problem_of(error: ArtifactStoreError) -> SourceProblem {
    match error {
        ArtifactStoreError::NotFound => SourceProblem::Gone,
        error => SourceProblem::Unavailable(error.to_string()),
    }
}

#[async_trait]
impl CopySource for StoredArtifacts {
    async fn owned(
        &self,
        person: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OwnedArtifact>, SourceProblem> {
        let bound = self.bound()?;
        let owner = bound.owner(person)?;
        let after = after.map(read_id).transpose()?;
        let owned = bound.store.owned(owner, after, limit).await;
        Ok(owned
            .map_err(problem_of)?
            .into_iter()
            .map(|one| OwnedArtifact {
                artifact: one.id.to_string(),
                change: one.change,
            })
            .collect())
    }

    async fn change_of(&self, person: &str, artifact: &str) -> Result<Option<u64>, SourceProblem> {
        let found = self.bound()?.of(person, artifact).await?;
        Ok(found.map(|one| one.change))
    }

    async fn sees(&self, person: &str, artifact: &str) -> Result<bool, SourceProblem> {
        Ok(self.bound()?.of(person, artifact).await?.is_some())
    }

    async fn artifact(
        &self,
        person: &str,
        artifact: &str,
    ) -> Result<SourceArtifact, SourceProblem> {
        let bound = self.bound()?;
        let found = bound.of(person, artifact).await?;
        let found = found.ok_or(SourceProblem::Gone)?;
        let versions = bound.store.versions(found.id).await.map_err(problem_of)?;
        let conversation = found.made_in.as_ref().map(ToString::to_string);
        let chat_title = match &conversation {
            Some(conversation) => bound.titles.title(conversation).await,
            None => None,
        };
        Ok(SourceArtifact {
            change: found.change,
            conversation,
            chat_title,
            oldest_first: versions
                .into_iter()
                .map(|one| SourceVersion {
                    number: one.number,
                    name: found.name.as_str().to_owned(),
                    mime_type: one.file.media_type().as_str().to_owned(),
                    bytes: one.file.size(),
                    recorded_at_ms: one.recorded_at_ms,
                })
                .collect(),
            comments: None,
        })
    }

    async fn read(
        &self,
        artifact: &str,
        version: u32,
        offset: u64,
        most: usize,
    ) -> Result<Vec<u8>, SourceProblem> {
        let store = &self.bound()?.store;
        let read = store.read(read_id(artifact)?, version, offset, most).await;
        read.map(|(_, bytes)| bytes).map_err(problem_of)
    }
}
