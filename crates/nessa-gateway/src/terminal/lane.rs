//! The one writer for a terminal record.
//!
//! Helper messages, person actions, and settings changes are inputs on one
//! queue. The helper reader only enqueues. One input, including the helper
//! ask it makes and the inputs it defers, finishes before the next input
//! starts.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::mpsc::Receiver;
use std::sync::Weak;

use super::hub::TerminalHub;
use super::ports::TerminalHost;

thread_local! {
    static ON_LANE: Cell<bool> = const { Cell::new(false) };
    static READER: Cell<bool> = const { Cell::new(false) };
    static DEFER: RefCell<VecDeque<Job>> = RefCell::new(VecDeque::new());
}

pub(super) type Job = Box<dyn FnOnce(&TerminalHub) + Send>;

pub(super) fn on_this_thread() -> bool {
    ON_LANE.get()
}

pub(super) fn reader_thread() -> bool {
    READER.get()
}

pub(super) fn enter_reader() {
    READER.set(true);
}

pub(super) fn run(hub: Weak<TerminalHub>, rx: Receiver<Job>) {
    ON_LANE.set(true);
    while let Ok(job) = rx.recv() {
        let Some(hub) = hub.upgrade() else {
            break;
        };
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            job(&hub);
            drain(&hub);
        }));
    }
}

pub(super) fn defer(job: Job) {
    DEFER.with(|queue| queue.borrow_mut().push_back(job));
}

pub(super) fn drain(hub: &TerminalHub) {
    loop {
        let next = DEFER.with(|queue| queue.borrow_mut().pop_front());
        let Some(next) = next else {
            return;
        };
        next(hub);
    }
}

/// A host borrowed by a caller that waits until the lane finishes the input.
pub(super) struct Paused(*const (dyn TerminalHost + 'static));

// SAFETY: `resume_saved` keeps the host borrowed on the calling thread until
// the lane job returns, and that thread does not use the host during the wait.
// The lane is the only reader of the pointer.
unsafe impl Send for Paused {}

impl Paused {
    pub(super) fn new(host: &dyn TerminalHost) -> Self {
        let ptr = host as *const dyn TerminalHost;
        // SAFETY: the caller of `resume_saved` waits until the lane job returns.
        // The pointed-to host outlives that wait. The `'static` lifetime is the
        // bound the queue requires; it is not a claim that the host is static.
        Self(unsafe {
            std::mem::transmute::<*const (dyn TerminalHost + '_), *const (dyn TerminalHost + 'static)>(
                ptr,
            )
        })
    }

    pub(super) fn get(&self) -> &dyn TerminalHost {
        // SAFETY: paired with `new`. The caller still holds the host borrow.
        unsafe { &*self.0 }
    }
}
