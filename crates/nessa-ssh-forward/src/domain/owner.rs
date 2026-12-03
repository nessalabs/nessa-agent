use std::time::Duration;

pub const FAST_FAILURES: u32 = 5;
pub const START_WITHIN: Duration = Duration::from_secs(60);
pub const FIRST_BACKOFF: Duration = Duration::from_secs(1);
pub const LONGEST_BACKOFF: Duration = Duration::from_secs(60);
pub const STOP_WITHIN: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Starting,
    Up,
    Lost,
    Backoff,
    NeedsAuth,
    Unreachable,
    Removing,
    Removed,
}

impl Phase {
    pub fn word(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Starting => "starting",
            Self::Up => "up",
            Self::Lost => "lost",
            Self::Backoff => "backoff",
            Self::NeedsAuth => "needsAuth",
            Self::Unreachable => "unreachable",
            Self::Removing => "removing",
            Self::Removed => "removed",
        }
    }

    pub fn master_may_live(self) -> bool {
        matches!(
            self,
            Self::Starting | Self::Up | Self::Lost | Self::Removing
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitKind {
    NeedsInteractiveAuth,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Start,
    Ready { generation: u64 },
    Exited { generation: u64, kind: ExitKind },
    StartTimedOut { generation: u64 },
    WaitEnded { generation: u64 },
    Retry,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Spawn { generation: u64 },
    StopMaster { generation: u64 },
    TimeStart { generation: u64, within: Duration },
    Wait { generation: u64, after: Duration },
    Unbind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    phase: Phase,
    generation: u64,
    fails: u32,
    backoff: Duration,
}

impl Default for Owner {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            generation: 0,
            fails: 0,
            backoff: FIRST_BACKOFF,
        }
    }
}

impl Owner {
    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn fails(&self) -> u32 {
        self.fails
    }

    fn spawn(&mut self) -> Vec<Effect> {
        self.generation += 1;
        self.phase = Phase::Starting;
        let generation = self.generation;
        vec![
            Effect::Spawn { generation },
            Effect::TimeStart {
                generation,
                within: START_WITHIN,
            },
        ]
    }

    fn back_off(&mut self) -> Vec<Effect> {
        self.phase = Phase::Backoff;
        let after = self.backoff;
        self.backoff = (self.backoff * 2).min(LONGEST_BACKOFF);
        vec![Effect::Wait {
            generation: self.generation,
            after,
        }]
    }

    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Start if self.phase == Phase::Idle => self.spawn(),
            Event::WaitEnded { generation }
                if self.phase == Phase::Backoff && generation == self.generation =>
            {
                self.spawn()
            }
            Event::StartTimedOut { generation }
                if self.phase == Phase::Starting && generation == self.generation =>
            {
                self.phase = Phase::Lost;
                vec![Effect::StopMaster { generation }]
            }
            Event::Ready { generation }
                if self.phase == Phase::Starting && generation == self.generation =>
            {
                self.phase = Phase::Up;
                self.fails = 0;
                self.backoff = FIRST_BACKOFF;
                Vec::new()
            }
            Event::Exited { generation, kind } if generation == self.generation => {
                self.exited(kind)
            }
            Event::Retry if matches!(self.phase, Phase::NeedsAuth | Phase::Unreachable) => {
                self.phase = Phase::Idle;
                self.fails = 0;
                self.backoff = FIRST_BACKOFF;
                Vec::new()
            }
            Event::Remove => self.remove(),
            _ => Vec::new(),
        }
    }

    fn exited(&mut self, kind: ExitKind) -> Vec<Effect> {
        match self.phase {
            Phase::Starting | Phase::Lost | Phase::Up => {
                let fast = self.phase != Phase::Up;
                if kind == ExitKind::NeedsInteractiveAuth {
                    self.phase = Phase::NeedsAuth;
                    return Vec::new();
                }
                if !fast {
                    self.fails = 0;
                    return self.back_off();
                }
                self.fails = (self.fails + 1).min(FAST_FAILURES);
                if self.fails >= FAST_FAILURES {
                    self.phase = Phase::Unreachable;
                    return Vec::new();
                }
                self.back_off()
            }
            Phase::Removing => {
                self.phase = Phase::Removed;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn remove(&mut self) -> Vec<Effect> {
        match self.phase {
            Phase::Removing | Phase::Removed => Vec::new(),
            Phase::Starting | Phase::Up | Phase::Lost => {
                self.phase = Phase::Removing;
                vec![
                    Effect::Unbind,
                    Effect::StopMaster {
                        generation: self.generation,
                    },
                ]
            }
            _ => {
                self.phase = Phase::Removed;
                vec![Effect::Unbind]
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/domain/owner.rs"]
mod tests;
