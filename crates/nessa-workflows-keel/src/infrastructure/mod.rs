mod keel;
mod scripts;
mod sql;

use std::{future::Future, pin::Pin};

pub use keel::{KeelEngine, KeelTimes};
pub use nessa_alarms::WallClock;
pub use scripts::{run_workflow_script, ProcessScripts, ScriptLimits, SCRIPT_COMMAND};
pub use sql::{SqlWorkflows, WorkflowDatabase};

pub fn in_background(work: Pin<Box<dyn Future<Output = ()> + Send>>) {
    tokio::spawn(nessa_telemetry::background("workflows", work));
}
