//! Auto-pick: an ask the agent allowed it on (`autoPick: allowed`, its
//! recommended choice easy to undo) that nobody answered within its owner's
//! wait is answered for them with that choice.
use super::super::{
    load_conversation, ConversationCaller, ConversationError, ConversationService, Reach,
    SubmissionMode, SubmittedMessage, Writer,
};
use crate::application::WaitingAutoPick;
use crate::timer::clock;
use nessa_session_view::view::AUTO_PICK_SURFACE;
use std::time::Duration;

/// The longest auto-pick sleeps before it looks again, even with nothing
/// due: a backstop, since every change that could bring a pick nearer wakes
/// it.
const MOST_BETWEEN_LOOKS: Duration = Duration::from_secs(15 * 60);
/// How long it waits after the waiting decisions could not be read.
const READ_RETRY: Duration = Duration::from_secs(5);
/// The first wait after a pick could not be sent, doubled each time it
/// fails again, up to [`LATEST_RETRY_MS`].
const FIRST_RETRY_MS: u64 = 30_000;
const LATEST_RETRY_MS: u64 = 60 * 60 * 1000;

/// The action id auto-pick sends ask `ask_id`'s answer under: what makes a
/// retry the same message.
pub(crate) fn auto_pick_action(ask_id: &str) -> String {
    format!("auto-pick-{ask_id}")
}

impl ConversationService {
    pub(in crate::application::service) fn wake_auto_pick(&self) {
        self.inner.reviewing.auto_pick_wakeup.notify_one();
    }

    /// Answer asks nobody answered in time, until the gateway retires.
    /// Started once by composition.
    pub async fn run_auto_picks(&self) {
        loop {
            if self.inner.retirement.get().is_some() {
                return;
            }
            // Registered before the look, so a change during it is not missed.
            let wakeup = self.inner.reviewing.auto_pick_wakeup.notified();
            let wait = self.pick_due().await.min(MOST_BETWEEN_LOOKS);
            tokio::select! {
                () = wakeup => {}
                () = clock::sleep(wait) => {}
                () = self.retired() => return,
            }
        }
    }

    /// One look: send each pick that is due, and say how long until the next
    /// one is.
    pub(crate) async fn pick_due(&self) -> Duration {
        let waiting = match self.inner.summaries.auto_picks_waiting().await {
            Ok(waiting) => waiting,
            Err(error) => {
                tracing::warn!(
                    ?error,
                    "the decisions waiting for auto-pick could not be read"
                );
                return READ_RETRY;
            }
        };
        let now = self.inner.clock.unix_milliseconds();
        // A failure kept for an ask that stopped waiting otherwise is let go.
        if let Ok(mut failures) = self.inner.reviewing.auto_pick_failures.lock() {
            failures.retain(|ask, _| waiting.iter().any(|each| &each.ask.ask_id == ask));
        }
        let mut next = MOST_BETWEEN_LOOKS;
        for mut waiting in waiting {
            if let Some(ended) =
                self.voice_lease_expired_end_ms(&waiting.organization, &waiting.owner)
            {
                let _ = self
                    .record_call_pause_ended(&waiting.organization, &waiting.owner, ended)
                    .await;
                waiting.ask.call_pause_ended_at_ms =
                    nessa_conversation_core::decision_voice_lease::effective_pause_end_ms(
                        waiting.ask.call_pause_ended_at_ms,
                        Some(ended),
                    );
            }
            let due = match self.waiting_due(&waiting).await {
                Ok(Some(due)) => due,
                Ok(None) => continue,
                Err(error) => {
                    tracing::warn!(
                        conversation = %waiting.conversation,
                        ?error,
                        "whether auto-pick may answer could not be decided"
                    );
                    next = next.min(READ_RETRY);
                    continue;
                }
            };
            let retry = self.auto_pick_retry_at(&waiting.ask.ask_id);
            let at = due.max(retry.unwrap_or(0));
            if at > now {
                next = next.min(Duration::from_millis(at - now));
                continue;
            }
            match self.auto_pick(&waiting).await {
                Ok(()) => self.auto_pick_settled(&waiting.ask.ask_id),
                Err(error) => {
                    let wait = self.auto_pick_failed(&waiting.ask.ask_id, now);
                    tracing::warn!(
                        conversation = %waiting.conversation,
                        ask = %waiting.ask.ask_id,
                        ?error,
                        retry_ms = wait,
                        "auto-pick could not send the recommended choice"
                    );
                    next = next.min(Duration::from_millis(wait));
                }
            }
        }
        next
    }

