#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod groups;
mod owners;
mod people;

pub use groups::{GroupsArea, WhoReaches};
pub use owners::OwnersArea;
pub use people::{PeopleArea, Roster};
