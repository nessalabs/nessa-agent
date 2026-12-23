use crate::conversation::application::{ConversationService, ShownThread};
use crate::nessa_cloud::copies::infrastructure::{ChatFacts, CopiedComments};
use async_trait::async_trait;
use nessa_auth::application::people_admin::PersonAdmin;
use nessa_auth::domain::OrganizationId;
use nessa_conversation::artifact_wire::{people_in, thread_told};
use nessa_copies::domain::SourceProblem;
use nessa_protocol::product::generated::ArtifactCommentsResult;
use nessa_session_view::domain::ConversationId;
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct CopiedChats {
    pub conversations: ConversationService,
    pub people: Option<Arc<dyn PersonAdmin>>,
    pub organization: OrganizationId,
}

#[async_trait]
impl ChatFacts for CopiedChats {
    async fn title(&self, conversation: &ConversationId) -> Result<Option<String>, SourceProblem> {
        let title = self.conversations.saved_title(conversation).await;
        title.map_err(|error| SourceProblem::Unavailable(error.to_string()))
    }

    async fn comments_file(&self, comments: CopiedComments) -> Result<Vec<u8>, SourceProblem> {
        written(self.people.as_deref(), &self.organization, comments).await
    }
}

pub(super) async fn written(
    people: Option<&dyn PersonAdmin>,
    organization: &OrganizationId,
    comments: CopiedComments,
) -> Result<Vec<u8>, SourceProblem> {
    let CopiedComments {
        artifact,
        change,
        threads,
        next,
    } = comments;
    let authors = people_in(threads.iter().map(|(thread, _)| thread));
    let names = match people.filter(|_| !authors.is_empty()) {
        Some(people) => people.names(organization, &authors).await,
        None => Ok(BTreeMap::new()),
    };
    let names = names.map_err(|_| SourceProblem::Unavailable("names were not read".into()))?;
    let file = ArtifactCommentsResult {
        artifact_id: artifact.to_string(),
        comments: threads
            .into_iter()
            .map(|(thread, outdated)| {
                thread_told(ShownThread { thread, outdated }, &artifact, &names)
            })
            .collect(),
        next: next.map(|position| position.to_string()),
        change,
    };
    serde_json::to_vec(&file).map_err(|error| SourceProblem::Unavailable(error.to_string()))
}
