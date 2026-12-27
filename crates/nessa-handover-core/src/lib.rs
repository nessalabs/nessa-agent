#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod giver;
#[cfg(kani)]
#[path = "handover_proofs.rs"]
mod handover_proofs;
mod receiver;

pub use giver::{Giver, GiverStep, Theirs, Wish};
pub use receiver::{Seat, SeatEvent, SeatStep, TakenBy};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stands {
    Unknown,
    Packing,
    Waiting,
    Accepted,
    Returned(Back),
    TakenBack,
    Gone,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Back {
    Packing,
    Ready,
    Taken,
    Expired,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotNow;
