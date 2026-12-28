use crate::{NotNow, Work};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatPlace {
    work: Work,
    trips: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatEvent {
    Leaves,
    StaysHere,
    Arrived,
    TurnsBack,
    StaysThere,
    CameHome,
    GaveUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatStep {
    Rest,
    SendCopy,
    SaveThere,
    OpenThere,
    HoldThere,
    SaveHere,
    GiveUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyStands {
    Held,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatCopy {
    stands: CopyStands,
    trip: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnTheBox {
    BoxIsGone,
    NoCopy,
    Copy(ChatCopy),
}

impl ChatPlace {
    pub const fn at_home() -> Self {
        Self {
            work: Work::Home,
            trips: 0,
        }
    }

    pub fn restored(work: Work, trips: u32) -> Option<Self> {
        let place = Self { work, trips };
        (work == Work::Home || trips > 0).then_some(place)
    }

    pub const fn work(&self) -> Work {
        self.work
    }

    pub const fn trips(&self) -> u32 {
        self.trips
    }

    pub const fn may_run_here(&self) -> bool {
        matches!(self.work, Work::Home)
    }

    pub fn next(&self, there: OnTheBox) -> ChatStep {
        let copy = match (self.work, there) {
            (Work::Home, _) => return ChatStep::Rest,
            (_, OnTheBox::BoxIsGone) => return ChatStep::GiveUp,
            (_, OnTheBox::NoCopy) => None,
            (_, OnTheBox::Copy(copy)) => Some(copy),
        };
        let arrived =
            copy.is_some_and(|copy| copy.stands == CopyStands::Held && copy.trip == self.trips);
        match self.work {
            Work::Going if arrived => ChatStep::SaveThere,
            Work::Going => ChatStep::SendCopy,
            Work::There if copy.is_some_and(|copy| copy.may_run()) => ChatStep::Rest,
            Work::There if copy.is_none() => ChatStep::GiveUp,
            Work::There => ChatStep::OpenThere,
            Work::Returning if arrived => ChatStep::SaveHere,
            Work::Returning if copy.is_none() => ChatStep::GiveUp,
            Work::Returning => ChatStep::HoldThere,
            Work::Home => ChatStep::Rest,
        }
    }

    pub fn after(&self, event: ChatEvent) -> Result<Self, NotNow> {
        let (work, begins) = match (event, self.work) {
            (ChatEvent::Leaves, Work::Home) => (Work::Going, true),
            (ChatEvent::StaysHere, Work::Going) => (Work::Home, false),
            (ChatEvent::Arrived, Work::Going) => (Work::There, false),
            (ChatEvent::TurnsBack, Work::There) => (Work::Returning, true),
            (ChatEvent::StaysThere, Work::Returning) => (Work::There, false),
            (ChatEvent::CameHome, Work::Returning) => (Work::Home, false),
            (ChatEvent::GaveUp, Work::Going | Work::There | Work::Returning) => (Work::Home, false),
            _ => return Err(NotNow),
        };
        let trips = if begins {
            self.trips.checked_add(1).ok_or(NotNow)?
        } else {
            self.trips
        };
        Ok(Self { work, trips })
    }
}

impl ChatCopy {
    pub fn restored(stands: CopyStands, trip: u32) -> Option<Self> {
        (trip > 0).then_some(Self { stands, trip })
    }

    pub const fn stands(&self) -> CopyStands {
        self.stands
    }

    pub const fn trip(&self) -> u32 {
        self.trip
    }

    pub const fn may_run(&self) -> bool {
        matches!(self.stands, CopyStands::Open)
    }

    pub fn takes(had: Option<Self>, trip: u32) -> Result<Self, NotNow> {
        let known = had.map_or(0, |copy| copy.trip);
        if trip <= known {
            return Err(NotNow);
        }
        Ok(Self {
            stands: CopyStands::Held,
            trip,
        })
    }

    pub const fn opens(&self, trip: u32) -> Result<Self, NotNow> {
        if self.may_run() || trip < self.trip {
            return Err(NotNow);
        }
        Ok(Self {
            stands: CopyStands::Open,
            trip,
        })
    }

    pub const fn holds(&self, trip: u32, turn_runs: bool) -> Result<Self, NotNow> {
        if turn_runs || trip <= self.trip {
            return Err(NotNow);
        }
        Ok(Self {
            stands: CopyStands::Held,
            trip,
        })
    }
}
