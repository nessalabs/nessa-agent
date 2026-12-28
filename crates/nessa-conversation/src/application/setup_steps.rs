use super::LiveChanges;
use nessa_auth_ports::application::ports::Clock;
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::{ConversationSetup, ConversationSetupState, ConversationSetupStep};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, OnceLock, PoisonError},
};

const MAX_CONVERSATIONS: usize = 1024;
const MAX_STEPS: usize = 8;
const DISPLAYED_OPENINGS: usize = 2;
const ABANDONED_AFTER_MS: u64 = 15 * 60 * 1000;

const UNCLAIMED_FOR_MS: u64 = 60 * 1000;

pub use nessa_session_view::view::ConversationSetupStepKind as SetupStep;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetupOpening(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupEnd {
    Ready,
    Failed,
}

#[derive(Clone, Debug)]
struct Step {
    step: SetupStep,
    started_at_ms: u64,
    ended_at_ms: Option<u64>,
}

#[derive(Clone, Debug, Default)]
struct Opening {
    generation: u64,
    execution: Option<String>,
    for_creation: bool,
    steps: Vec<Step>,
    end: Option<SetupEnd>,
}

impl Opening {
    fn view(&self) -> ConversationSetup {
        ConversationSetup {
            state: match self.end {
                None => ConversationSetupState::Running,
                Some(SetupEnd::Ready) => ConversationSetupState::Ready,
                Some(SetupEnd::Failed) => ConversationSetupState::Failed,
            },
            execution_id: self.execution.clone(),
            steps: self
                .steps
                .iter()
                .map(|step| ConversationSetupStep {
                    step: step.step,
                    started_at_ms: step.started_at_ms,
                    ended_at_ms: step.ended_at_ms,
                })
                .collect(),
        }
    }

    fn last_moved_at(&self) -> u64 {
        self.steps
            .last()
            .map_or(0, |step| step.ended_at_ms.unwrap_or(step.started_at_ms))
    }
}

#[derive(Default)]
struct Openings {
    sending: Option<String>,
    current: Option<Opening>,
    last: Option<Opening>,
}

#[derive(Default)]
struct State {
    by: HashMap<ConversationId, Openings>,
    order: VecDeque<ConversationId>,
}

impl State {
    fn touch(&mut self, id: &ConversationId) -> &mut Openings {
        if let Some(at) = self.order.iter().position(|known| known == id) {
            self.order.remove(at);
        }
        self.order.push_back(id.clone());
        if self.by.len() >= MAX_CONVERSATIONS && !self.by.contains_key(id) {
            let idle = self.order.iter().position(|known| {
                self.by.get(known).is_some_and(|openings| {
                    openings.current.is_none() && openings.sending.is_none()
                })
            });
            if let Some(at) = idle {
                if let Some(gone) = self.order.remove(at) {
                    self.by.remove(&gone);
                }
            }
        }
        self.by.entry(id.clone()).or_default()
    }
}

pub struct SetupSteps {
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
    changes: OnceLock<Arc<LiveChanges>>,
    generations: std::sync::atomic::AtomicU64,
}

impl SetupSteps {
    pub fn new(clock: Arc<dyn Clock>) -> Arc<Self> {
        Arc::new(Self {
            clock,
            state: Mutex::default(),
            changes: OnceLock::new(),
            generations: std::sync::atomic::AtomicU64::new(0),
        })
    }

    pub fn publish_to(&self, changes: Arc<LiveChanges>) {
        assert!(self.changes.set(changes).is_ok(), "changes wired once");
    }

    fn changed(&self, id: &ConversationId) {
        if let Some(changes) = self.changes.get() {
            changes.publish(id);
        }
    }

    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn sending(self: &Arc<Self>, id: &ConversationId, execution: &str) -> Sending {
        let now = self.clock.unix_milliseconds();
        let bound = self.with(|state| {
            let openings = state.touch(id);
            openings.sending = Some(execution.to_owned());
            let mut changed = false;
            if let Some(last) = openings.last.as_mut() {
                if last.execution.as_deref() == Some(execution) {
                    last.execution = None;
                    last.for_creation = false;
                    changed = true;
                }
            }
            changed
                | match openings.current.as_mut() {
                    Some(current) if current.execution.is_none() => {
                        current.execution = Some(execution.to_owned());
                        true
                    }
                    Some(_) => false,
                    None => match openings.last.as_mut() {
                        Some(last)
                            if last.for_creation
                                && last.execution.is_none()
                                && now.saturating_sub(last.last_moved_at()) < UNCLAIMED_FOR_MS =>
                        {
                            last.execution = Some(execution.to_owned());
                            true
                        }
                        _ => false,
                    },
                }
        });
        if bound {
            self.changed(id);
        }
        Sending {
            steps: self.clone(),
            id: id.clone(),
            execution: execution.to_owned(),
        }
    }

    pub fn begin(&self, id: &ConversationId, for_creation: bool) -> SetupOpening {
        let generation = 1 + self
            .generations
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let shown = self.with(|state| {
            let openings = state.touch(id);
            let execution = openings.sending.clone();
            openings
                .current
                .replace(Opening {
                    generation,
                    execution,
                    for_creation,
                    ..Opening::default()
                })
                .is_some_and(|gone| !gone.steps.is_empty())
        });
        if shown {
            self.changed(id);
        }
        SetupOpening(generation)
    }

    pub fn step(&self, id: &ConversationId, step: SetupStep) {
        let now = self.clock.unix_milliseconds();
        let recorded = self.with(|state| {
            let Some(current) = state
                .by
                .get_mut(id)
                .and_then(|openings| openings.current.as_mut())
            else {
                return false;
            };
            if current
                .steps
                .last()
                .is_some_and(|last| last.step == step && last.ended_at_ms.is_none())
            {
                return false;
            }
            if current.steps.len() >= MAX_STEPS {
                return false;
            }
            if let Some(last) = current.steps.last_mut() {
                last.ended_at_ms.get_or_insert(now);
            }
            current.steps.push(Step {
                step,
                started_at_ms: now,
                ended_at_ms: None,
            });
            true
        });
        if recorded {
            self.changed(id);
        }
    }

    pub fn starting(&self, id: &ConversationId) {
        let machine = self.with(|state| {
            state
                .by
                .get(id)
                .and_then(|openings| openings.current.as_ref())
                .is_some_and(|current| !current.steps.is_empty())
        });
        if machine {
            self.step(id, SetupStep::Starting);
        }
    }

    pub fn end(&self, id: &ConversationId, opening: SetupOpening, end: SetupEnd) {
        let now = self.clock.unix_milliseconds();
        let ended = self.with(|state| {
            let Some(openings) = state.by.get_mut(id) else {
                return false;
            };
            if openings
                .current
                .as_ref()
                .is_none_or(|current| current.generation != opening.0)
            {
                return false;
            }
            let Some(mut current) = openings.current.take() else {
                return false;
            };
            if let Some(last) = current.steps.last_mut() {
                last.ended_at_ms.get_or_insert(now);
            }
            let machine_ready = current
                .steps
                .iter()
                .any(|step| step.step == SetupStep::Starting);
            current.end = Some(if machine_ready { SetupEnd::Ready } else { end });
            if current.steps.is_empty() {
                return false;
            }
            openings.last = Some(current);
            true
        });
        if ended {
            self.changed(id);
        }
    }

    #[cfg(test)]
    pub(crate) fn running(&self, id: &ConversationId) -> bool {
        let now = self.clock.unix_milliseconds();
        self.with(|state| {
            state
                .by
                .get(id)
                .and_then(|openings| openings.current.as_ref())
                .is_some_and(|current| {
                    !current.steps.is_empty()
                        && now.saturating_sub(current.last_moved_at()) < ABANDONED_AFTER_MS
                })
        })
    }

    pub fn view(&self, id: &ConversationId) -> Vec<ConversationSetup> {
        let now = self.clock.unix_milliseconds();
        self.with(|state| {
            let Some(openings) = state.by.get(id) else {
                return Vec::new();
            };
            let current = openings.current.as_ref().filter(|current| {
                !current.steps.is_empty()
                    && now.saturating_sub(current.last_moved_at()) < ABANDONED_AFTER_MS
            });
            let last = openings
                .last
                .as_ref()
                .filter(|last| last.execution.is_some() || last.for_creation);
            let visible: [Option<&Opening>; DISPLAYED_OPENINGS] = [last, current];
            visible.into_iter().flatten().map(Opening::view).collect()
        })
    }

    fn sent(&self, id: &ConversationId, execution: &str) {
        self.with(|state| {
            if let Some(openings) = state.by.get_mut(id) {
                if openings.sending.as_deref() == Some(execution) {
                    openings.sending = None;
                }
            }
        });
    }
}

pub struct Sending {
    steps: Arc<SetupSteps>,
    id: ConversationId,
    execution: String,
}

impl Drop for Sending {
    fn drop(&mut self) {
        self.steps.sent(&self.id, &self.execution);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct Fixed(AtomicU64);
    impl Clock for Fixed {
        fn unix_milliseconds(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }
    }

    fn id(n: u8) -> ConversationId {
        ConversationId::new(&format!("00000000-0000-4000-8000-0000000000{n:02}")).unwrap()
    }

    fn steps() -> (Arc<Fixed>, Arc<SetupSteps>) {
        let clock = Arc::new(Fixed(AtomicU64::new(1_000)));
        (clock.clone(), SetupSteps::new(clock))
    }

    #[test]
    fn steps_end_as_the_next_begins_and_the_opening_is_kept_once_ready() {
        let (clock, steps) = steps();
        let sending = steps.sending(&id(1), "turn-1");
        let opening = steps.begin(&id(1), false);
        steps.step(&id(1), SetupStep::Creating);
        clock.0.store(19_000, Ordering::SeqCst);
        steps.step(&id(1), SetupStep::Connecting);
        drop(sending);
        clock.0.store(23_000, Ordering::SeqCst);
        steps.starting(&id(1));
        assert!(steps.running(&id(1)));
        let view = steps.view(&id(1));
        assert_eq!(view.len(), 1);
        assert_eq!(view[0].state, ConversationSetupState::Running);
        assert_eq!(view[0].execution_id.as_deref(), Some("turn-1"));
        assert_eq!(view[0].steps[0].ended_at_ms, Some(19_000));
        assert_eq!(view[0].steps[2].ended_at_ms, None);
        clock.0.store(29_000, Ordering::SeqCst);
        steps.end(&id(1), opening, SetupEnd::Ready);
        assert!(!steps.running(&id(1)));
        let view = steps.view(&id(1));
        assert_eq!(view[0].state, ConversationSetupState::Ready);
        assert_eq!(view[0].steps[2].ended_at_ms, Some(29_000));
    }

    #[test]
    fn the_agent_starting_is_a_step_only_where_a_machine_was_made_ready() {
        let (_, steps) = steps();
        let opening = steps.begin(&id(2), false);
        steps.starting(&id(2));
        steps.end(&id(2), opening, SetupEnd::Ready);
        assert!(steps.view(&id(2)).is_empty());
    }

    #[test]
    fn an_opening_ends_only_by_its_own_end_not_by_an_earlier_one_s() {
        let (_, steps) = steps();
        let earlier = steps.begin(&id(12), false);
        let _later = steps.begin(&id(12), false);
        steps.step(&id(12), SetupStep::Waking);
        steps.end(&id(12), earlier, SetupEnd::Failed);
        assert!(steps.running(&id(12)), "the opening begun since goes on");
    }

    #[test]
    fn a_machine_step_with_no_opening_under_way_is_not_setup() {
        let (_, steps) = steps();
        steps.step(&id(8), SetupStep::Connecting);
        assert!(!steps.running(&id(8)));
        assert!(steps.view(&id(8)).is_empty());
    }

    #[test]
    fn an_agent_that_did_not_start_on_a_ready_machine_is_not_the_container_s_failure() {
        let (_, steps) = steps();
        let _sending = steps.sending(&id(9), "turn-1");
        let opening = steps.begin(&id(9), false);
        steps.step(&id(9), SetupStep::Waking);
        steps.starting(&id(9));
        steps.end(&id(9), opening, SetupEnd::Failed);
        assert_eq!(steps.view(&id(9))[0].state, ConversationSetupState::Ready);
    }

    #[test]
    fn a_message_sent_again_no_longer_names_the_opening_that_failed_it() {
        let (_, steps) = steps();
        drop(steps.sending(&id(10), "turn-1"));
        let sending = steps.sending(&id(10), "turn-1");
        let opening = steps.begin(&id(10), false);
        steps.step(&id(10), SetupStep::Waking);
        steps.end(&id(10), opening, SetupEnd::Failed);
        drop(sending);
        assert_eq!(
            steps.view(&id(10))[0].execution_id.as_deref(),
            Some("turn-1")
        );
        let _again = steps.sending(&id(10), "turn-1");
        assert!(steps.view(&id(10)).is_empty());
    }

    #[test]
    fn an_opening_a_send_did_not_start_names_no_message_until_one_waits_on_it() {
        let (_, steps) = steps();
        steps.begin(&id(3), false);
        steps.step(&id(3), SetupStep::Waking);
        assert_eq!(steps.view(&id(3))[0].execution_id, None);
        let _sending = steps.sending(&id(3), "turn-9");
        assert_eq!(
            steps.view(&id(3))[0].execution_id.as_deref(),
            Some("turn-9")
        );
    }

    #[test]
    fn a_send_right_after_its_chat_s_creation_claims_that_opening_and_no_other_does() {
        let (clock, steps) = steps();
        let opening = steps.begin(&id(6), true);
        steps.step(&id(6), SetupStep::Creating);
        steps.end(&id(6), opening, SetupEnd::Ready);
        drop(steps.sending(&id(6), "first"));
        assert_eq!(steps.view(&id(6))[0].execution_id.as_deref(), Some("first"));
        let opening = steps.begin(&id(11), false);
        steps.step(&id(11), SetupStep::Waking);
        steps.end(&id(11), opening, SetupEnd::Ready);
        drop(steps.sending(&id(11), "after-a-read"));
        assert!(steps.view(&id(11)).is_empty());
        let opening = steps.begin(&id(7), true);
        steps.step(&id(7), SetupStep::Creating);
        steps.end(&id(7), opening, SetupEnd::Ready);
        clock.0.store(1_000 + UNCLAIMED_FOR_MS, Ordering::SeqCst);
        drop(steps.sending(&id(7), "much-later"));
        assert_eq!(steps.view(&id(7))[0].execution_id, None);
    }

    #[test]
    fn a_reply_sent_again_does_not_say_how_long_an_earlier_attempt_s_machine_took() {
        let (_, steps) = steps();
        let sending = steps.sending(&id(13), "turn-1");
        let opening = steps.begin(&id(13), false);
        steps.step(&id(13), SetupStep::Waking);
        steps.starting(&id(13));
        steps.end(&id(13), opening, SetupEnd::Failed);
        drop(sending);
        let _again = steps.sending(&id(13), "turn-1");
        assert!(steps.view(&id(13)).is_empty());
    }

    #[test]
    fn a_failed_opening_stays_beside_the_next_one_under_way() {
        let (_, steps) = steps();
        let _sending = steps.sending(&id(4), "turn-1");
        let opening = steps.begin(&id(4), false);
        steps.step(&id(4), SetupStep::Waking);
        steps.end(&id(4), opening, SetupEnd::Failed);
        steps.begin(&id(4), false);
        steps.step(&id(4), SetupStep::Waking);
        let view = steps.view(&id(4));
        assert_eq!(view.len(), 2);
        assert_eq!(view[0].state, ConversationSetupState::Failed);
        assert_eq!(view[1].state, ConversationSetupState::Running);
    }

    #[test]
    fn an_opening_nobody_ended_is_not_shown_once_it_stopped_moving() {
        let (clock, steps) = steps();
        steps.begin(&id(5), false);
        steps.step(&id(5), SetupStep::Creating);
        clock.0.store(1_000 + ABANDONED_AFTER_MS, Ordering::SeqCst);
        assert!(!steps.running(&id(5)));
        assert!(steps.view(&id(5)).is_empty());
    }

    #[test]
    fn a_step_is_a_change_to_its_conversation_s_view() {
        let (_, steps) = steps();
        let changes = Arc::new(LiveChanges::default());
        steps.publish_to(changes.clone());
        let mut receiver = changes.subscribe(&id(6));
        let opening = steps.begin(&id(6), false);
        steps.step(&id(6), SetupStep::Creating);
        assert!(receiver.has_changed().unwrap());
        receiver.borrow_and_update();
        steps.end(&id(6), opening, SetupEnd::Ready);
        assert!(receiver.has_changed().unwrap());
    }

    #[test]
    fn room_is_made_from_the_oldest_conversation_with_nothing_under_way() {
        let (_, steps) = steps();
        steps.begin(&id(0), false);
        steps.step(&id(0), SetupStep::Creating);
        for n in 0..MAX_CONVERSATIONS {
            let other = ConversationId::new(&format!("00000000-0000-4000-9000-{n:012}")).unwrap();
            let opening = steps.begin(&other, false);
            steps.step(&other, SetupStep::Creating);
            steps.end(&other, opening, SetupEnd::Ready);
        }
        assert!(
            steps.running(&id(0)),
            "an opening under way keeps its place"
        );
        assert!(steps.with(|state| state.by.len()) <= MAX_CONVERSATIONS);
    }
}
