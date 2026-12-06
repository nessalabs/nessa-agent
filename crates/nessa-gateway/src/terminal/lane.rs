//! The one writer for a terminal record.
//!
//! Helper messages, person actions, and settings changes are inputs on one
//! queue. The helper reader only enqueues. One input, including the inputs
//! it defers, finishes before the next input starts. Waiting for the helper
//! to become ready, or for an open or a close to be acknowledged, is not an
//! input: those waits run on the caller, because the acknowledgement is
//! itself an input.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::mpsc::Receiver;
use std::sync::Weak;

use super::hub::TerminalHub;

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
