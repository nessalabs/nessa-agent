use crate::nessa_cloud::copies::infrastructure::{ChatFacts, CopiedComments};
use async_trait::async_trait;
use nessa_auth_ports::application::people_admin::PersonAdmin;
use nessa_auth_ports::domain::OrganizationId;
use nessa_chat_artifacts::artifact_wire::{comments_told, people_in};
use nessa_chat_artifacts::ShownThread;
use nessa_conversation::application::ConversationService;
use nessa_copies::domain::SourceProblem;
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

pub(crate) async fn written(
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
    let threads = threads.into_iter();
    let shown = threads.map(|(thread, outdated)| ShownThread { thread, outdated });
    let next = next.map(|position| position.to_string());
    let file = comments_told(&artifact, change, shown.collect(), next, &names);
    serde_json::to_vec(&file).map_err(|error| SourceProblem::Unavailable(error.to_string()))
}
