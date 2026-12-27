pub mod ending;
pub mod error;
pub mod exit_code;
pub mod launch;
pub use nessa_gateway::core::local_timings;
#[cfg(unix)]
pub mod log_file;
pub mod logging;
#[cfg(unix)]
pub mod open_files;
#[cfg(target_os = "linux")]
pub mod process_memory;
pub mod restart;
pub mod self_restart;
pub mod shutdown;
pub mod startup_failure;

#[cfg(test)]
#[path = "../../tests/core/served_origin.rs"]
mod served_origin_tests;

pub use error::{
    Dataset, DatasetRefusal, MissingReceiverJournal, NativeFailure, RunError, ServeAndShutdown,
};
pub use launch::Launch;
pub use shutdown::{
    NativeShutdownFailure, Outcome, ReaderDrain, ServersOutcome, ShutdownFailure, ShutdownReport,
    ShutdownStage,
};
