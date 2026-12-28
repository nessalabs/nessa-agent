#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod answer;
mod infrastructure;
mod kept;
mod ports;
mod request;

pub use answer::{PageAnswer, Parts, LONGEST_BODY};
pub use infrastructure::{LoopbackPages, ThisProcess, THIS_COMPUTER};
pub use kept::{Answers, NoPart, Open, Place, RoomForAnswers};
pub use ports::{LocalPages, NoAnswer, OwnPorts};
pub use request::PageRequest;
