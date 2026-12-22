mod library;
mod service;
mod wire;

pub use library::{StandInKeys, StandInMaker, StandInShelf, Told};
pub use service::{Fault, StandInPages, StandInService};
pub use wire::StandInWire;

use std::sync::{Mutex, MutexGuard, PoisonError};

fn hold<Value>(of: &Mutex<Value>) -> MutexGuard<'_, Value> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}
