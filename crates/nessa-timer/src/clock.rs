//! The one place a process reads the time or waits for it, for code that is
//! not handed a [`Timer`](crate::Timer).
//!
//! Async code reads and waits on tokio's clock, so a test that pauses tokio
//! time (`#[tokio::test(start_paused = true)]`) moves every deadline the code
//! under test measures, instead of waiting for them on the wall. Outside a
//! paused test it is the same monotonic clock `std` reads.
//!
//! Code on a thread of its own, which no runtime drives, reads and waits on
//! [`os`]: a paused runtime clock would never move for it. So does code that
//! keeps a `std` instant to compare with one a library hands back.
//!
//! The wall clock ([`wall_now`]) is for timestamps people read and records
//! keep, never for measuring a wait.
//!
//! [`Sleep`], [`Timeout`], [`Interval`] and [`Elapsed`] are this module's own
//! types in every build. With the `sim-clock` feature an eval world can warp
//! them forward ([`sim`]); without it they are tokio's waits underneath.
//!
//! Without the `runtime` feature only [`wall_now`] and [`os`] are here: a crate
//! with no async runtime still reads the time through this module.
// This module is the clock: the only production code that calls what
// clippy.toml's `disallowed-methods` lists.
use std::time::SystemTime;
#[cfg(feature = "runtime")]
use std::{
    future::{Future, IntoFuture},
    pin::Pin,
    task::{ready, Context, Poll},
    time::Duration,
};
/// A moment on the runtime's clock.
#[cfg(feature = "runtime")]
pub use tokio::time::Instant;

#[cfg(feature = "runtime")]
pub use tokio::time::MissedTickBehavior;

#[cfg(feature = "runtime")]
pin_project_lite::pin_project! {
    /// A wait that ends at a deadline on the clock.
    #[derive(Debug)]
    #[must_use = "a sleep does nothing unless it is awaited"]
    pub struct Sleep {
        #[pin]
        inner: tokio::time::Sleep,
        deadline: Instant,
        armed: Armed,
    }
}

#[cfg(feature = "sim-clock")]
type Armed = sim::Armed;

#[cfg(all(feature = "runtime", not(feature = "sim-clock")))]
type Armed = ();

#[cfg(feature = "runtime")]
impl Sleep {
    #[allow(clippy::disallowed_methods)]
    fn until(deadline: Instant) -> Self {
        #[cfg(feature = "sim-clock")]
        {
            let armed = sim::Armed::new();
            Self {
                inner: tokio::time::sleep_until(armed.real_deadline(deadline)),
                deadline,
                armed,
            }
        }
        #[cfg(not(feature = "sim-clock"))]
        Self {
            inner: tokio::time::sleep_until(deadline),
            deadline,
            armed: (),
        }
    }

    /// The deadline this sleep was asked to end at.
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Whether the deadline has been reached.
    pub fn is_elapsed(&self) -> bool {
        #[cfg(feature = "sim-clock")]
        {
            self.inner.is_elapsed() || now() >= later(self.deadline, self.armed.stretch())
        }
        #[cfg(not(feature = "sim-clock"))]
        self.inner.is_elapsed()
    }

    /// Ends this sleep at `deadline` instead.
    pub fn reset(self: Pin<&mut Self>, deadline: Instant) {
        let this = self.project();
        *this.deadline = deadline;
        #[cfg(feature = "sim-clock")]
        {
            *this.armed = sim::Armed::new();
            this.inner.reset(this.armed.real_deadline(deadline));
        }
        #[cfg(not(feature = "sim-clock"))]
        this.inner.reset(deadline);
    }
}

#[cfg(feature = "runtime")]
impl Future for Sleep {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        #[cfg(feature = "sim-clock")]
        {
            let mut this = self.project();
            while this.armed.warped(context) {
                let real = this.armed.real_deadline(*this.deadline);
                this.inner.as_mut().reset(real);
            }
            this.inner.poll(context)
        }
        #[cfg(not(feature = "sim-clock"))]
        self.project().inner.poll(context)
    }
}

/// A deadline passed before the future it bounded finished.
#[cfg(feature = "runtime")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elapsed(());

