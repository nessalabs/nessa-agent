#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod node_helper;
mod picture;
mod xcrun;

pub use node_helper::{NodeHelpers, SERVE_SIM_VERSION};
pub use xcrun::{Xcrun, POWER_TIME};

use std::{ffi::OsString, sync::Arc};

pub type ProgramEnv = Arc<dyn Fn() -> Vec<(OsString, OsString)> + Send + Sync>;
