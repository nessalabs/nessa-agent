use super::super::supervised;
use super::super::ConversationCaller;
use super::super::ConversationService;
use crate::application::metadata_target::load_conversation;
use crate::application::ConversationError;
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::prompts::LinkedFile;
use nessa_agent_domain::agent_execution::prompts::UserMessage;
use nessa_agent_engine::agent_execution::agents::QueueReorder;
use nessa_conversation_core::ConversationId;
use nessa_projection::IntoView;
use nessa_session_view::domain::ConversationSummary;
use nessa_session_view::domain::ConversationTitle;
use nessa_session_view::view::ConversationReorderOutcome;
use nessa_session_view::view::DecisionActor;
use nessa_session_view::view::Settlement;
use tokio::sync::OwnedMutexGuard;

impl ConversationService {
    /// Record in the conversation's summary that `message` was accepted.
    pub(in crate::application::service) async fn summarize_message(
        &self,
        id: &ConversationId,
        message: &UserMessage,
        answered: Option<(&str, Settlement)>,
        settled_by_principal: Option<&str>,
        writes: Option<OwnedMutexGuard<()>>,
    ) {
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
        .await;
    }

    /// Record in the conversation's summary that the agent replied `reply`.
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

    /// Replace a conversation's summary with what `change` makes of it.
    ///
    /// A summary is what a list shows, not what the conversation is, so
    /// failing to read or write one is logged and the command goes on: the
    /// list may be stale, the conversation is not
    /// (`a_summary_that_cannot_be_written_does_not_fail_the_message`). One that
    /// cannot be read is left alone rather than overwritten with a summary that
    /// would lose its title.
    ///
    /// A deleted conversation's summary is never written. The question is
    /// asked under the summary lock a delete erases it under, so a reply
    /// settling after the delete cannot put the summary back
    /// (`a_late_reply_cannot_write_back_a_deleted_summary`).
    pub(in crate::application::service) async fn change_summary(
        &self,
        id: &ConversationId,
        writes: Option<OwnedMutexGuard<()>>,
        change: impl FnOnce(Option<&ConversationSummary>) -> Option<ConversationSummary>,
    ) {
        self.change_summary_with_settler(id, writes, None, change)
            .await;
    }

    pub(in crate::application::service) async fn change_summary_with_settler(
        &self,
        id: &ConversationId,
        writes: Option<OwnedMutexGuard<()>>,
        settled_by_principal: Option<&str>,
        change: impl FnOnce(Option<&ConversationSummary>) -> Option<ConversationSummary>,
    ) {
        let _writes = match writes {
            Some(writes) => writes,
            None => self.inner.records.summary_writes().lock(id).await,
        };
        match load_conversation(self.inner.metadata.as_ref(), id).await {
            Ok(Some(record)) if record.deletion().is_none() => {}
            Ok(_) => return,
            Err(error) => {
                tracing::warn!(
                    conversation_id = %id,
                    %error,
                    "conversation record could not be read; its summary was left as it was"
                );
                return;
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
                return;
            }
        };
        let Some(next) = change(previous.as_ref()) else {
            return;
        };
        if let Err(error) = self.record_summary(id, next, settled_by_principal).await {
            tracing::warn!(
                conversation_id = %id,
                %error,
                "conversation summary could not be written; the list shows the last one"
            );
        }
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
        let project_id = self.project_id_of(id).await?;
        self.inner
            .summaries
            .record(id, next, &project_id, settled_by_principal)
            .await?;
        if let Some(settled) = settled {
            self.inner
                .decision_traces
                .settled(&self.telemetry(), id, &settled);
            self.on_rule_question_settled(id, &project_id, &settled, settled_by_principal)
                .await;
            self.after_ask_settled(id, &settled);
        }
        // A view shows the summary's title.
        self.inner.live_changes.publish(id);
        Ok(())
    }

    /// Reorder the complete pending queue without changing message identities or priority.
    /// Dispatch/removal races return QueueChanged; failed writes may have applied the move.
    pub async fn reorder(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        executions: Vec<String>,
    ) -> Result<ConversationReorderOutcome, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            if executions.len() > 64 {
                return Err(ConversationError::InvalidInput);
            }
            let order = executions
                .into_iter()
                .map(|value| ExecutionId::new(value).map_err(|_| ConversationError::InvalidInput))
                .collect::<Result<Vec<_>, _>>()?;
            let actor = caller.actor()?;
            let live = service.resolve(&id, &caller).await?;
            let result = live.agent.reorder_queued(order, actor).await?;
            Ok(match result {
                QueueReorder::Applied => ConversationReorderOutcome::Applied,
                QueueReorder::Unchanged => ConversationReorderOutcome::Unchanged,
                QueueReorder::QueueChanged => ConversationReorderOutcome::QueueChanged,
                QueueReorder::PriorityConflict => ConversationReorderOutcome::PriorityConflict,
            })
        })
        .await
    }

    /// Archive the conversation, or unarchive it: whether `list` shows it by
    /// default. Nothing is stopped or removed. Returns whether this changed
    /// it; `false` when it already was in that state, including a repeat of
    /// the same request, and for a conversation nothing was said in, which is
    /// in neither list and is left so.
    ///
    /// Unlike the rest of the summary this is a person's decision and not a
    /// projection, so failing to read or write it fails the command with the
    /// store's typed error instead of being logged and passed over
    /// (`an_archive_that_cannot_be_written_fails_visibly`).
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
            // Access is decided under the summary lock, which a delete erases
            // the summary under: an archive either lands before that erasure
            // or finds the tombstone.
            let _writes = service.inner.records.summary_writes().lock(&id).await;
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            // Nothing said, nothing listed, nothing to archive: no summary is
            // made for it, so it stays out of both lists.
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

    /// Rename the conversation: what `list` and a read call it from now on.
    /// A later message does not rename it back
    /// ([`ConversationSummary::after_renaming`]). Returns whether this changed
    /// it; `false` when it already has that title, including a repeat of the
    /// same request, and for a conversation nothing was said in, which is
    /// listed nowhere and is left so, as [`Self::archive`] leaves it.
    ///
    /// A person's decision like archiving, so failing to read or write it
    /// fails the command with the store's typed error
    /// (`a_rename_that_cannot_be_written_fails_visibly`).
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
            // Under the summary lock, for the reason `archive` gives.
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
            let project_id = service.project_id_of(&id).await?;
            service
                .inner
                .summaries
                .record(&id, previous.after_renaming(title), &project_id, None)
                .await?;
            // The store's write wakes the list; a view shows the title too.
            service.inner.live_changes.publish(&id);
            Ok(true)
        })
        .await
    }
}
