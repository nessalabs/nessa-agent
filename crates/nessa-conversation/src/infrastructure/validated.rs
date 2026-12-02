//! A validation kept for the exact input it looked at.
//!
//! A slot is one policy owner: a Drive grant, the remembered rule set, or the
//! directory rule set. It holds the input its policies were built from and
//! what validating them gave. The same input reuses that answer; any other
//! input is validated and replaces it, so a changed revision never reads the
//! old answer. Each answer is stored beside the input it was validated from,
//! so a slow validation that lands after a newer one costs the next lookup a
//! miss; `racing_revisions_never_answer_another_input` holds that.
//!
//! ```text
//! Empty      ──get(k)──▶ Held(k, v)    validate k
//! Held(k, v) ──get(k)──▶ Held(k, v)    reuse v
//! Held(k, v) ──get(j)──▶ Held(j, w)    j ≠ k: drop v, validate j
//! a new slot when full: every slot is dropped first
//! ```

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Mutex, MutexGuard, PoisonError};

const MAX_SLOTS: usize = 1024;

/// One validated answer per slot, for the input that slot last held.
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

    /// `slot`'s answer for `key`, validating only when the slot holds another.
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

#[cfg(test)]
#[path = "../../tests/conversation/validated.rs"]
mod tests;
