use super::super::{to_its_end, ConversationCaller, ConversationService};
use super::views::ViewWriteError;
use crate::application::{AgentToolSource, ConversationError};
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_conversation_core::ConversationId;
use nessa_projection::bound_view;
use nessa_session_view::agent_view::{ClockState, TimerFacts, ViewClock};
use nessa_session_view::view::ConversationView;
use nessa_view_timers::application::{
    By, ChangeProblem, Kept, NewTimer, StoreProblem, TimerId, ViewTimers,
};
use nessa_view_timers::domain::{Control, Length, Standing, Timer};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::watch;

#[derive(Debug)]
pub enum TimerPressError {
    Changed,
    RequestReused,
    NotFound,
    Chat(ConversationError),
}

impl From<ChangeProblem> for TimerPressError {
    fn from(problem: ChangeProblem) -> Self {
        match problem {
            ChangeProblem::NotFound => Self::NotFound,
            ChangeProblem::Changed { .. } => Self::Changed,
            ChangeProblem::RequestReused => Self::RequestReused,
            ChangeProblem::Unavailable(why) => {
                tracing::warn!(why, "a timer was not changed");
                Self::Chat(ConversationError::Unavailable)
            }
        }
    }
}

fn timer_of(chat: &ConversationId, view: &str) -> TimerId {
    TimerId {
        chat: chat.to_string(),
        view: view.to_owned(),
    }
}

fn clock(timer: &Timer) -> ViewClock {
    let (state, ends_at_ms, left_ms) = match timer.standing() {
        Standing::Running { ends_at } => (ClockState::Running, Some(ends_at), None),
        Standing::Paused { left } => (ClockState::Paused, None, Some(left)),
        Standing::Cancelled { left, .. } => (ClockState::Cancelled, None, Some(left)),
        Standing::Finished { due, .. } => (ClockState::Finished, Some(due), None),
    };
    ViewClock {
        state,
        revision: timer.revision(),
        length_ms: timer.length().ms(),
        ends_at_ms,
        left_ms,
        open_until_ms: timer.undo_until().or(timer.ring_until()),
    }
}

fn unsaved(StoreProblem(why): StoreProblem) -> ViewWriteError {
    tracing::warn!(why, "a timer was not saved");
    ViewWriteError::NotSaved
}

const MOST_RINGS_OF_A_CHAT: usize = 16;

pub struct TimerRang {
    pub view: String,
    pub label: String,
    pub due_ms: u64,
}

impl ConversationService {
    pub fn view_timers(&self) -> Option<&Arc<ViewTimers>> {
        self.inner.sending.view_timers.as_ref()
    }

    pub fn timer_changes(&self) -> Option<watch::Receiver<u64>> {
        Some(self.view_timers()?.changes())
    }

    pub async fn timers_that_rang(&self) -> HashMap<String, Vec<TimerRang>> {
        let mut rang: HashMap<String, Vec<TimerRang>> = HashMap::new();
        let Some(timers) = self.view_timers() else {
            return rang;
        };
        let up = timers.rings_up().await.unwrap_or_else(|problem| {
            tracing::warn!(?problem, "timers that rang could not be read");
            Vec::new()
        });
        for kept in up {
            let Standing::Finished { due, .. } = kept.timer.standing() else {
                continue;
            };
            let of_chat = rang.entry(kept.id.chat).or_default();
            if of_chat.len() < MOST_RINGS_OF_A_CHAT {
                of_chat.push(TimerRang {
                    view: kept.id.view,
                    label: kept.label,
                    due_ms: due,
                });
            }
        }
        rang
    }

    pub(in crate::application::service) fn hear_view_timers(&self) {
        let Some(timers) = self.view_timers() else {
            return;
        };
        let live = self.inner.live_changes.clone();
        timers.when_a_chat_changes(std::sync::Arc::new(move |chat| {
            if let Ok(id) = ConversationId::new(chat) {
                live.publish(&id);
            }
        }));
    }

    pub(super) async fn start_view_timer(
        &self,
        source: &AgentToolSource,
        call: &str,
        view: &ViewId,
        facts: TimerFacts,
    ) -> Result<(), ViewWriteError> {
        let timers = self.view_timers().ok_or(ViewWriteError::Unavailable)?;
        let length = facts.seconds.checked_mul(1_000).and_then(Length::new);
        let new = NewTimer {
            id: timer_of(&source.source, &view.to_string()),
            label: facts.label,
            length: length.ok_or(ViewWriteError::Unavailable)?,
        };
        timers.start(new, by(source, call)).await.map_err(unsaved)?;
        Ok(())
    }

