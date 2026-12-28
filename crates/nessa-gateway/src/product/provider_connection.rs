use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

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

    pub(super) fn closes_under(
        self: &Arc<Self>,
        frame: &str,
        snapshot: Box<AccessSnapshot>,
    ) -> Option<Closing> {
        let mut open = self.open();
        if open.closes.contains_key(frame) {
            return None;
        }
        open.closes.insert(frame.to_owned(), snapshot);
        Some(Closing {
            connection: Arc::downgrade(self),
            frame: frame.to_owned(),
            answered: false,
        })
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

pub(super) struct Closing {
    connection: Weak<ProviderConnection>,
    frame: String,
    answered: bool,
}

impl Closing {
    pub(super) fn connection(&self) -> Weak<ProviderConnection> {
        self.connection.clone()
    }

    pub(super) fn answered(mut self) {
        self.answered = true;
    }
}

impl Drop for Closing {
    fn drop(&mut self) {
        if self.answered {
            return;
        }
        if let Some(connection) = self.connection.upgrade() {
            connection.closed_under(&self.frame);
        }
    }
}