#[cfg(feature = "runtime")]
impl std::fmt::Display for Elapsed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("deadline has elapsed")
    }
}

#[cfg(feature = "runtime")]
impl std::error::Error for Elapsed {}

#[cfg(feature = "runtime")]
impl From<Elapsed> for std::io::Error {
    fn from(_: Elapsed) -> Self {
        std::io::ErrorKind::TimedOut.into()
    }
}

#[cfg(feature = "runtime")]
pin_project_lite::pin_project! {
    /// A future that gives up on its inner future at a deadline.
    #[must_use = "a timeout does nothing unless it is awaited"]
    pub struct Timeout<F> {
        #[pin]
        value: F,
        #[pin]
        delay: tokio::task::Unconstrained<Sleep>,
    }
}

#[cfg(feature = "runtime")]
impl<F: std::fmt::Debug> std::fmt::Debug for Timeout<F> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Timeout")
            .field("value", &self.value)
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "runtime")]
impl<F> Timeout<F> {
    /// The future this bounds.
    pub fn get_ref(&self) -> &F {
        &self.value
    }

    /// The future this bounds.
    pub fn get_mut(&mut self) -> &mut F {
        &mut self.value
    }

    /// The future this bounds, without its deadline.
    pub fn into_inner(self) -> F {
        self.value
    }
}

#[cfg(feature = "runtime")]
impl<F: Future> Future for Timeout<F> {
    type Output = Result<F::Output, Elapsed>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.project();
        if let Poll::Ready(value) = this.value.poll(context) {
            return Poll::Ready(Ok(value));
        }
        match this.delay.poll(context) {
            Poll::Ready(()) => Poll::Ready(Err(Elapsed(()))),
            Poll::Pending => Poll::Pending,
        }
    }
}

/// A stream of ticks on the clock.
#[cfg(feature = "runtime")]
#[derive(Debug)]
pub struct Interval {
    delay: Pin<Box<Sleep>>,
    period: Duration,
    missed: MissedTickBehavior,
    offset: Duration,
}

#[cfg(feature = "runtime")]
pub(crate) fn later(from: Instant, by: Duration) -> Instant {
    from.checked_add(by).unwrap_or_else(|| from + FAR)
}

#[cfg(feature = "runtime")]
const FAR: Duration = Duration::from_secs(86_400 * 365 * 30);

#[cfg(feature = "runtime")]
fn monotonic_offset() -> Duration {
    #[cfg(feature = "sim-clock")]
    {
        sim::offsets().monotonic
    }
    #[cfg(not(feature = "sim-clock"))]
    Duration::ZERO
}

#[cfg(feature = "runtime")]
const LATE: Duration = Duration::from_millis(5);

#[cfg(feature = "runtime")]
impl Interval {
    fn starting(start: Instant, period: Duration) -> Self {
        assert!(period > Duration::ZERO, "`period` must be non-zero.");
        Self {
            delay: Box::pin(Sleep::until(start)),
            period,
            missed: MissedTickBehavior::Burst,
            offset: monotonic_offset(),
        }
    }

    /// Resolves at the next tick, with the moment it was due.
    pub async fn tick(&mut self) -> Instant {
        std::future::poll_fn(|context| self.poll_tick(context)).await
    }

    /// Polls for the next tick, with the moment it was due.
    pub fn poll_tick(&mut self, context: &mut Context<'_>) -> Poll<Instant> {
        ready!(self.delay.as_mut().poll(context));
        let due = self.delay.deadline();
        let now = now();
        let offset = monotonic_offset();
        let warped = offset > self.offset;
        let next = if now.saturating_duration_since(due) > LATE {
            self.after_missed(due, now, warped)
        } else {
            due + self.period
        };
        self.offset = offset;
        self.delay.as_mut().reset(next);
        Poll::Ready(due)
    }

    fn after_missed(&self, due: Instant, now: Instant, warped: bool) -> Instant {
        let skip = || {
            let behind = now.saturating_duration_since(due).as_nanos();
            let into = behind % self.period.as_nanos();
            now + self.period - Duration::from_nanos(u64::try_from(into).unwrap_or(0))
        };
        match self.missed {
            MissedTickBehavior::Delay => now + self.period,
            MissedTickBehavior::Skip => skip(),
            MissedTickBehavior::Burst if warped => skip(),
            MissedTickBehavior::Burst => due + self.period,
        }
    }

