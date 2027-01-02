use nessa_timer::again::keep_running;
use std::{future::Future, pin::Pin};

pub type Job = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

pub type MakeJob = Box<dyn FnMut() -> Job + Send + 'static>;

pub trait Scheduler: Send + Sync {
    fn spawn(&self, name: &'static str, job: Job);

    fn keep(&self, name: &'static str, make: MakeJob) {
        self.spawn(
            name,
            Box::pin(keep_running(make, move |crash| {
                tracing::error!(
                    job = name,
                    reason = %crash.reason,
                    crashes_in_a_row = crash.in_a_row,
                    starts_again_ms = crash.wait.as_millis(),
                    "a background job crashed; it starts again"
                );
            })),
        );
    }
}

pub fn each_run<With, Run>(with: With, run: impl Fn(With) -> Run + Send + 'static) -> MakeJob
where
    With: Clone + Send + 'static,
    Run: Future<Output = ()> + Send + 'static,
{
    Box::new(move || Box::pin(run(with.clone())))
}
