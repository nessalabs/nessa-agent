//! Work done again after it fails, each time a little later.
//!
//! [`keep_running`] is for work that runs for as long as the process does: a
//! panic ends one run, and the next one starts after a wait. [`until_done`] is
//! for work that has to succeed once. Both wait [`wait_after`] the failures in
//! a row, on [`clock`], and both end when they are dropped.
use crate::clock;
use std::{
    any::Any,
    future::{poll_fn, Future},
    mem,
    panic::{catch_unwind, AssertUnwindSafe},
    pin::pin,
    task::Poll,
    time::Duration,
};

/// The wait after the first failure.
pub const FIRST_WAIT: Duration = Duration::from_secs(1);

/// The longest wait between two tries. A run that lasts this long also counts
/// as healthy, so a crash after it is a first failure again.
pub const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// How long to wait after `failures` in a row: [`FIRST_WAIT`], then twice as
/// long for each one more, up to [`LONGEST_WAIT`].
pub fn wait_after(failures: u32) -> Duration {
    2_u32
        .checked_pow(failures.saturating_sub(1))
        .and_then(|times| FIRST_WAIT.checked_mul(times))
        .map_or(LONGEST_WAIT, |wait| wait.min(LONGEST_WAIT))
}

/// One failure, and what happens next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed<Reason> {
    /// Why it failed.
    pub reason: Reason,
    /// How many failures in a row this makes.
    pub in_a_row: u32,
    /// How long until the next try starts.
    pub wait: Duration,
}

/// What a panic said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crash(String);

impl std::fmt::Display for Crash {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Crash {
    fn from_payload(payload: Box<dyn Any + Send>) -> Self {
        let payload = match payload.downcast::<String>() {
            Ok(words) => return Self(*words),
            Err(payload) => payload,
        };
        match payload.downcast::<&'static str>() {
            Ok(words) => Self((*words).to_owned()),
            Err(payload) => {
                mem::forget(payload);
                Self("a panic without words".to_owned())
            }
        }
    }
}

/// Run what `make` makes, and after each panic make and run it again. Ends when
/// a run ends by itself.
///
/// `crashed` hears of every panic before the wait for the next run starts. What
/// a run held is dropped with it, so `make` hands each run its own handles.
pub async fn keep_running<Work: Future<Output = ()>>(
    mut make: impl FnMut() -> Work,
    mut crashed: impl FnMut(Failed<Crash>),
) {
    let mut in_a_row = 0_u32;
    loop {
        let started = clock::now();
        let Err(reason) = contained(async { make().await }).await else {
            return;
        };
        if clock::now().saturating_duration_since(started) >= LONGEST_WAIT {
            in_a_row = 0;
        }
        in_a_row = in_a_row.saturating_add(1);
        let wait = wait_after(in_a_row);
        crashed(Failed {
            reason,
            in_a_row,
            wait,
        });
        clock::sleep(wait).await;
    }
}

/// Try `attempt` until it succeeds, and return what it then answered.
///
/// `failed` hears of every error before the wait for the next try starts.
pub async fn until_done<Done, Error, Work: Future<Output = Result<Done, Error>>>(
    mut attempt: impl FnMut() -> Work,
    mut failed: impl FnMut(Failed<Error>),
) -> Done {
    let mut in_a_row = 0_u32;
    loop {
        let reason = match attempt().await {
            Ok(done) => return done,
            Err(reason) => reason,
        };
        in_a_row = in_a_row.saturating_add(1);
        let wait = wait_after(in_a_row);
        failed(Failed {
            reason,
            in_a_row,
            wait,
        });
        clock::sleep(wait).await;
    }
}

/// Run `work` to its end. A panic in it ends only it, and becomes an error.
///
/// For one item of many, so that a crash on it doesn't end the work on the rest.
pub async fn contained<Work: Future>(work: Work) -> Result<Work::Output, Crash> {
    let mut work = pin!(work);
    poll_fn(
        |context| match catch_unwind(AssertUnwindSafe(|| work.as_mut().poll(context))) {
            Ok(Poll::Ready(output)) => Poll::Ready(Ok(output)),
            Ok(Poll::Pending) => Poll::Pending,
            Err(payload) => Poll::Ready(Err(Crash::from_payload(payload))),
        },
    )
    .await
}

#[cfg(test)]
mod tests;
