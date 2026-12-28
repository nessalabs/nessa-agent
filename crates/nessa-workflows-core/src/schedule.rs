use crate::life::End;

pub const MOST_FAILED: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Off {
    NotAllowed,
    Unfinished,
    Failing,
    DailyLimit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Schedule {
    Idle,
    Armed { next: u64, failed: u8 },
    Off(Off),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Found {
    pub refused: Option<Off>,
    pub is_going: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Came {
    NotDue,
    Waits,
    Start { due: u64 },
    PassedOver { due: u64 },
    SwitchedOff(Off),
}

impl Schedule {
    pub const fn set(next: Option<u64>) -> Self {
        match next {
            Some(next) => Self::Armed { next, failed: 0 },
            None => Self::Idle,
        }
    }

    pub const fn saved(self, same_time: bool, next: Option<u64>) -> Self {
        match self {
            Self::Armed { .. } | Self::Idle if same_time => self,
            _ => Self::set(next),
        }
    }

    pub const fn next(self) -> Option<u64> {
        match self {
            Self::Armed { next, .. } => Some(next),
            Self::Idle | Self::Off(_) => None,
        }
    }

    pub const fn off(self) -> Option<Off> {
        match self {
            Self::Off(off) => Some(off),
            Self::Idle | Self::Armed { .. } => None,
        }
    }

    pub fn came(self, now: u64, found: Found, after: Option<u64>) -> (Self, Came) {
        let Self::Armed { next: due, failed } = self else {
            return (self, Came::NotDue);
        };
        if due > now {
            return (self, Came::NotDue);
        }
        if let Some(off) = found.refused {
            return (Self::Off(off), Came::SwitchedOff(off));
        }
        let next = after.filter(|after| *after > now);
        if found.is_going && next.is_none() {
            return (self, Came::Waits);
        }
        let then = next.map_or(Self::Idle, |next| Self::Armed { next, failed });
        let came = if found.is_going {
            Came::PassedOver { due }
        } else {
            Came::Start { due }
        };
        (then, came)
    }

    pub const fn ended(self, end: End) -> Self {
        let Self::Armed { next, failed } = self else {
            return self;
        };
        match end {
            End::Done => Self::Armed { next, failed: 0 },
            End::Stopped => self,
            End::Failed if failed >= MOST_FAILED - 1 => Self::Off(Off::Failing),
            End::Failed => Self::Armed {
                next,
                failed: failed + 1,
            },
        }
    }
}
