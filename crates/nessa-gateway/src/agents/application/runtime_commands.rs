use super::host_runtimes::{CandidateRefusal, HostRuntimes, RuntimeCommandRefusal};
use super::launch_sources::{ExecutablePin, LaunchSourceChange, LaunchSourceSetting};
use nessa_timer::clock::Instant;
use nessa_types::agents::runtimes::{AgentRuntimeStatus, InvalidReason, RuntimeState};
use nessa_types::agents::AgentId;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

pub const RECHECKS_PER_WINDOW: usize = 6;
pub const RECHECK_WINDOW: Duration = Duration::from_secs(60);
const REMEMBERED_RECHECKS: usize = 64;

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
    Unrepresentable,
    Unavailable,
    Stored(PinStoreFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinAnswer {
    pub status: AgentRuntimeStatus,
    pub generation: u64,
}

pub fn pin_executable(
    runtimes: &dyn HostRuntimes,
    pins: &dyn PinStore,
    agent: AgentId,
    asked: Option<&str>,
    change: impl Fn(Option<ExecutablePin>) -> LaunchSourceChange,
) -> Result<PinAnswer, PinRefusal> {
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
                Some(ExecutablePin::new(&facts.executable).ok_or(PinRefusal::Unrepresentable)?)
            }
        },
    };
    let stored = pins.store(change(pin));
    if stored == Err(PinStoreFailure::RequestReused) {
        return Err(PinRefusal::Stored(PinStoreFailure::RequestReused));
    }
    let generation = runtimes.after_pin_change(agent);
    stored.map_err(PinRefusal::Stored)?;
    Ok(PinAnswer {
        status: runtimes.status(agent),
        generation,
    })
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
    generations: Vec<(AgentId, u64)>,
}

#[derive(Default)]
struct Ledger {
    taken: VecDeque<Instant>,
    answered: VecDeque<Answered>,
}

#[derive(Default)]
pub struct RecheckCommands {
    ledger: Mutex<Ledger>,
}

impl RecheckCommands {
    pub fn recheck(
        &self,
        runtimes: &dyn HostRuntimes,
        principal: &str,
        request_id: &str,
        agent: Option<AgentId>,
        now: Instant,
    ) -> Result<Vec<(AgentId, u64)>, RecheckRefusal> {
        let covered = agent.map_or_else(|| AgentId::ALL.to_vec(), |agent| vec![agent]);
        if covered
            .iter()
            .all(|agent| runtimes.status(*agent).state == RuntimeState::Managed)
        {
            return Err(RecheckRefusal::Managed);
        }
        let mut ledger = self
            .ledger
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(first) = ledger
            .answered
            .iter()
            .find(|each| each.principal == principal && each.request_id == request_id)
        {
            return if first.agent == agent {
                Ok(first.generations.clone())
            } else {
                Err(RecheckRefusal::RequestReused)
            };
        }
        ledger.take(now).map_err(RecheckRefusal::RateLimited)?;
        match runtimes.recheck(agent) {
            Ok(generations) => {
                if ledger.answered.len() == REMEMBERED_RECHECKS {
                    ledger.answered.pop_front();
                }
                ledger.answered.push_back(Answered {
                    principal: principal.to_owned(),
                    request_id: request_id.to_owned(),
                    agent,
                    generations: generations.clone(),
                });
                Ok(generations)
            }
            Err(RuntimeCommandRefusal::Managed) => Err(RecheckRefusal::Managed),
            Err(RuntimeCommandRefusal::Unavailable) => Err(RecheckRefusal::Unavailable),
        }
    }
}

impl Ledger {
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
}
