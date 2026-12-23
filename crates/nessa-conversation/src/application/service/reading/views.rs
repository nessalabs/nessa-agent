use super::super::agent_question_entries;
use super::super::agent_review_entries;
use super::super::lifecycle_view;
use super::super::records::SelectionHeld;
use super::super::ConversationCaller;
use super::super::ConversationService;
use super::super::LiveConversation;
use super::super::ReadOpening;
use super::super::Slot;
use crate::application::metadata_target::load_conversation;
use crate::application::ConversationError;
use crate::domain::Conversation;
use futures_util::FutureExt;
use nessa_agent_engine::agent_execution::agents::Agent;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_conversation_core::ConversationId;
use nessa_projection::bound_view;
use nessa_projection::earlier_turns;
use nessa_projection::CommittedCursor;
use nessa_projection::IntoView;
use nessa_session_view::domain::ConversationSummary;
use nessa_session_view::view::ConversationBound;
use nessa_session_view::view::ConversationCapabilities;
use nessa_session_view::view::ConversationEarlier;
use nessa_session_view::view::ConversationSelectionView;
use nessa_session_view::view::ConversationView;
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tokio::sync::watch;

impl ConversationService {
    /// Read a bounded current replacement projection; never replay provider input to reconstruct it.
    pub async fn read(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<ConversationView, ConversationError> {
        self.read_at(id, caller, ReadOpening::Open)
            .await
            .map(|(view, _)| view)
    }

    /// Capture the current locally owned execution after target admission.
    /// Opens no provider and does not infer activity from a bounded display view.
    pub async fn active_execution(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<Option<String>, ConversationError> {
        let _admission = self.admit().await?;
        let live = self.live_now(&id, &caller).await?;
        // Waiting for an already opening slot must not retain old target authority.
        self.check_view_access(&id, &caller).await?;
        Ok(live
            .and_then(|live| live.agent.active_execution_id())
            .map(|execution| execution.as_str().to_owned()))
    }

    /// Wakes an open view when a peer commits new facts for that conversation.
    pub fn retained_transcript_publisher(&self) -> Arc<dyn Fn(&ConversationId) + Send + Sync> {
        let changes = self.inner.live_changes.clone();
        Arc::new(move |id| changes.publish(id))
    }

    /// Follow `id`'s live facts: subscribe before [`Self::read_at`], and a
    /// change during or after that read is not missed.
    pub fn live_changes(&self, id: &ConversationId) -> tokio::sync::watch::Receiver<u64> {
        self.inner.live_changes.subscribe(id)
    }

    /// [`Self::read`], with where in the committed history the view was
    /// folded through: the projection's accepted position, so the cursor
    /// never runs ahead of, or behind, what the view shows. `opening` says
    /// whether a conversation with no agent live is opened to be read
    /// ([`ReadOpening`]).
    pub async fn read_at(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        opening: ReadOpening,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let opening = match self.inner.environment.sandboxes() {
            Some(_) => ReadOpening::LiveOnly,
            None => opening,
        };
        let setup = self.inner.setup.get().cloned();
        let read = self
            .read_at_without_setup(id.clone(), caller.clone(), opening)
            .await;
        let (mut view, cursor) = match (opening, read) {
            (ReadOpening::Open, Err(ConversationError::NotFound)) => {
                self.read_at_without_setup(id.clone(), caller, ReadOpening::LiveOnly)
                    .await?
            }
            (_, read) => read?,
        };
        // Read after the rest: a step that began during the read is shown,
        // and its change wakes the reader for the next one anyway.
        if let Some(steps) = setup {
            view.setup = steps.view(&id);
        }
        Ok((view, cursor))
    }

    pub(in crate::application::service) async fn read_at_without_setup(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        opening: ReadOpening,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let _admission = self.admit().await?;
        // An explicit Open can recover a stopped owner; a follower may only
        // publish a readable owner. The same ordering applies to both controls.
        let ready = if matches!(opening, ReadOpening::Open) {
            self.inner.records.mode_changes().try_lock(&id)
        } else {
            None
        };
        let _selection = if let Some(guard) = ready {
            guard
        } else {
            if let Some(read) = self.pending_change_view(&id, &caller).await? {
                return Ok(read);
            }
            // While its cloud machine is made ready, which can take a minute
            // or more, a follower is not held until the agent opens, nor
            // behind the send waiting on it (which holds this lock): it reads
            // the history and how far the setup got, and the agent's own
            // view once the opening ends (`SetupSteps` wakes it each step).
            // Asked again on each change while it waits, since the first
            // step can come after the send took the lock.
            let steps = self
                .inner
                .setup
                .get()
                .filter(|_| matches!(opening, ReadOpening::LiveOnly));
            let mut changes = self.inner.live_changes.subscribe(&id);
            let mode_changes = self.inner.records.mode_changes();
            let locked = mode_changes.lock(&id);
            tokio::pin!(locked);
            loop {
                let Some(steps) = steps else {
                    break (&mut locked).await;
                };
                if steps.running(&id) && !self.opened(&id).await {
                    return self.read_unopened(&id, &caller).await;
                }
                tokio::select! {
                    guard = &mut locked => break guard,
                    changed = changes.changed() => {
                        if changed.is_err() {
                            break (&mut locked).await;
                        }
                    }
                }
            }
        };
        match opening {
            ReadOpening::Open => {
                let recovered = match self
                    .recover_model_change(SelectionHeld::of_guard(&_selection), &id, &caller)
                    .await
                {
                    Ok(()) => {
                        if let Some(pending) = self.inner.metadata.pending_agent_switch(&id).await?
                        {
                            self.carry_switch(
                                SelectionHeld::of_guard(&_selection),
                                &caller,
                                &pending,
                            )
                            .await?;
                        }
                        self.recover_mode_change(&id, &caller).await
                    }
                    Err(error) => Err(error),
                };
                if let Err(error) = recovered {
                    tracing::warn!(conversation_id = %id, %error, "a pending selection change could not be settled on opening; the view shows it pending");
                    // Read again after recovery: cleanup may have ended or
                    // replaced the owner a preceding view would have captured.
                    if let Some(read) = self.pending_change_view(&id, &caller).await? {
                        return Ok(read);
                    }
                    return Err(error);
                }
            }
            ReadOpening::LiveOnly => {
                if let Some(read) = self.pending_change_view(&id, &caller).await? {
                    return Ok(read);
                }
            }
        }
        let live = match opening {
            ReadOpening::Open => match self.resolve(&id, &caller).await {
                Ok(live) => live,
                Err(error) if error.refuses_selection_here() => {
                    return self.read_unopened(&id, &caller).await;
                }
                Err(error) => return Err(error),
            },
            ReadOpening::LiveOnly => match self.live_now(&id, &caller).await? {
                Some(live) => live,
                None => return self.read_unopened(&id, &caller).await,
            },
        };
        let (committed, order) = self.committed_with_order(&id).await?;
        let active = live.agent.active_execution_id();
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let model_effect = self
            .confirmed_model_effect(&record, committed.snapshot())
            .await?;
        let mut projection = live.projection.lock().await;
        if projection.replace_committed(&committed, &order, active.as_ref()) {
            projection.transcript_state(committed.state().into_view());
        }
        let operation_capabilities = live.agent.operation_capabilities();
        // The last known answer stands while the agent is being restored, so the
        // view never says no to what a send at the same moment would admit.
        let image_input = self
            .takes_images(&live.agent, live.opened_agent, operation_capabilities)
            .unwrap_or(projection.view().capabilities.image_input);
        projection.capabilities(ConversationCapabilities {
            queue: true,
            steer: true,
            resume: operation_capabilities.session_resume(),
            permissions: live.agent.capabilities().features().tool_use(),
            image_input,
            agent_features: operation_capabilities.into_view(),
        });
        projection.lifecycle(lifecycle_view(&live.agent));
        if let Some(effect) = model_effect {
            projection.model_selection(
                record.model().as_str().into(),
                record.approval_mode(),
                effect,
            );
        }
        let mut view = projection.read();
        let cursor = projection.committed_cursor();
        drop(projection);
        view.title = self.title(&id).await;
        view.sandbox = self.sandbox_view(&id);
        self.show_artifacts(&id, &mut view).await;
        // Every review waiting is listed from its live owner, never from
        // history: an answer by a person or a remembered choice leaves no
        // event there, so only the owner knows it is settled.
        let view = super::super::tools::app_calls::with_reviews(
            view,
            agent_review_entries(&live.agent, committed.snapshot()),
            live.app_reviews.entries(),
            agent_question_entries(&live.agent, committed.snapshot(), &|initiator| {
                self.ask_is_for(&record, initiator, &caller)
            }),
        );
        self.check_view_access(&id, &caller).await?;
        let slot = self
            .readable_slot(&id)
            .await?
            .ok_or(ConversationError::Agent(AgentError::Closed))?;
        let same_owner = slot
            .value
            .get()
            .and_then(|value| value.as_ref().ok())
            .is_some_and(|known| Arc::ptr_eq(known, &live));
        if !same_owner {
            return Err(ConversationError::Agent(AgentError::Closed));
        }
        let view = self.with_background_tasks(&id, view).await?;
        self.check_view_access(&id, &caller).await?;
        Ok((view, cursor))
    }

    pub(in crate::application::service) async fn opened(&self, id: &ConversationId) -> bool {
        self.inner
            .conversations
            .lock()
            .await
            .get(id)
            .is_none_or(|slot| slot.value.get().is_some())
    }

    /// The agent of `id` if one is live or opening (waited for), after the
    /// caller's access is checked; `None` when nothing has it open, or its
    /// opening failed. Opens nothing. A failed opening is not the follower's
    /// to report: it reads the committed history, and `conversation.read` or
    /// a send says why the agent did not open (row S28).
    pub(in crate::application::service) async fn live_now(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<Arc<LiveConversation>>, ConversationError> {
        self.check_view_access(id, caller).await?;
        let slot = self.readable_slot(id).await?;
        match slot {
            // `wait_for_slot` fails only with the slot's own opening failure.
            Some(slot) => Ok(self.wait_for_slot(id, slot).await.ok()),
            None => Ok(None),
        }
    }

    /// The existing slot owns both submission admission and current publication.
    /// A retained stop cannot produce a clean replacement from its old projection
    /// (`retained_stopping_publication_refuses_current_reads_until_confirmed_cleanup`).
    pub(in crate::application::service) async fn readable_slot(
        &self,
        id: &ConversationId,
    ) -> Result<Option<Arc<Slot>>, ConversationError> {
        let slot = self.inner.conversations.lock().await.get(id).cloned();
        if slot
            .as_ref()
            .is_some_and(|slot| slot.stopping.load(Ordering::SeqCst))
        {
            return Err(ConversationError::Agent(AgentError::Closed));
        }
        Ok(slot)
    }

    pub async fn read_granted_view(
        &self,
        admission: &crate::application::GrantedConversationRead,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let _admission = self.admit().await?;
        let record = admission.conversation();
        let (mut view, cursor) = self.project_unopened(record).await?;
        view.title = self.title(record.id()).await;
        Ok((bound_view(view), cursor))
    }

    /// A conversation nothing has open, as its committed records fold with
    /// no agent: read-only, lifecycle absent, nothing awaiting an answer.
    pub(in crate::application) async fn read_unopened(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_reader(&record, caller)?;
        let read = self.project_unopened(&record).await?;
        let (mut view, cursor) = self.read_only(read, &record, id, caller).await?;
        view.capabilities.image_input = match (self.inner.attachments.as_ref(), record.agent()) {
            (Some(attachments), Some(agent)) => {
                attachments.offers_images(agent, record.model().as_str())
            }
            _ => false,
        };
        Ok((view, cursor))
    }

    pub(in crate::application::service) async fn project_unopened(
        &self,
        record: &Conversation,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let id = record.id();
        // A view does not start an agent, but a deferred restored conversation
        // still has to be fetched before its history is read. A tombstone
        // already on the record is left alone: importing after a finished
        // delete would keep history nothing erases again.
        self.prepare_restored_history(id).await?;
        let (committed, order) = self.committed_with_order(id).await?;
        let mut projection = self.detached(id, &committed, &order);
        projection.selection(ConversationSelectionView {
            agent: record.agent().ok_or(ConversationError::AgentUnsupported)?,
            model: record.model().as_str().into(),
            approval_mode: record.approval_mode(),
        });
        if let Some(effect) = self
            .confirmed_model_effect(record, committed.snapshot())
            .await?
        {
            projection.model_selection(
                record.model().as_str().into(),
                record.approval_mode(),
                effect,
            );
        }
        let mut view = projection.read();
        self.show_artifacts(id, &mut view).await;
        Ok((view, projection.committed_cursor()))
    }

    /// What came before `before` in `id`'s committed history — after
    /// `after`, when given — for a reader scrolling back past what its view
    /// lists (`earlier_turns`). Reads only what is saved: nothing is opened.
    /// A point that names no turn of the history, or no place in its turn, is
    /// refused as invalid input: the reader's view is from another history.
    pub async fn read_earlier(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        before: &ConversationBound,
        after: Option<&ConversationBound>,
    ) -> Result<ConversationEarlier, ConversationError> {
        let _admission = self.admit().await?;
        self.check_view_access(id, caller).await?;
        // Whatever has it open now, without waiting on one opening or
        // stopping: a page of history needs neither.
        let running = self
            .inner
            .conversations
            .lock()
            .await
            .get(id)
            .and_then(|slot| {
                slot.value
                    .get()
                    .and_then(|value| value.as_ref().ok().cloned())
            })
            .and_then(|live| live.agent.active_execution_id());
        let (committed, order) = self.committed_with_order(id).await?;
        // Turns this gateway runs or holds queued are not ones a restart
        // left unresolved.
        let live: HashSet<String> = order
            .iter()
            .chain(running.as_ref())
            .map(|execution| execution.as_str().to_owned())
            .collect();
        let page = committed
            .snapshot()
            .and_then(|snapshot| {
                earlier_turns(
                    &id.to_string(),
                    snapshot,
                    self.inner.tool_uis.clone(),
                    before,
                    after,
                    &live,
                )
            })
            .ok_or(ConversationError::InvalidInput)?;
        self.check_view_access(id, caller).await?;
        Ok(page)
    }

    /// A view nothing can act on through: the selection from the record,
    /// every capability off, nothing awaiting an answer, bounded.
    pub(in crate::application::service) async fn read_only(
        &self,
        (mut view, cursor): (ConversationView, Option<CommittedCursor>),
        record: &Conversation,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        view.selection = Some(ConversationSelectionView {
            agent: record.agent().ok_or(ConversationError::AgentUnsupported)?,
            model: record.model().as_str().into(),
            approval_mode: record.approval_mode(),
        });
        view.capabilities.queue = false;
        view.capabilities.steer = false;
        view.capabilities.resume = false;
        view.capabilities.permissions = false;
        view.capabilities.image_input = false;
        view.permissions.clear();
        view.questions.clear();
        view.title = self.title(id).await;
        view.sandbox = self.sandbox_view(id);
        self.check_view_access(id, caller).await?;
        let view = self.with_background_tasks(id, bound_view(view)).await?;
        self.check_view_access(id, caller).await?;
        Ok((view, cursor))
    }

    /// The title a list shows for the conversation, which a read shows too:
    /// one rule, the summary's, whichever of the two is drawing it
    /// (`a_read_carries_the_title_the_list_shows`). A summary that cannot be
    /// read is logged and the view goes without a title.
    pub async fn title(&self, id: &ConversationId) -> Option<String> {
        self.saved_title(id).await.unwrap_or_else(|error| {
            tracing::warn!(
                conversation_id = %id,
                %error,
                "conversation summary could not be read; the view has no title"
            );
            None
        })
    }

    pub async fn saved_title(
        &self,
        id: &ConversationId,
    ) -> Result<Option<String>, ConversationError> {
        let summary = self.inner.summaries.load(id).await?;
        Ok(summary
            .as_ref()
            .and_then(ConversationSummary::title)
            .map(|title| title.as_str().to_owned()))
    }
}
