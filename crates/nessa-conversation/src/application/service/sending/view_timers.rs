use super::super::{to_its_end, ConversationCaller, ConversationService};
use super::views::ViewWriteError;
use crate::application::{AgentToolSource, ConversationError};
use crate::domain::ConversationDeletion;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::prompts::{MessageSender, UserMessage, ViewId};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_contract_sessions::shapes::SessionRing;
use nessa_conversation_core::ConversationId;
use nessa_projection::bound_view;
use nessa_session_view::agent_view::{
    ClockState, ConversationAgentView, TimerClock, TimerFacts, ViewClock, MAX_TIMER_CLOCKS,
    MAX_TIMER_SECONDS,
};
use nessa_session_view::view::{ConversationEarlier, ConversationMessage, ConversationView};
use nessa_view_timers::application::{
    By, ChangeProblem, NewTimer, StoreProblem, TimerId, ViewTimers,
};
use nessa_view_timers::domain::{Control, Length, Standing, Timer};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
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

const _: () = assert!(
    Length::LEAST_MS == 1_000 && Length::MOST_MS == MAX_TIMER_SECONDS * 1_000,
    "a timer an agent may ask for is one that can be kept"
);

impl ConversationService {
    pub fn view_timers(&self) -> Option<&Arc<ViewTimers>> {
        self.inner.sending.cards.timers.as_ref()
    }

    pub fn timer_changes(&self) -> Option<watch::Receiver<u64>> {
        Some(self.view_timers()?.changes())
    }

    pub async fn timers_that_rang(&self) -> HashMap<String, Vec<SessionRing>> {
        let mut rang: HashMap<String, Vec<SessionRing>> = HashMap::new();
        let Some(timers) = self.view_timers() else {
            return rang;
        };
        for kept in timers.rings_up().await {
            let Standing::Finished { due, .. } = kept.timer.standing() else {
                continue;
            };
            let of_chat = rang.entry(kept.id.chat).or_default();
            if of_chat.len() < MOST_RINGS_OF_A_CHAT {
                of_chat.push(SessionRing {
                    view_id: kept.id.view,
                    label: kept.label,
                    due_at_ms: due,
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
                who: caller.answerer().as_str().to_owned(),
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

    pub(super) fn said_at(&self) -> Option<u64> {
        Some(self.view_timers()?.now())
    }

    pub(super) fn chat_goes_on(&self, chat: &ConversationId, said_at: Option<u64>, by: By) {
        let (Some(timers), Some(said_at)) = (self.view_timers().cloned(), said_at) else {
            return;
        };
        let chat = chat.to_string();
        self.spawn_task(async move {
            if let Err(problem) = timers.chat_went_on(&chat, said_at, by).await {
                tracing::warn!(?problem, "a chat's stopped timers stay open");
            }
        });
    }

    pub(in crate::application::service) async fn erase_view_timers(
        &self,
        chat: &ConversationId,
        deletion: &ConversationDeletion,
    ) -> Result<(), ConversationError> {
        let Some(timers) = self.view_timers() else {
            return Ok(());
        };
        let by = By {
            who: deletion.initiator().as_str().to_owned(),
            request: deletion.request().to_owned(),
        };
        timers
            .erase_chat(&chat.to_string(), by)
            .await
            .map_err(|problem| {
                tracing::warn!(?problem, "a deleted chat's timers were not erased");
                ConversationError::Unavailable
            })
    }

    async fn timer_clocks(&self, id: &ConversationId) -> Vec<TimerClock> {
        let Some(timers) = self.view_timers() else {
            return Vec::new();
        };
        let kept = timers.of_chat(&id.to_string()).await;
        kept.unwrap_or_else(|problem| {
            tracing::warn!(?problem, "a chat's timers could not be read");
            Vec::new()
        })
        .into_iter()
        .map(|kept| TimerClock {
            clock: clock(&kept.timer),
            view_id: kept.id.view,
        })
        .collect()
    }

    pub(in crate::application::service) async fn with_view_timers(
        &self,
        id: &ConversationId,
        mut view: ConversationView,
    ) -> ConversationView {
        if !view.earlier && !shows_timer(&view.messages) {
            return view;
        }
        let mut clocks = self.timer_clocks(id).await;
        if clocks.is_empty() {
            return view;
        }
        let messages = view.messages.iter_mut();
        let views = messages.flat_map(|message| message.views.iter_mut());
        set_clocks(&clocks, views.chain(view.changed_views.iter_mut()));
        let mut digest = Sha256::new();
        for TimerClock { view_id, clock } in &clocks {
            digest.update(view_id.as_bytes());
            digest.update(clock.revision.to_be_bytes());
            digest.update([u8::from(clock.open_until_ms.is_some())]);
        }
        digest.update(view.revision.as_bytes());
        digest.update(b"view-timers");
        view.revision = Sha256Digest::from_bytes(digest.finalize().into()).to_hex();
        clocks.truncate(MAX_TIMER_CLOCKS);
        view.timer_clocks = clocks;
        let mut view = bound_view(view);
        let listed: HashSet<&str> = view
            .messages
            .iter()
            .flat_map(|message| &message.views)
            .map(|view| view.view_id.as_str())
            .collect();
        view.timer_clocks
            .retain(|timer| !listed.contains(timer.view_id.as_str()));
        view
    }

    pub(in crate::application::service) async fn with_earlier_timers(
        &self,
        id: &ConversationId,
        mut page: ConversationEarlier,
    ) -> ConversationEarlier {
        if !shows_timer(&page.messages) {
            return page;
        }
        let clocks = self.timer_clocks(id).await;
        let messages = page.messages.iter_mut();
        set_clocks(
            &clocks,
            messages.flat_map(|message| message.views.iter_mut()),
        );
        page
    }
}

fn shows_timer(messages: &[ConversationMessage]) -> bool {
    let mut views = messages.iter().flat_map(|message| &message.views);
    views.any(|view| view.content.timer.is_some())
}

fn set_clocks<'a>(
    clocks: &[TimerClock],
    views: impl Iterator<Item = &'a mut ConversationAgentView>,
) {
    let of: HashMap<&str, &ViewClock> = clocks
        .iter()
        .map(|timer| (timer.view_id.as_str(), &timer.clock))
        .collect();
    for shown in views.filter(|view| view.content.timer.is_some()) {
        shown.clock = of.get(shown.view_id.as_str()).map(|clock| **clock);
    }
}

pub(super) fn said_by(
    message: &UserMessage,
    person: Option<&str>,
    caller: &ConversationCaller,
) -> By {
    let who = match (message.sender(), person) {
        (MessageSender::Agent(source), _) => agent(source.execution()),
        (MessageSender::Plugin(plugin), _) => format!("plugin {}", plugin.as_str()),
        (_, person) => person.unwrap_or("nessa").to_owned(),
    };
    By {
        who,
        request: caller.action_id.clone(),
    }
}

fn agent(execution: &ExecutionId) -> String {
    format!("agent {}", execution.as_str())
}

fn by(source: &AgentToolSource, call: &str) -> By {
    By {
        who: agent(&source.execution),
        request: call.to_owned(),
    }
}
