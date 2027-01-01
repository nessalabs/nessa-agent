#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod installer;
mod mac;
mod models;
mod node_helper;
mod own_hand;
mod picture;
mod serve_sim;
mod start_screen;
mod xcode;
mod xcrun;

pub use installer::AppleInstaller;
pub use mac::OnThisMac;
pub use models::Models;
pub use node_helper::NodeHelpers;
pub use own_hand::OwnHand;
pub use serve_sim::{MakeArchives, ServeSim, SERVE_SIM_VERSION};
pub use xcode::Xcode;
pub use xcrun::{Xcrun, POWER_TIME, SETTLE_TIME, START_SCREEN_TIME};

use std::{ffi::OsString, future::Future, pin::Pin, sync::Arc};

pub type ProgramEnv =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Vec<(OsString, OsString)>> + Send>> + Send + Sync>;
