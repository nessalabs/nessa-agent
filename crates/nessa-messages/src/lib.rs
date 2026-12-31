#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod address;
mod library;
mod nobodys;
mod sending;
mod time;
mod told;

pub use address::{exactly_the_same, same_address};
pub use library::{Library, Missing, Refused, Which};
pub use nobodys::{NobodysMac, NothingKept};
pub use sending::{NotKept, NotSent, Order, Orders, Outcome, Sender, Standing, Stood};
pub use time::Time;
pub use told::{
    Address, Behind, Chat, File, From, Message, Moment, Part, Person, Picture, PictureKind,
    Reaction, ReactionKind,
};