    async fn waiting_due(
        &self,
        waiting: &WaitingAutoPick,
    ) -> Result<Option<u64>, ConversationError> {
        let Some(record) =
            load_conversation(self.inner.metadata.as_ref(), &waiting.conversation).await?
        else {
            return Ok(None);
        };
        let person = ConversationCaller {
            organization_id: waiting.organization.clone(),
            principal_id: waiting.owner.clone(),
            surface_id: AUTO_PICK_SURFACE.to_owned(),
            action_id: auto_pick_action(&waiting.ask.ask_id),
            person: None,
        };
        self.auto_pick_due(&record, &waiting.ask, &person, false)
            .await
    }

    pub(crate) async fn auto_pick(
        &self,
        waiting: &WaitingAutoPick,
    ) -> Result<(), ConversationError> {
        let action = auto_pick_action(&waiting.ask.ask_id);
        let asked = ConversationCaller {
            organization_id: waiting.organization.clone(),
            principal_id: waiting.owner.clone(),
            surface_id: AUTO_PICK_SURFACE.to_owned(),
            action_id: action.clone(),
            person: None,
        };
        // The answer is sent as the person it was asked of would send it:
        // their standing decides what the chat opens as and how the turn is
        // saved, as for their own send. Nothing standing, nothing is picked;
        // the settle pass withdraws a question its person lost.
        let Ok(standing) = self
            .command_standing(
                &waiting.conversation,
                &asked,
                super::super::sharing::shared_use::SharedUse::Drive,
                crate::application::RequestShape::default(),
            )
            .await
        else {
            return Ok(());
        };
        let settings = self
            .auto_pick_settings(
                &waiting.organization,
                &waiting.owner,
                &self.project_id_of(&waiting.conversation).await?,
            )
            .await?;
        let text = waiting
            .ask
            .auto_pick_text(settings.auto_pick_after_seconds)
            .ok_or(ConversationError::InvalidInput)?;
        let (caller, initiation) = standing.opened(asked);
        let sent = self
            .submit_as(
                waiting.conversation.clone(),
                caller,
                action,
                SubmittedMessage {
                    text,
                    expected_ask_id: Some(waiting.ask.ask_id.clone()),
                    ..Default::default()
                },
                SubmissionMode::Queue,
                Writer::Person(initiation, true),
            )
            .await;
        match sent {
            Ok(_) => Ok(()),
            Err(failure) if failure.is_ask_changed() => {
                self.repair_decision(&waiting.conversation, Some(&waiting.ask.ask_id))
                    .await
            }
            Err(failure) if failure.reach() != Reach::NotTaken => {
                tracing::warn!(
                    ?failure,
                    "auto-pick may have reached the agent; its answer stands"
                );
                Ok(())
            }
            Err(failure) => Err(failure.into_error()),
        }
    }

    fn auto_pick_retry_at(&self, ask_id: &str) -> Option<u64> {
        self.inner
            .reviewing
            .auto_pick_failures
            .lock()
            .ok()?
            .get(ask_id)
            .map(|(at, _)| *at)
    }

    /// Note a failed pick and return how long until it is tried again.
    fn auto_pick_failed(&self, ask_id: &str, now: u64) -> u64 {
        let Ok(mut failures) = self.inner.reviewing.auto_pick_failures.lock() else {
            return FIRST_RETRY_MS;
        };
        let tries = failures.get(ask_id).map_or(0, |(_, tries)| *tries);
        let wait = FIRST_RETRY_MS
            .saturating_mul(1 << tries.min(16))
            .min(LATEST_RETRY_MS);
        failures.insert(ask_id.to_owned(), (now.saturating_add(wait), tries + 1));
        wait
    }

    fn auto_pick_settled(&self, ask_id: &str) {
        if let Ok(mut failures) = self.inner.reviewing.auto_pick_failures.lock() {
            failures.remove(ask_id);
        }
    }
}