    pub(super) async fn drop_view_timer(&self, chat: &ConversationId, view: &ViewId) {
        let Some(timers) = self.view_timers() else {
            return;
        };
        let id = timer_of(chat, &view.to_string());
        if let Err(problem) = timers.take_away(&id).await {
            tracing::warn!(?problem, "a timer without its view was not taken away");
        }
    }

    pub(super) async fn cancel_view_timer(
        &self,
        source: &AgentToolSource,
        call: &str,
        view: &ViewId,
    ) -> Result<(), ViewWriteError> {
        let timers = self.view_timers().ok_or(ViewWriteError::Unavailable)?;
        let id = timer_of(&source.source, &view.to_string());
        match timers.cancel_now(&id, by(source, call)).await {
            Ok(_) => Ok(()),
            Err(ChangeProblem::NotFound) => Err(ViewWriteError::Unknown),
            Err(problem) => {
                tracing::warn!(?problem, "a timer was not cancelled");
                Err(ViewWriteError::NotSaved)
            }
        }
    }

    pub async fn press_view_timer(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        view: String,
        control: Control,
        seen: u32,
    ) -> Result<(), TimerPressError> {
        let service = self.clone();
        to_its_end(async move {
            let _admission = service
                .admit()
                .await
                .map_err(|error| TimerPressError::Chat(error.into()))?;
            service
                .admits_sender(&id, &caller)
                .await
                .map_err(TimerPressError::Chat)?;
            let timers = service.view_timers().ok_or(TimerPressError::NotFound)?;
            let by = By {
                who: caller.principal_id.as_str().to_owned(),
                request: caller.action_id.clone(),
            };
            timers
                .press(&timer_of(&id, &view), control, seen, by)
                .await?;
            Ok(())
        })
        .await
        .map_err(TimerPressError::Chat)?
    }

    pub(super) fn chat_goes_on(&self, chat: &ConversationId) {
        let Some(timers) = self.view_timers().cloned() else {
            return;
        };
        let chat = chat.to_string();
        self.spawn_task(async move {
            if let Err(problem) = timers.chat_went_on(&chat).await {
                tracing::warn!(?problem, "a chat's stopped timers stay open");
            }
        });
    }

    pub(in crate::application::service) async fn erase_view_timers(
        &self,
        chat: &ConversationId,
    ) -> Result<(), ConversationError> {
        let Some(timers) = self.view_timers() else {
            return Ok(());
        };
        timers
            .erase_chat(&chat.to_string())
            .await
            .map_err(|problem| {
                tracing::warn!(?problem, "a deleted chat's timers were not erased");
                ConversationError::Unavailable
            })
    }

    pub(in crate::application::service) async fn with_view_timers(
        &self,
        id: &ConversationId,
        mut view: ConversationView,
    ) -> ConversationView {
        let shown = view
            .messages
            .iter()
            .flat_map(|message| &message.views)
            .chain(&view.changed_views)
            .any(|view| view.content.timer.is_some());
        let Some(timers) = self.view_timers().filter(|_| shown) else {
            return view;
        };
        let kept = match timers.of_chat(&id.to_string()).await {
            Ok(kept) => kept,
            Err(problem) => {
                tracing::warn!(?problem, "a chat's timers could not be read");
                return view;
            }
        };
        let mut digest = Sha256::new();
        digest.update(view.revision.as_bytes());
        digest.update(b"view-timers");
        let messages = view.messages.iter_mut();
        let views = messages.flat_map(|message| message.views.iter_mut());
        for shown in views.chain(view.changed_views.iter_mut()) {
            let mine = |kept: &&Kept| kept.id.view == shown.view_id;
            if let Some(kept) = kept.iter().find(mine) {
                let clock = clock(&kept.timer);
                digest.update(shown.view_id.as_bytes());
                digest.update(clock.revision.to_be_bytes());
                digest.update([u8::from(clock.open_until_ms.is_some())]);
                shown.clock = Some(clock);
            }
        }
        view.revision = Sha256Digest::from_bytes(digest.finalize().into()).to_hex();
        bound_view(view)
    }
}

fn by(source: &AgentToolSource, call: &str) -> By {
    By {
        who: format!("agent {}", source.execution.as_str()),
        request: call.to_owned(),
    }
}
