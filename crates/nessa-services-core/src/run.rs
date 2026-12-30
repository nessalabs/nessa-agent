#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Starting,
    Running,
    Answering,
    Stopping,
    StillRunning,
    Stopped { left_over: bool },
    Ended { left_over: bool },
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Started,
    CouldNotStart,
    PortAnswers(bool),
    StopAsked,
    DidNotEnd,
    Gone { left_over: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    number: u32,
    state: State,
}

impl State {
    pub fn is_over(self) -> bool {
        matches!(
            self,
            Self::Stopped { .. } | Self::Ended { .. } | Self::Failed
        )
    }

    pub fn stop_wanted(self) -> bool {
        matches!(self, Self::Stopping | Self::StillRunning)
    }
}

impl Run {
    pub fn first() -> Self {
        Self {
            number: 1,
            state: State::Starting,
        }
    }

    pub fn saved(number: u32, state: State) -> Self {
        Self { number, state }
    }

    pub fn number(self) -> u32 {
        self.number
    }

    pub fn state(self) -> State {
        self.state
    }

    pub fn again(self) -> Option<Self> {
        if !self.state.is_over() {
            return None;
        }
        Some(Self {
            number: self.number.checked_add(1)?,
            state: State::Starting,
        })
    }

    pub fn after(self, number: u32, event: Event) -> Option<Self> {
        if number != self.number || self.state.is_over() {
            return None;
        }
        let state = match (self.state, event) {
            (State::Starting, Event::Started) => State::Running,
            (State::Starting, Event::CouldNotStart) => State::Failed,
            (State::Stopping, Event::CouldNotStart) => State::Stopped { left_over: false },
            (State::Running, Event::PortAnswers(true)) => State::Answering,
            (State::Answering, Event::PortAnswers(false)) => State::Running,
            (
                State::Starting | State::Running | State::Answering | State::StillRunning,
                Event::StopAsked,
            ) => State::Stopping,
            (State::Stopping, Event::DidNotEnd) => State::StillRunning,
            (State::Stopping | State::StillRunning, Event::Gone { left_over }) => {
                State::Stopped { left_over }
            }
            (State::Starting | State::Running | State::Answering, Event::Gone { left_over }) => {
                State::Ended { left_over }
            }
            _ => return None,
        };
        Some(Self { state, ..self })
    }

    pub fn overtaken_by(self, saved: Self) -> Self {
        let is_same = self.number == saved.number && !saved.state.is_over();
        let keeps = self.state.is_over() || !saved.state.stop_wanted();
        if is_same && keeps {
            self
        } else {
            saved
        }
    }

    pub fn taken_back(self, still_runs: bool) -> Self {
        let state = match (self.state, still_runs) {
            (state, _) if state.is_over() => state,
            (state, true) if state.stop_wanted() => State::Stopping,
            (_, true) => State::Running,
            (state, false) if state.stop_wanted() => State::Stopped { left_over: true },
            (_, false) => State::Ended { left_over: true },
        };
        Self { state, ..self }
    }
}
