//! The emit point, the runs that emit, and the sink port.
mod run;
mod sink;
mod telemetry;

pub use run::{blocking, spawn, OutsideCall, Run, Runs};
pub use sink::Sink;
pub use telemetry::{Telemetry, DEFAULT_CAPACITY};
