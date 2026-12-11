use super::host_runtimes::{CandidateRefusal, HostRuntimes, RuntimeCommandRefusal};
use super::launch_sources::{ExecutablePin, LaunchSourceChange, LaunchSourceSetting};
use nessa_protocol::agents::{RECHECK_WINDOW_MS, REMEMBERED_RECHECKS};
use nessa_timer::clock::Instant;
use nessa_types::agents::runtimes::{AgentRuntimeStatus, InvalidReason, RuntimeState};
use nessa_types::agents::AgentId;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

pub use nessa_protocol::agents::RECHECKS_PER_WINDOW;
pub const RECHECK_WINDOW: Duration = Duration::from_millis(RECHECK_WINDOW_MS);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinStoreFailure {
    RequestReused,
    Storage,
    Audit,
}

pub trait PinStore: Send + Sync {
    fn first_attempt(
        &self,
        change: &LaunchSourceChange,
    ) -> Result<Option<LaunchSourceSetting>, PinStoreFailure>;
    fn store(&self, change: LaunchSourceChange) -> Result<bool, PinStoreFailure>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinRefusal {
    Managed,
    Invalid(InvalidReason),
    Unavailable,
    Stored(PinStoreFailure),
}

pub fn pin_executable(
    runtimes: &dyn HostRuntimes,
    pins: &dyn PinStore,
    agent: AgentId,
    asked: Option<&str>,
    change: impl Fn(Option<ExecutablePin>) -> LaunchSourceChange,
) -> Result<AgentRuntimeStatus, PinRefusal> {
    if runtimes.status(agent).state == RuntimeState::Managed {
        return Err(PinRefusal::Managed);
    }
    let pin = match asked {
        None => None,
        Some(asked) => match pins
            .first_attempt(&change(None))
            .map_err(PinRefusal::Stored)?
        {
            Some(LaunchSourceSetting::Pin(pin)) => pin,
            Some(LaunchSourceSetting::Source(_)) => {
                return Err(PinRefusal::Stored(PinStoreFailure::RequestReused))
            }
            None => {
                let facts = runtimes
                    .validate_candidate(agent, Path::new(asked))
                    .map_err(|refusal| match refusal {
                        CandidateRefusal::Invalid(reason) => PinRefusal::Invalid(reason),
                        CandidateRefusal::Managed => PinRefusal::Managed,
                        CandidateRefusal::Unavailable => PinRefusal::Unavailable,
                    })?;
                Some(
                    ExecutablePin::new(&facts.executable)
                        .ok_or(PinRefusal::Invalid(InvalidReason::PathUnstorable))?,
                )
            }
        },
    };
    let stored = pins.store(change(pin));
    if stored == Err(PinStoreFailure::RequestReused) {
        return Err(PinRefusal::Stored(PinStoreFailure::RequestReused));
    }
    runtimes.after_pin_change(agent);
    stored.map_err(PinRefusal::Stored)?;
    Ok(runtimes.status(agent))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecheckRefusal {
    Managed,
    RateLimited(Duration),
    RequestReused,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Answered {
    principal: String,
    request_id: String,
    agent: Option<AgentId>,
    generations: Option<Vec<(AgentId, u64)>>,
}

#[derive(Default)]
struct Ledger {
    taken: VecDeque<Instant>,
    answered: VecDeque<Answered>,
}

#[derive(Default)]
pub struct RecheckCommands {
    ledger: Mutex<Ledger>,
    followers: Mutex<Vec<std::sync::Arc<dyn super::RecheckFollower>>>,
}

impl RecheckCommands {
    pub fn follow(&self, follower: std::sync::Arc<dyn super::RecheckFollower>) {
        self.followers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(follower);
    }

    pub fn recheck(
        &self,
        runtimes: &dyn HostRuntimes,
        principal: &str,
        request_id: &str,
        agent: Option<AgentId>,
        now: Instant,
    ) -> Result<Vec<(AgentId, u64)>, RecheckRefusal> {
        let covered = agent.map_or_else(
            || {
                runtimes
                    .statuses()
                    .into_iter()
                    .map(|status| status.agent)
                    .collect()
            },
            |agent| vec![agent],
        );
        if !covered.is_empty()
            && covered
                .iter()
                .all(|agent| runtimes.status(*agent).state == RuntimeState::Managed)
        {
            return Err(RecheckRefusal::Managed);
        }
        {
            let mut ledger = self.ledger();
            if let Some(first) = ledger
                .answered
                .iter()
                .find(|each| each.principal == principal && each.request_id == request_id)
            {
                return match (first.agent == agent, &first.generations) {
                    (false, _) => Err(RecheckRefusal::RequestReused),
                    (true, Some(generations)) => Ok(generations.clone()),
                    (true, None) => Err(RecheckRefusal::Unavailable),
                };
            }
            ledger.take(now).map_err(RecheckRefusal::RateLimited)?;
            ledger.remember(Answered {
                principal: principal.to_owned(),
                request_id: request_id.to_owned(),
                agent,
                generations: None,
            });
        }
        let mut in_flight = InFlight {
            commands: self,
            principal,
            request_id,
            generations: None,
        };
        match runtimes.recheck(agent) {
            Ok(generations) => {
                in_flight.generations = Some(generations.clone());
                let followers = self
                    .followers
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .clone();
                for follower in followers {
                    follower.applied(agent);
                }
                Ok(generations)
            }
            Err(RuntimeCommandRefusal::Managed) => Err(RecheckRefusal::Managed),
            Err(RuntimeCommandRefusal::Unavailable) => Err(RecheckRefusal::Unavailable),
        }
    }

    fn ledger(&self) -> std::sync::MutexGuard<'_, Ledger> {
        self.ledger
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

struct InFlight<'a> {
    commands: &'a RecheckCommands,
    principal: &'a str,
    request_id: &'a str,
    generations: Option<Vec<(AgentId, u64)>>,
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        let mut ledger = self.commands.ledger();
        let position = ledger.answered.iter().position(|each| {
            each.principal == self.principal && each.request_id == self.request_id
        });
        match (position, self.generations.take()) {
            (Some(position), Some(generations)) => {
                ledger.answered[position].generations = Some(generations);
            }
            (Some(position), None) => {
                ledger.answered.remove(position);
            }
            (None, _) => {}
        }
    }
}

impl Ledger {
    fn remember(&mut self, answered: Answered) {
        if self.answered.len() == REMEMBERED_RECHECKS {
            self.answered.pop_front();
        }
        self.answered.push_back(answered);
    }

    fn take(&mut self, now: Instant) -> Result<(), Duration> {
        while self
            .taken
            .front()
            .is_some_and(|first| now.saturating_duration_since(*first) >= RECHECK_WINDOW)
        {
            self.taken.pop_front();
        }
        if self.taken.len() < RECHECKS_PER_WINDOW {
            self.taken.push_back(now);
            return Ok(());
        }
        let first = *self.taken.front().expect("a full window holds a first");
        Err(RECHECK_WINDOW.saturating_sub(now.saturating_duration_since(first)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_runupd_009_six_in_a_minute_then_the_wait_until_the_oldest_leaves() {
        let mut ledger = Ledger::default();
        let start = nessa_timer::clock::now();
        for second in 0..RECHECKS_PER_WINDOW as u64 {
            assert_eq!(ledger.take(start + Duration::from_secs(second * 5)), Ok(()));
        }
        let late = start + Duration::from_secs(40);
        assert_eq!(ledger.take(late), Err(Duration::from_secs(20)));
        assert_eq!(ledger.take(late), Err(Duration::from_secs(20)));
        assert_eq!(ledger.take(start + RECHECK_WINDOW), Ok(()));
        assert_eq!(
            ledger.take(start + RECHECK_WINDOW),
            Err(Duration::from_secs(5))
        );
        assert_eq!(ledger.take(start + Duration::from_secs(125)), Ok(()));
    }

    #[test]
    fn spec_runupd_009_a_refused_take_spends_nothing() {
        let mut ledger = Ledger::default();
        let start = nessa_timer::clock::now();
        for _ in 0..RECHECKS_PER_WINDOW {
            ledger.take(start).unwrap();
        }
        for offset in 1..50 {
            assert!(ledger.take(start + Duration::from_secs(offset)).is_err());
        }
        for _ in 0..RECHECKS_PER_WINDOW {
            assert_eq!(ledger.take(start + RECHECK_WINDOW), Ok(()));
        }
    }

    use super::super::host_runtimes::{AdmittedRuntime, CandidateFacts};
    use nessa_catalog::application::CatalogAdmission;
    use nessa_types::agents::runtimes::RuntimeRefusal;
    use std::sync::mpsc;
    use tokio::sync::watch;

    type Look = Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal>;

    #[derive(Default)]
    struct Looking {
        answers: Mutex<VecDeque<Look>>,
        started: Mutex<Option<mpsc::Sender<()>>>,
        release: Mutex<Option<mpsc::Receiver<()>>>,
        looks: Mutex<usize>,
    }

    impl HostRuntimes for Looking {
        fn status(&self, agent: AgentId) -> AgentRuntimeStatus {
            AgentRuntimeStatus::resolving(agent, 0)
        }

        fn statuses(&self) -> Vec<AgentRuntimeStatus> {
            Vec::new()
        }

        fn changes(&self) -> watch::Receiver<()> {
            watch::channel(()).1
        }

        fn recheck(
            &self,
            _: Option<AgentId>,
        ) -> Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal> {
            *self.looks.lock().unwrap() += 1;
            if let Some(started) = self.started.lock().unwrap().take() {
                started.send(()).unwrap();
                let release = self.release.lock().unwrap().take().unwrap();
                release.recv().unwrap();
            }
            let answer = self.answers.lock().unwrap().pop_front();
            answer.unwrap_or_else(|| panic!("the resolver failed"))
        }

        fn validate_candidate(
            &self,
            _: AgentId,
            _: &Path,
        ) -> Result<CandidateFacts, CandidateRefusal> {
            Err(CandidateRefusal::Unavailable)
        }

        fn after_pin_change(&self, _: AgentId) -> u64 {
            0
        }

        fn admit(
            &self,
            _: AgentId,
            _: &CatalogAdmission,
        ) -> Result<AdmittedRuntime, RuntimeRefusal> {
            Err(RuntimeRefusal::Resolving)
        }
    }

    fn looking(answers: impl IntoIterator<Item = Look>) -> Looking {
        Looking {
            answers: Mutex::new(answers.into_iter().collect()),
            ..Looking::default()
        }
    }

    #[test]
    fn spec_runupd_009_a_refused_look_is_tried_again_and_an_answered_one_replays() {
        let commands = RecheckCommands::default();
        let runtimes = looking([
            Err(RuntimeCommandRefusal::Unavailable),
            Ok(vec![(AgentId::CODEX, 4)]),
        ]);
        let now = nessa_timer::clock::now();
        let codex = Some(AgentId::CODEX);
        assert_eq!(
            commands.recheck(&runtimes, "owner", "r-1", codex, now),
            Err(RecheckRefusal::Unavailable)
        );
        assert_eq!(
            commands.recheck(&runtimes, "owner", "r-1", codex, now),
            Ok(vec![(AgentId::CODEX, 4)])
        );
        assert_eq!(
            commands.recheck(&runtimes, "owner", "r-1", codex, now),
            Ok(vec![(AgentId::CODEX, 4)])
        );
        assert_eq!(*runtimes.looks.lock().unwrap(), 2);
    }

    #[derive(Default)]
    struct Told(Mutex<Vec<Option<AgentId>>>);

    impl super::super::RecheckFollower for Told {
        fn applied(&self, agent: Option<AgentId>) {
            self.0.lock().unwrap().push(agent);
        }
    }

    #[test]
    fn spec_agent_038_only_an_applied_recheck_is_told_to_followers() {
        let commands = RecheckCommands::default();
        let told = std::sync::Arc::new(Told::default());
        commands.follow(told.clone());
        let runtimes = looking([
            Err(RuntimeCommandRefusal::Unavailable),
            Ok(vec![(AgentId::CODEX, 4)]),
        ]);
        let now = nessa_timer::clock::now();
        let codex = Some(AgentId::CODEX);
        let _ = commands.recheck(&runtimes, "owner", "r-1", codex, now);
        assert!(
            told.0.lock().unwrap().is_empty(),
            "a refused look is not applied"
        );
        let _ = commands.recheck(&runtimes, "owner", "r-1", codex, now);
        let _ = commands.recheck(&runtimes, "owner", "r-1", codex, now);
        assert_eq!(
            *told.0.lock().unwrap(),
            vec![codex],
            "told once for the applied look, not for its replay"
        );
    }

    #[test]
    fn spec_runupd_009_a_look_that_panics_forgets_its_request() {
        let commands = RecheckCommands::default();
        let runtimes = looking([]);
        let now = nessa_timer::clock::now();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            commands.recheck(&runtimes, "owner", "r-1", None, now)
        }));
        assert!(panicked.is_err());
        runtimes
            .answers
            .lock()
            .unwrap()
            .push_back(Ok(vec![(AgentId::CLAUDE, 2)]));
        assert_eq!(
            commands.recheck(&runtimes, "owner", "r-1", None, now),
            Ok(vec![(AgentId::CLAUDE, 2)])
        );
    }

    #[test]
    fn spec_runupd_009_a_duplicate_while_looking_does_not_look_twice() {
        let commands = std::sync::Arc::new(RecheckCommands::default());
        let (started, on_start) = mpsc::channel();
        let (release, on_release) = mpsc::channel();
        let runtimes = std::sync::Arc::new(Looking {
            answers: Mutex::new(VecDeque::from([Ok(vec![(AgentId::CODEX, 3)])])),
            started: Mutex::new(Some(started)),
            release: Mutex::new(Some(on_release)),
            looks: Mutex::new(0),
        });
        let now = nessa_timer::clock::now();
        let first = {
            let commands = commands.clone();
            let runtimes = runtimes.clone();
            std::thread::spawn(move || {
                commands.recheck(runtimes.as_ref(), "owner", "r-1", Some(AgentId::CODEX), now)
            })
        };
        on_start.recv().unwrap();
        assert_eq!(
            commands.recheck(runtimes.as_ref(), "owner", "r-1", Some(AgentId::CODEX), now),
            Err(RecheckRefusal::Unavailable)
        );
        assert_eq!(
            commands.recheck(
                runtimes.as_ref(),
                "owner",
                "r-1",
                Some(AgentId::CLAUDE),
                now
            ),
            Err(RecheckRefusal::RequestReused)
        );
        release.send(()).unwrap();
        assert_eq!(first.join().unwrap(), Ok(vec![(AgentId::CODEX, 3)]));
        assert_eq!(*runtimes.looks.lock().unwrap(), 1);
    }
}
