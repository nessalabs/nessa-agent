#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[cfg(kani)]
#[path = "away_proofs.rs"]
mod away_proofs;
mod chat;
#[cfg(kani)]
#[path = "chat_proofs.rs"]
mod chat_proofs;

pub use chat::{ChatCopy, ChatEvent, ChatPlace, ChatStep, CopyStands, OnTheBox};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Home,
    Going,
    There,
    Returning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    NotHeld,
    Held,
    Theirs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    MayRun,
    Rests,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quiet {
    Fresh,
    Idle,
    Forgotten,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub turn: bool,
    pub done: bool,
    pub quiet: Quiet,
    pub waits: bool,
    pub machine: Stands,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    TakeMachine,
    SendFiles,
    RunTurn,
    BringFiles,
    GiveUpFiles,
    StopMachine,
    DeleteMachine,
    LetGo,
    MachineIsGone,
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    TookMachine,
    Leaves,
    Arrived,
    TurnsBack,
    CameHome,
    StaysThere,
    GaveUp,
    LetGo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotNow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Away {
    work: Work,
    machine: Machine,
    trips: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Making,
    Ready,
    Leaving,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteEvent {
    Made,
    TakenBack,
    Cleared,
}

impl Site {
    pub const fn is_kept(&self) -> bool {
        matches!(self, Self::Making | Self::Ready)
    }

    pub const fn after(&self, event: SiteEvent) -> Result<Self, NotNow> {
        match (event, self) {
            (SiteEvent::Made, Self::Making) => Ok(Self::Ready),
            (SiteEvent::TakenBack, Self::Making | Self::Ready) => Ok(Self::Leaving),
            (SiteEvent::Cleared, Self::Leaving) => Ok(Self::Gone),
            _ => Err(NotNow),
        }
    }
}

pub const fn has_room(held: usize, most: usize) -> bool {
    held < most
}

impl Away {
    pub const fn on_a_machine_of_its_own() -> Self {
        Self {
            work: Work::Home,
            machine: Machine::Held,
            trips: 0,
        }
    }

    pub const fn on_their_machine() -> Self {
        Self {
            work: Work::Home,
            machine: Machine::Theirs,
            trips: 0,
        }
    }

    pub fn restored(work: Work, machine: Machine, trips: u32) -> Option<Self> {
        let away = Self {
            work,
            machine,
            trips,
        };
        away.is_whole().then_some(away)
    }

    fn is_whole(&self) -> bool {
        self.work == Work::Home || (self.machine != Machine::NotHeld && self.trips > 0)
    }

    pub const fn work(&self) -> Work {
        self.work
    }

    pub const fn machine(&self) -> Machine {
        self.machine
    }

    pub const fn trips(&self) -> u32 {
        self.trips
    }

    pub fn next(&self, seen: Seen) -> Step {
        if self.machine != Machine::NotHeld && seen.machine == Stands::Gone {
            return match (self.work, self.machine) {
                (Work::Home, Machine::Held) => Step::LetGo,
                (Work::Home, _) if seen.turn => Step::MachineIsGone,
                (Work::Home, _) => Step::Rest,
                _ => Step::GiveUpFiles,
            };
        }
        if seen.waits && !seen.turn {
            return match (self.machine, seen.machine) {
                (Machine::Held, Stands::MayRun) => Step::StopMachine,
                _ => Step::Rest,
            };
        }
        match self.work {
            Work::Going => Step::SendFiles,
            Work::Returning => Step::BringFiles,
            Work::There if seen.turn => Step::RunTurn,
            Work::There => Step::BringFiles,
            Work::Home if seen.turn && self.machine == Machine::NotHeld => Step::TakeMachine,
            Work::Home if seen.turn => Step::SendFiles,
            Work::Home if self.machine != Machine::Held => Step::Rest,
            Work::Home if seen.done || seen.quiet == Quiet::Forgotten => Step::DeleteMachine,
            Work::Home if seen.quiet == Quiet::Idle && seen.machine == Stands::MayRun => {
                Step::StopMachine
            }
            Work::Home => Step::Rest,
        }
    }

    pub fn after(&self, event: Event) -> Result<Self, NotNow> {
        let mut after = *self;
        match (event, self.work, self.machine) {
            (Event::TookMachine, Work::Home, Machine::NotHeld) => after.machine = Machine::Held,
            (Event::Leaves, Work::Home, Machine::Held | Machine::Theirs) => {
                after.work = Work::Going;
                after.trips = self.trips.checked_add(1).ok_or(NotNow)?;
            }
            (Event::Arrived, Work::Going, _) => after.work = Work::There,
            (Event::TurnsBack, Work::There, _) => {
                after.work = Work::Returning;
                after.trips = self.trips.checked_add(1).ok_or(NotNow)?;
            }
            (Event::CameHome, Work::Returning, _) => after.work = Work::Home,
            (Event::StaysThere, Work::Returning, _) => after.work = Work::There,
            (Event::GaveUp, Work::Going | Work::There | Work::Returning, _) => {
                after.work = Work::Home;
            }
            (Event::LetGo, Work::Home, Machine::Held) => after.machine = Machine::NotHeld,
            _ => return Err(NotNow),
        }
        Ok(after)
    }
}
