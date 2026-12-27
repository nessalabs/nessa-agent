use crate::{Back, NotNow, Stands};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Seat {
    Held,
    Open,
    Returning,
    Shut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TakenBy {
    Nobody,
    ThisComputer,
    Another,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeatStep {
    Rest,
    TakeIn,
    Open,
    Erase,
    SendBack,
    Shut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeatEvent {
    Opened,
    HandsBack,
    IsShut,
}

impl Seat {
    pub const fn may_run(&self) -> bool {
        matches!(self, Self::Open)
    }

    pub const fn is_settled(&self) -> bool {
        matches!(self, Self::Shut)
    }

    pub const fn next(&self, stands: Stands, taken: TakenBy) -> SeatStep {
        match (self, stands) {
            (Self::Held, Stands::Waiting) => SeatStep::TakeIn,
            (Self::Held, Stands::Accepted | Stands::Gone)
                if matches!(taken, TakenBy::ThisComputer) =>
            {
                SeatStep::Open
            }
            (Self::Held, _) => SeatStep::Erase,
            (
                Self::Open,
                Stands::Unknown | Stands::Accepted | Stands::Gone | Stands::Returned(Back::Lost),
            ) => SeatStep::Rest,
            (Self::Open, _) => SeatStep::Shut,
            (Self::Returning, Stands::Accepted) => SeatStep::SendBack,
            (Self::Returning, Stands::Returned(back)) => match back {
                Back::Packing | Back::Expired => SeatStep::SendBack,
                Back::Ready => SeatStep::Rest,
                Back::Taken => SeatStep::Shut,
                Back::Lost => SeatStep::Open,
            },
            (Self::Returning, Stands::Gone) => SeatStep::Open,
            (Self::Returning, Stands::Unknown) => SeatStep::Rest,
            (Self::Returning, _) => SeatStep::Shut,
            (Self::Shut, _) => SeatStep::Rest,
        }
    }

    pub const fn after(&self, event: SeatEvent) -> Result<Self, NotNow> {
        match (self, event) {
            (Self::Held | Self::Returning, SeatEvent::Opened) => Ok(Self::Open),
            (Self::Open, SeatEvent::HandsBack) => Ok(Self::Returning),
            (Self::Open | Self::Returning, SeatEvent::IsShut) => Ok(Self::Shut),
            _ => Err(NotNow),
        }
    }
}
