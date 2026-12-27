use crate::{Back, Stands};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wish {
    Nothing,
    Cancel,
    TakeBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Theirs {
    Unread,
    Saved,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GiverStep {
    Wait,
    Send,
    AskCancel,
    AskTakeBack,
    DropWish,
    TakeIn,
    SayTaken,
    GiveUpTheirs,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Giver {
    wish: Wish,
}

impl Giver {
    pub const fn new() -> Self {
        Self {
            wish: Wish::Nothing,
        }
    }

    pub const fn restored(wish: Wish) -> Self {
        Self { wish }
    }

    pub const fn wish(&self) -> Wish {
        self.wish
    }

    pub const fn wishes(&self, wish: Wish) -> Self {
        match (self.wish, wish) {
            (Wish::TakeBack, Wish::Cancel) => *self,
            _ => Self { wish },
        }
    }

    pub const fn next(&self, stands: Stands, theirs: Theirs) -> GiverStep {
        match (stands, self.wish) {
            (Stands::Unknown | Stands::Packing, Wish::Nothing) => GiverStep::Send,
            (
                Stands::Unknown | Stands::Packing | Stands::Waiting,
                Wish::Cancel | Wish::TakeBack,
            ) => GiverStep::AskCancel,
            (Stands::Waiting | Stands::Accepted, Wish::Nothing) => GiverStep::Wait,
            (Stands::Accepted, Wish::Cancel) => GiverStep::DropWish,
            (Stands::Accepted, Wish::TakeBack) => GiverStep::AskTakeBack,
            (Stands::Returned(back @ (Back::Ready | Back::Packing | Back::Expired)), wish) => {
                match (theirs, back, wish) {
                    (Theirs::Saved, _, _) => GiverStep::SayTaken,
                    (Theirs::Unread, Back::Ready, _) => GiverStep::TakeIn,
                    (_, _, Wish::TakeBack) => GiverStep::GiveUpTheirs,
                    (_, _, Wish::Cancel) => GiverStep::DropWish,
                    (_, _, Wish::Nothing) => GiverStep::Wait,
                }
            }
            (
                Stands::Returned(Back::Taken | Back::Lost)
                | Stands::TakenBack
                | Stands::Gone
                | Stands::Ended,
                _,
            ) => GiverStep::Open,
        }
    }
}

impl Default for Giver {
    fn default() -> Self {
        Self::new()
    }
}
