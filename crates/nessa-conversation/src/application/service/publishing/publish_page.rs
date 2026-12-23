use std::sync::Arc;

use tokio::sync::watch;

use super::super::{ArtifactReach, ConversationService};
use crate::application::{
    app_reviews::{new_review_id, ReviewAnswerer, ReviewEnd, APP_REVIEW_DEADLINE},
    drive_tools::DIRECTORY_TOOL_SERVER,
    AgentPages, AgentPublish, AgentPublished, AgentToolSource, CommentReader, ConversationError,
    McpAppRef, NotPublished, ReadyToPublish,
};

impl ConversationService {
    pub fn bind_agent_pages(&self, pages: Arc<dyn AgentPages>) {
        let _ = self.inner.publishing.agent_pages.set(pages);
    }

    pub async fn publish_page(
        &self,
        source: AgentToolSource,
        publish: AgentPublish,
        call: &str,
        stop: watch::Receiver<bool>,
    ) -> Result<AgentPublished, String> {
        let pages = self
            .inner
            .publishing
            .agent_pages
            .get()
            .cloned()
            .ok_or("nessa_cloud_not_configured")?;
        let versions = self
            .artifact_versions(
                &ArtifactReach::Chat(source.source.clone(), CommentReader::AdmittedByGrant),
                &source.caller,
                &publish.artifact,
            )
            .await
            .map_err(|error| match error {
                ConversationError::ArtifactNotFound => "artifact_not_found",
                _ => "publish_unavailable",
            })?
            .versions;
        let version = match publish.version {
            Some(asked) => versions
                .iter()
                .any(|record| record.number == asked)
                .then_some(asked),
            None => versions.iter().map(|record| record.number).max(),
        }
        .ok_or("artifact_not_found")?;
        let ready = pages.prepare(&source.caller, publish, version).await?;
        let agent = format!("{}/{}", source.source, source.execution.as_str());
        pages.asked(&source.caller, &agent, &ready).await?;
        match self
            .ask_to_publish(&source, &ready, call, stop.clone())
            .await
        {
            Ok(approved) => {
                pages
                    .publish(&source.caller, &agent, &ready, &approved, stop)
                    .await
            }
            Err(why) => {
                pages
                    .not_published(&source.caller, &agent, &ready, &why)
                    .await;
                Err(match why {
                    NotPublished::Declined(_) => "declined",
                    NotPublished::Nobody => "no_answer",
                    NotPublished::TurnEnded(_) => "lease_ended",
                    NotPublished::NotShown => "too_many_questions",
                }
                .to_owned())
            }
        }
    }

    async fn ask_to_publish(
        &self,
        source: &AgentToolSource,
        ready: &ReadyToPublish,
        call: &str,
        mut stop: watch::Receiver<bool>,
    ) -> Result<ReviewAnswerer, NotPublished> {
        let live = self
            .live(&source.source)
            .await
            .ok_or(NotPublished::TurnEnded(None))?;
        let review = new_review_id();
        let waiting = live
            .app_reviews
            .open_publish(
                live.app_epoch,
                review.clone(),
                &McpAppRef {
                    execution_id: source.execution.as_str().to_owned(),
                    tool_id: call.to_owned(),
                    instance_id: DIRECTORY_TOOL_SERVER.to_owned(),
                },
                DIRECTORY_TOOL_SERVER,
                ready.shown.clone(),
            )
            .map_err(|_| NotPublished::NotShown)?;
        let ended = waiting.ended(APP_REVIEW_DEADLINE);
        tokio::pin!(ended);
        let answered = tokio::select! {
            end = &mut ended => Some(end),
            stopped = stop.wait_for(|stopped| *stopped) => {
                drop(stopped);
                None
            }
        };
        let end = match answered {
            Some(end) => end,
            None => {
                live.app_reviews.withdraw(&review);
                ended.await
            }
        };
        match end {
            ReviewEnd::Allowed(by) if !*stop.borrow() => Ok(by),
            ReviewEnd::Denied(by) => Err(NotPublished::Declined(by)),
            ReviewEnd::Expired => Err(NotPublished::Nobody),
            ReviewEnd::Allowed(by) | ReviewEnd::AllowedForApp(by) => {
                Err(NotPublished::TurnEnded(Some(by)))
            }
            ReviewEnd::Withdrawn { .. } => Err(NotPublished::TurnEnded(None)),
        }
    }
}
