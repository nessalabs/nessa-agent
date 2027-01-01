use super::super::{supervised, ConversationCaller, ConversationService};
use crate::application::metadata_target::load_conversation;
use crate::application::ConversationError;
use nessa_agent_domain::agent_execution::prompts::{LinkedFile, UserMessage};
use nessa_artifacts::application::ChatArtifacts;
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationSummary, ConversationTitle};
use nessa_session_view::view::{DecisionActor, Settlement};
use tokio::sync::OwnedMutexGuard;

impl ConversationService {
    pub(in crate::application) async fn summarize_message(
        &self,
        id: &ConversationId,
        message: &UserMessage,
        answered: Option<(&str, Settlement)>,
        settled_by_principal: Option<&str>,
        writes: Option<OwnedMutexGuard<()>>,
    ) -> Option<u64> {
        let at_ms = self.inner.clock.unix_milliseconds();
        let first_file = message
            .files()
            .first()
            .map(LinkedFile::name)
            .or_else(|| message.uploads().first().map(|file| file.name()));
        self.change_summary_with_settler(id, writes, settled_by_principal, |previous| {
            Some(
                ConversationSummary::after_message(previous, message.text_str(), first_file, at_ms)
                    .answering(
                        answered.map(|(ask, _)| ask),
                        message.text_str(),
                        answered
                            .map_or(Settlement::decided(DecisionActor::Chat), |(_, settler)| {
                                settler
                            }),
                        at_ms,
                    ),
            )
        })
        .await
    }

    pub(in crate::application::service) async fn summarize_reply(
        &self,
        id: &ConversationId,
        reply: &str,
    ) {
        let at_ms = self.inner.clock.unix_milliseconds();
        self.change_summary(id, None, |previous| {
            ConversationSummary::after_reply(previous, reply, at_ms)
        })
        .await;
    }

    pub(in crate::application) async fn summarize_post_over(
        &self,
        id: &ConversationId,
        said_at: u64,
        post: &str,
    ) {
        let at_ms = self.inner.clock.unix_milliseconds();
        self.change_summary(id, None, |previous| {
            previous
                .is_some_and(|summary| summary.updated_at_ms() == said_at)
                .then(|| ConversationSummary::after_reply(previous, post, at_ms))
                .flatten()
        })
        .await;
    }

    pub(in crate::application::service) async fn summarize_saved(
        &self,
        id: &ConversationId,
        name: &str,
    ) {
        let at_ms = self.inner.clock.unix_milliseconds();
        self.change_summary(id, None, |previous| {
            previous
                .is_none()
                .then(|| ConversationSummary::after_message(None, "", Some(name), at_ms))
        })
        .await;
    }

    pub(in crate::application::service) async fn change_summary(
        &self,
        id: &ConversationId,
        writes: Option<OwnedMutexGuard<()>>,
        change: impl FnOnce(Option<&ConversationSummary>) -> Option<ConversationSummary>,
    ) {
        self.change_summary_with_settler(id, writes, None, change)
            .await;
    }

    async fn change_summary_with_settler(
        &self,
        id: &ConversationId,
        writes: Option<OwnedMutexGuard<()>>,
        settled_by_principal: Option<&str>,
        change: impl FnOnce(Option<&ConversationSummary>) -> Option<ConversationSummary>,
    ) -> Option<u64> {
        let _writes = match writes {
            Some(writes) => writes,
            None => self.inner.records.summary_writes().lock(id).await,
        };
        match load_conversation(self.inner.metadata.as_ref(), id).await {
            Ok(Some(record)) if record.deletion().is_none() => {}
            Ok(_) => return None,
            Err(error) => {
                tracing::warn!(
                    conversation_id = %id,
                    %error,
                    "conversation record could not be read; its summary was left as it was"
                );
                return None;
            }
        }
        let previous = match self.inner.summaries.load(id).await {
            Ok(previous) => previous,
            Err(error) => {
                tracing::warn!(
                    conversation_id = %id,
                    %error,
                    "conversation summary could not be read; left as it was"
                );
                return None;
            }
        };
        let next = change(previous.as_ref())?;
        let at_ms = next.updated_at_ms();
        if let Err(error) = self.record_summary(id, next, settled_by_principal).await {
            tracing::warn!(
                conversation_id = %id,
                %error,
                "conversation summary could not be written; the list shows the last one"
            );
            return None;
        }
        Some(at_ms)
    }

    pub(in crate::application) async fn project_id_of(
        &self,
        id: &ConversationId,
    ) -> Result<String, ConversationError> {
        if let Some(channel) = self.channel_id_of(id).await? {
            return Ok(channel.as_str().to_owned());
        }
        Ok(self
            .inner
            .summaries
            .helper_project_for_conversation(id)
            .await?
            .map_or_else(
                || crate::domain::ChannelId::DEFAULT.to_owned(),
                |binding| binding.project_id,
            ))
    }

    pub(in crate::application::service) async fn record_summary(
        &self,
        id: &ConversationId,
        next: ConversationSummary,
        settled_by_principal: Option<&str>,
    ) -> Result<(), ConversationError> {
        let settled = next.settled().cloned();
        let derived_title = next.title().map(|t| t.as_str().to_owned());
        let project_id = self.project_id_of(id).await?;
        self.inner
            .summaries
            .record(id, next, &project_id, settled_by_principal)
            .await?;
        if let Some(title) = derived_title.as_deref() {
            self.sync_steers_chat_title(id, title).await;
        }
        if let Some(settled) = settled {
            self.decision_traces()
                .settled(&self.telemetry(), id, &settled);
            self.on_rule_question_settled(id, &project_id, &settled, settled_by_principal)
                .await;
            self.record_settled_ask_effects(id, &project_id, &settled)
                .await;
            self.after_ask_settled(id, &settled);
        }
        self.inner.live_changes.publish(id);
        Ok(())
    }

    pub async fn archive(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        archived: bool,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            caller.actor()?;
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            let _starts = if archived {
                let starts = service.inner.records.creation().lock(&id).await;
                service
                    .close_side_chats(&id, &caller, ChatArtifacts::Keep)
                    .await?;
                Some(starts)
            } else {
                None
            };
            let _writes = service.inner.records.summary_writes().lock(&id).await;
            let Some(previous) = service.inner.summaries.load(&id).await? else {
                return Ok(false);
            };
            if previous.archived() == archived {
                return Ok(false);
            }
            let project_id = service.project_id_of(&id).await?;
            service
                .inner
                .summaries
                .record(&id, previous.after_archiving(archived), &project_id, None)
                .await?;
            Ok(true)
        })
        .await
    }

    pub async fn rename(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        title: ConversationTitle,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            caller.actor()?;
            let _writes = service.inner.records.summary_writes().lock(&id).await;
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            let Some(previous) = service.inner.summaries.load(&id).await? else {
                return Ok(false);
            };
            if previous.title() == Some(&title) {
                return Ok(false);
            }
            let new_title = title.as_str().to_owned();
            let project_id = service.project_id_of(&id).await?;
            service
                .inner
                .summaries
                .record(&id, previous.after_renaming(title), &project_id, None)
                .await?;
            service.sync_steers_chat_title(&id, &new_title).await;
            service.inner.live_changes.publish(&id);
            Ok(true)
        })
        .await
    }
}
