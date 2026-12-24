use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use nessa_auth::application::ports::AccessSnapshot;

use crate::providers::slot_pages::SlotPages;

#[derive(Default)]
struct Open {
    ended: bool,
    pages: SlotPages,
    closes: HashMap<String, Box<AccessSnapshot>>,
}

#[derive(Default)]
pub(crate) struct ProviderConnection(Mutex<Open>);

impl ProviderConnection {
    fn open(&self) -> MutexGuard<'_, Open> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn pages<T>(&self, step: impl FnOnce(&mut SlotPages) -> T) -> T {
        step(&mut self.open().pages)
    }

    pub(super) fn is_open(&self) -> bool {
        !self.open().ended
    }

    pub(super) fn closes_under(&self, frame: &str, snapshot: Box<AccessSnapshot>) {
        self.open().closes.insert(frame.to_owned(), snapshot);
    }

    pub(super) fn closed_under(&self, frame: &str) -> Option<Box<AccessSnapshot>> {
        self.open().closes.remove(frame)
    }

    pub(super) fn end(&self) {
        let mut open = self.open();
        open.ended = true;
        open.pages.end();
        open.closes.clear();
    }
}
