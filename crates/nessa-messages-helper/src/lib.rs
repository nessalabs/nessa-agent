#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::time::Duration;

mod asking;
#[cfg(target_os = "macos")]
mod on_a_mac;
mod place;
mod reached;
mod running;
mod told;

pub use asking::ByTheApp;
pub use place::{app_holding, executable_of, is_nessas_server, SERVER_COPIES};
pub use reached::{reached_from, Reached};
pub use running::{run_if_asked, Asker};
pub use told::{answer, Answer, Ask};

pub const MESSAGES: &str = "--messages";
pub const MAY_READ: &str = "--may-read-messages";

pub const MOST_ANSWERED: u64 = 64 * 1024 * 1024;
pub const MOST_ASKED: u64 = 1024 * 1024;
pub const LONGEST: Duration = Duration::from_secs(20);
pub const LONGEST_SENDING: Duration = Duration::from_secs(65);
