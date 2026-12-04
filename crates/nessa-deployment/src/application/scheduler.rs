use std::{future::Future, pin::Pin};

/// Background work of one leader term.
pub type Job = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// Runs the leader's boot sweeps and loops (retries, scheduled messages,
/// parking, auto-picks). Only a leader schedules, and every job ends with
/// its term, so no loop outlives the epoch it decided under.
///
/// In a process this is a set of tasks; a serverless adapter would use alarms.
pub trait Scheduler: Send + Sync {
    /// Run `job` until it finishes or the term ends. A job handed in after the
    /// term ended never runs.
    fn spawn(&self, name: &'static str, job: Job);
}
