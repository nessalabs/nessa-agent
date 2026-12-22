use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;

#[derive(Default)]
pub(super) struct Rooms {
    known: Mutex<HashMap<String, String>>,
    moved: watch::Sender<u64>,
}

impl Rooms {
    fn known(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn entered(&self, page: &str, room: &str) {
        let before = self.known().insert(page.to_owned(), room.to_owned());
        if before.is_some_and(|before| before != room) {
            self.moved.send_modify(|times| *times += 1);
        }
    }

    pub(super) fn left(&self, page: &str) {
        self.known().remove(page);
    }

    pub(super) fn moved(&self) -> watch::Receiver<u64> {
        self.moved.subscribe()
    }
}
