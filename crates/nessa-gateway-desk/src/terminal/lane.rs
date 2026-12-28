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

#[cfg(unix)]
pub(super) fn enter_reader() {
    READER.set(true);
}

#[cfg(test)]
pub(crate) fn run_as_reader(body: impl FnOnce()) {
    READER.set(true);
    body();
    READER.set(false);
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

#[cfg(any(unix, test))]
#[must_use = "a lane wait is refused"]
pub(super) fn refuse_wait() -> Result<(), super::TerminalError> {
    if !on_this_thread() {
        return Ok(());
    }
    #[cfg(any(test, debug_assertions))]
    {
        panic!("a terminal lane job waited for the helper");
    }
    #[cfg(not(any(test, debug_assertions)))]
    {
        Err(super::TerminalError::Unavailable)
    }
}

pub(crate) const QUEUED_OUTPUT_CAP: usize = 4 * 48 * 1024;

#[derive(Clone)]
pub(super) struct LaneEngine {
    inner: std::sync::Arc<dyn super::ports::TerminalEngine>,
}

impl LaneEngine {
    pub(super) fn new(inner: std::sync::Arc<dyn super::ports::TerminalEngine>) -> Self {
        Self { inner }
    }

    pub(super) fn apply_frame(&self, epoch: u64, message: super::ipc::HelperMessage) {
        self.inner.apply_frame(epoch, message);
    }

    pub(super) fn is_current_frame(&self, epoch: u64) -> bool {
        self.inner.is_current_frame(epoch)
    }

    pub(super) fn acknowledge_resume_clear(&self, epoch: u64, id: String, token: u64) {
        self.inner.acknowledge_resume_clear(epoch, id, token);
    }

    pub(super) fn mark_saturated(&self, epoch: u64, id: &str, connection: u64, view: &str) {
        self.inner.mark_saturated(epoch, id, connection, view);
    }

    pub(super) fn retry_close(&self, id: &str) {
        self.inner.retry_close(id);
    }

    pub(super) fn note_inventory_applied(&self) {
        self.inner.note_inventory_applied();
    }

    pub(super) fn inventory(&self) -> Option<Vec<super::ipc::InventorySession>> {
        self.inner.inventory()
    }

    pub(super) fn omitted(&self) -> Vec<String> {
        self.inner.omitted()
    }

    pub(super) fn bind(
        &self,
        id: &str,
        events: std::sync::Arc<dyn super::ports::EngineEvents>,
    ) -> Result<Box<dyn super::ports::RunningTerminal>, super::TerminalError> {
        self.inner.bind(id, events)
    }
}
