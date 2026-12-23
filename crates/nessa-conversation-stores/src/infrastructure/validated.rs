use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Mutex, MutexGuard, PoisonError};

const MAX_SLOTS: usize = 1024;

pub(crate) struct Validated<S, K, V> {
    slots: Mutex<HashMap<S, (K, V)>>,
    max: usize,
}

impl<S: Hash + Eq, K, V: Clone> Validated<S, K, V> {
    pub(crate) fn new() -> Self {
        Self::with_max(MAX_SLOTS)
    }

    fn with_max(max: usize) -> Self {
        Self {
            slots: Mutex::new(HashMap::new()),
            max,
        }
    }

    pub(crate) fn get<T, Q>(&self, slot: &T, key: &Q, validate: impl FnOnce() -> V) -> V
    where
        S: Borrow<T>,
        T: Hash + Eq + ToOwned<Owned = S> + ?Sized,
        K: Borrow<Q>,
        Q: Eq + ToOwned<Owned = K> + ?Sized,
    {
        if let Some((held, value)) = self.slots().get(slot) {
            if held.borrow() == key {
                return value.clone();
            }
        }
        let value = validate();
        let mut slots = self.slots();
        if slots.len() >= self.max && !slots.contains_key(slot) {
            slots.clear();
        }
        slots.insert(slot.to_owned(), (key.to_owned(), value.clone()));
        value
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<S, (K, V)>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/validated.rs"]
mod tests;
