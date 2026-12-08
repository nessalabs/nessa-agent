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
//! Without the `runtime` feature only [`wall_now`] and [`os`] are here: a crate
//! with no async runtime still reads the time through this module.
// This module is the clock: the only production code that calls what
// clippy.toml's `disallowed-methods` lists.
#![allow(clippy::disallowed_methods)]
#[cfg(feature = "runtime")]
use std::future::IntoFuture;
#[cfg(feature = "runtime")]
use std::time::Duration;
use std::time::SystemTime;

/// A moment on the runtime's clock.
#[cfg(feature = "runtime")]
pub use tokio::time::Instant;

/// A wait that ends at a deadline on the runtime's clock.
#[cfg(feature = "runtime")]
pub type Sleep = tokio::time::Sleep;

/// A future that gives up on its inner future at a deadline.
#[cfg(feature = "runtime")]
pub type Timeout<F> = tokio::time::Timeout<F>;

/// A stream of ticks on the runtime's clock.
#[cfg(feature = "runtime")]
pub type Interval = tokio::time::Interval;

/// The current moment on the runtime's clock.
#[cfg(feature = "runtime")]
pub fn now() -> Instant {
    Instant::now()
}

/// Resolves once `period` has passed on the runtime's clock.
#[cfg(feature = "runtime")]
pub fn sleep(period: Duration) -> Sleep {
    tokio::time::sleep(period)
}

/// Resolves once the runtime's clock reaches `deadline`.
#[cfg(feature = "runtime")]
pub fn sleep_until(deadline: Instant) -> Sleep {
    tokio::time::sleep_until(deadline)
}

/// Runs `fut` until `period` has passed on the runtime's clock.
#[cfg(feature = "runtime")]
pub fn timeout<F: IntoFuture>(period: Duration, fut: F) -> Timeout<F::IntoFuture> {
    tokio::time::timeout(period, fut)
}

/// Runs `fut` until the runtime's clock reaches `deadline`.
#[cfg(feature = "runtime")]
pub fn timeout_at<F: IntoFuture>(deadline: Instant, fut: F) -> Timeout<F::IntoFuture> {
    tokio::time::timeout_at(deadline, fut)
}

/// Ticks now and then every `period` on the runtime's clock.
#[cfg(feature = "runtime")]
pub fn interval(period: Duration) -> Interval {
    tokio::time::interval(period)
}

/// Ticks at `start` and then every `period` on the runtime's clock.
#[cfg(feature = "runtime")]
pub fn interval_at(start: Instant, period: Duration) -> Interval {
    tokio::time::interval_at(start, period)
}

/// The wall-clock time now.
pub fn wall_now() -> SystemTime {
    SystemTime::now()
}

/// The operating system's clock, for code on a thread no runtime drives (a
/// blocking poll loop, a process wait) and for `std` instants. It never
/// pauses, so a paused test cannot strand a thread waiting on it.
pub mod os {
    use std::time::{Duration, Instant};

    /// The current moment on the operating system's monotonic clock.
    pub fn now() -> Instant {
        Instant::now()
    }

    /// Blocks this thread for `period`.
    pub fn sleep(period: Duration) {
        std::thread::sleep(period)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The point of reading through here: a paused test moves the clock
    /// the code reads, and a wait on it ends without real time passing.
    #[tokio::test(start_paused = true)]
    async fn a_paused_test_moves_the_clock_code_reads() {
        let started = now();
        let real = os::now();
        sleep(Duration::from_secs(3600)).await;
        assert_eq!(now() - started, Duration::from_secs(3600));
        assert!(real.elapsed() < Duration::from_secs(60));
        sleep_until(now() + Duration::from_secs(1)).await;
        assert_eq!(now() - started, Duration::from_secs(3601));
    }

    #[tokio::test(start_paused = true)]
    async fn timeout_and_interval_move_with_a_paused_clock() {
        let started = now();
        let real = os::now();
        let expired = timeout(Duration::from_secs(600), std::future::pending::<()>()).await;
        assert!(expired.is_err());
        assert_eq!(now() - started, Duration::from_secs(600));
        let finished = timeout_at(now() + Duration::from_secs(5), async { 7 }).await;
        assert_eq!(finished, Ok(7));
        let mut ticks = interval(Duration::from_secs(60));
        ticks.tick().await;
        ticks.tick().await;
        assert_eq!(now() - started, Duration::from_secs(660));
        let mut later = interval_at(now() + Duration::from_secs(30), Duration::from_secs(30));
        later.tick().await;
        later.tick().await;
        assert_eq!(now() - started, Duration::from_secs(720));
        assert!(real.elapsed() < Duration::from_secs(60));
    }
}
