#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::time::Duration;

mod asking;
mod place;
mod reached;
mod told;

pub use asking::ByHelper;
pub use place::{helper_beside, may_ask};
pub use reached::{helper_of_the_app, reached_from, Reached};
pub use told::{answer, Answer, Ask};

pub const MOST_ANSWERED: u64 = 64 * 1024 * 1024;
pub const MOST_ASKED: u64 = 1024 * 1024;
pub const LONGEST: Duration = Duration::from_secs(20);
pub const LONGEST_SENDING: Duration = Duration::from_secs(65);
