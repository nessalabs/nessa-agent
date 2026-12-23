//! What a host attached to its caller, kept by work the engine starts itself.
//!
//! ```text
//! caller's task ──current()──▶ CarriedContext ──enter(step)──▶ each step of the engine's own task
//! ```
//!
//! A task of its own starts without what the caller's task held, such as the id
//! a host logs under. A host that keeps such a thing implements [`HostContext`],
//! and the engine takes it along wherever it starts a task.
use std::{
    future::Future,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

/// Asked in the caller's task: what does it hold now?
///
/// Both traits are called while the engine works, sometimes with its own locks
/// held: they must not wait, call an Agent, or panic.
pub trait HostContext: Send + Sync {
    /// What the task that asks holds, to be entered later in another.
    fn current(&self) -> Arc<dyn CarriedContext>;
}

/// What one caller held.
pub trait CarriedContext: Send + Sync {
    /// Run `step` once, now, with it in place, and put back what was there.
    fn enter(&self, step: &mut dyn FnMut());
}

/// A host that attaches nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoHostContext;

impl HostContext for NoHostContext {
    fn current(&self) -> Arc<dyn CarriedContext> {
        Arc::new(Self)
    }
}

impl CarriedContext for NoHostContext {
    fn enter(&self, step: &mut dyn FnMut()) {
        step();
    }
}

/// `work`, with each of its steps, and its end when it is given up on, run
/// inside `context`.
pub fn carried<Work: Future>(
    context: Arc<dyn CarriedContext>,
    work: Work,
) -> impl Future<Output = Work::Output> {
    Carried {
        context,
        work: Some(Box::pin(work)),
    }
}

struct Carried<Work> {
    context: Arc<dyn CarriedContext>,
    work: Option<Pin<Box<Work>>>,
}

impl<Work: Future> Future for Carried<Work> {
    type Output = Work::Output;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let Self { context, work } = &mut *self;
        let work = work.as_mut().expect("work is there until it is dropped");
        let mut polled = None;
        context.enter(&mut || {
            if polled.is_none() {
                polled = Some(work.as_mut().poll(cx));
            }
        });
        polled.unwrap_or_else(|| work.as_mut().poll(cx))
    }
}

impl<Work> Drop for Carried<Work> {
    fn drop(&mut self) {
        let work = &mut self.work;
        self.context.enter(&mut || drop(work.take()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tokio::task::yield_now;

    #[derive(Default)]
    struct Steps {
        times: usize,
        inside: Mutex<bool>,
        entered: Mutex<usize>,
    }
    impl CarriedContext for Steps {
        fn enter(&self, step: &mut dyn FnMut()) {
            *self.entered.lock().unwrap() += 1;
            *self.inside.lock().unwrap() = true;
            (0..self.times).for_each(|_| step());
            *self.inside.lock().unwrap() = false;
        }
    }

    async fn three_steps(context: Arc<Steps>) -> Vec<bool> {
        let mut inside = Vec::new();
        for _ in 0..3 {
            inside.push(*context.inside.lock().unwrap());
            yield_now().await;
        }
        inside
    }

    async fn run(times: usize) -> (Vec<bool>, usize) {
        let context = Arc::new(Steps {
            times,
            ..Steps::default()
        });
        let inside = carried(context.clone(), three_steps(context.clone())).await;
        let entered = *context.entered.lock().unwrap();
        (inside, entered)
    }

    const FOUR_STEPS_AND_THE_END: usize = 5;

    #[tokio::test]
    async fn every_step_runs_inside_what_the_caller_held() {
        assert_eq!(run(1).await, (vec![true; 3], FOUR_STEPS_AND_THE_END));
    }

    #[test]
    fn work_that_is_given_up_on_ends_inside_what_the_caller_held() {
        struct Ends(Arc<Steps>, Arc<Mutex<Option<bool>>>);
        impl Drop for Ends {
            fn drop(&mut self) {
                *self.1.lock().unwrap() = Some(*self.0.inside.lock().unwrap());
            }
        }
        for times in 0..=2 {
            let context = Arc::new(Steps {
                times,
                ..Steps::default()
            });
            let ended = Arc::new(Mutex::new(None));
            let ends = Ends(context.clone(), ended.clone());
            drop(carried(context, async move { drop(ends) }));
            assert_eq!(*ended.lock().unwrap(), Some(times > 0));
        }
    }

    #[tokio::test]
    async fn a_step_runs_once_also_for_a_host_that_forgets_or_repeats_it() {
        assert_eq!(run(0).await, (vec![false; 3], FOUR_STEPS_AND_THE_END));
        assert_eq!(run(2).await, (vec![true; 3], FOUR_STEPS_AND_THE_END));
    }

    #[tokio::test]
    async fn a_host_without_a_context_only_runs_the_work() {
        assert_eq!(carried(NoHostContext.current(), async { 7 }).await, 7);
    }
}