    /// Ticks next one period from now.
    pub fn reset(&mut self) {
        self.reset_at(later(now(), self.period));
    }

    /// Ticks next at once.
    pub fn reset_immediately(&mut self) {
        self.reset_at(now());
    }

    /// Ticks next `after` from now.
    pub fn reset_after(&mut self, after: Duration) {
        self.reset_at(later(now(), after));
    }

    /// Ticks next at `deadline`.
    pub fn reset_at(&mut self, deadline: Instant) {
        self.offset = monotonic_offset();
        self.delay.as_mut().reset(deadline);
    }

    /// What it does when ticks are missed.
    pub fn missed_tick_behavior(&self) -> MissedTickBehavior {
        self.missed
    }

    /// Sets what it does when ticks are missed.
    pub fn set_missed_tick_behavior(&mut self, behavior: MissedTickBehavior) {
        self.missed = behavior;
    }

    /// The time between ticks.
    pub fn period(&self) -> Duration {
        self.period
    }
}

/// The current moment on the runtime's clock.
#[cfg(feature = "runtime")]
#[allow(clippy::disallowed_methods)]
pub fn now() -> Instant {
    #[cfg(feature = "sim-clock")]
    {
        Instant::now() + sim::offsets().monotonic
    }
    #[cfg(not(feature = "sim-clock"))]
    Instant::now()
}

/// Resolves once `period` has passed on the runtime's clock.
#[cfg(feature = "runtime")]
pub fn sleep(period: Duration) -> Sleep {
    Sleep::until(later(now(), period))
}

/// Resolves once the runtime's clock reaches `deadline`.
#[cfg(feature = "runtime")]
pub fn sleep_until(deadline: Instant) -> Sleep {
    Sleep::until(deadline)
}

/// Runs `fut` until `period` has passed on the runtime's clock.
#[cfg(feature = "runtime")]
pub fn timeout<F: IntoFuture>(period: Duration, fut: F) -> Timeout<F::IntoFuture> {
    timeout_at(later(now(), period), fut)
}

/// Runs `fut` until the runtime's clock reaches `deadline`.
#[cfg(feature = "runtime")]
pub fn timeout_at<F: IntoFuture>(deadline: Instant, fut: F) -> Timeout<F::IntoFuture> {
    Timeout {
        value: fut.into_future(),
        delay: tokio::task::unconstrained(Sleep::until(deadline)),
    }
}

/// Ticks now and then every `period` on the runtime's clock.
///
/// # Panics
/// `period` is zero.
#[cfg(feature = "runtime")]
pub fn interval(period: Duration) -> Interval {
    Interval::starting(now(), period)
}

/// Ticks at `start` and then every `period` on the runtime's clock.
///
/// # Panics
/// `period` is zero.
#[cfg(feature = "runtime")]
pub fn interval_at(start: Instant, period: Duration) -> Interval {
    Interval::starting(start, period)
}

/// The wall-clock time now.
#[allow(clippy::disallowed_methods)]
pub fn wall_now() -> SystemTime {
    #[cfg(feature = "sim-clock")]
    {
        SystemTime::now() + sim::offsets().wall
    }
    #[cfg(not(feature = "sim-clock"))]
    SystemTime::now()
}

/// The operating system's clock, for code on a thread no runtime drives (a
/// blocking poll loop, a process wait) and for `std` instants. It never
/// pauses, so a paused test cannot strand a thread waiting on it. A sim
/// clock's warps do not move it.
pub mod os {
    use std::time::{Duration, Instant};

    /// The current moment on the operating system's monotonic clock.
    #[allow(clippy::disallowed_methods)]
    pub fn now() -> Instant {
        Instant::now()
    }

    /// Blocks this thread for `period`.
    #[allow(clippy::disallowed_methods)]
    pub fn sleep(period: Duration) {
        std::thread::sleep(period)
    }
}

#[cfg(feature = "sim-clock")]
pub mod sim;

#[cfg(test)]
mod tests;
