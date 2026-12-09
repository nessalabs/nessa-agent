//! The sim clock an eval world warps: one monotonic and one wall offset per
//! process, raised by [`apply`] and never lowered, and seeded jitter that only
//! lengthens a wait.
use std::{
    future::Future,
    pin::Pin,
    sync::{
        atomic::{AtomicU64, Ordering},
        LazyLock, Mutex,
    },
    task::Context,
    time::Duration,
};
use tokio::{sync::watch, time::Instant};

/// How far this process's clocks are ahead of the real ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offsets {
    /// Added to `now()` and to every wait.
    pub monotonic: Duration,
    /// Added to `wall_now()`.
    pub wall: Duration,
}

/// A seeded stretch of every wait, at most `max`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Jitter {
    /// What the stretches are drawn from.
    pub seed: u64,
    /// The longest stretch.
    pub max: Duration,
}

static OFFSETS: LazyLock<watch::Sender<Offsets>> =
    LazyLock::new(|| watch::Sender::new(Offsets::default()));

static JITTER: Mutex<Option<Jitter>> = Mutex::new(None);

static DRAWS: AtomicU64 = AtomicU64::new(0);

/// This process's offsets now.
pub fn offsets() -> Offsets {
    *OFFSETS.borrow()
}

/// Raises each offset to `totals` where that is ahead; an offset never goes
/// back. Every wait re-arms for the new offsets.
pub fn apply(totals: Offsets) {
    OFFSETS.send_if_modified(|current| {
        let raised = Offsets {
            monotonic: current.monotonic.max(totals.monotonic),
            wall: current.wall.max(totals.wall),
        };
        let changed = raised != *current;
        *current = raised;
        changed
    });
}

/// Stretches every wait armed from now on by a draw from `jitter`, or by
/// nothing.
pub fn set_jitter(jitter: Option<Jitter>) {
    *JITTER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = jitter;
}

/// The stretch of the `draw`th wait under `jitter`: from zero to `max`.
pub fn stretch(jitter: Jitter, draw: u64) -> Duration {
    let millis = u64::try_from(jitter.max.as_millis()).unwrap_or(u64::MAX - 1);
    if millis == 0 {
        return Duration::ZERO;
    }
    Duration::from_millis(mix(jitter.seed ^ mix(draw)) % (millis + 1))
}

fn mix(value: u64) -> u64 {
    let mut mixed = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}

fn next_stretch() -> Duration {
    let jitter = *JITTER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match jitter {
        Some(jitter) => stretch(jitter, DRAWS.fetch_add(1, Ordering::Relaxed)),
        None => Duration::ZERO,
    }
}

type Change = Pin<Box<dyn Future<Output = ()> + Send + Sync>>;

/// One wait's subscription to warps, the offset it is armed with, and its
/// stretch.
pub struct Armed {
    change: Change,
    used: Duration,
    stretch: Duration,
}

impl std::fmt::Debug for Armed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Armed")
            .field("used", &self.used)
            .field("stretch", &self.stretch)
            .finish()
    }
}

fn subscribed() -> (Change, Duration) {
    let mut receiver = OFFSETS.subscribe();
    let used = receiver.borrow_and_update().monotonic;
    let change: Change = Box::pin(async move {
        if receiver.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    });
    (change, used)
}

impl Armed {
    pub(crate) fn new() -> Self {
        let (change, used) = subscribed();
        Self {
            change,
            used,
            stretch: next_stretch(),
        }
    }

    pub(crate) fn stretch(&self) -> Duration {
        self.stretch
    }

    #[allow(clippy::disallowed_methods)]
    pub(crate) fn real_deadline(&self, deadline: Instant) -> Instant {
        super::later(deadline, self.stretch)
            .checked_sub(self.used)
            .unwrap_or_else(Instant::now)
    }

    pub(crate) fn warped(&mut self, context: &mut Context<'_>) -> bool {
        if self.change.as_mut().poll(context).is_pending() {
            return false;
        }
        let (change, used) = subscribed();
        self.change = change;
        self.used = used;
        true
    }
}
