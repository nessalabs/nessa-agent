use std::collections::HashMap;
use std::future::Future;
use std::hash::Hash;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::oneshot;

type Waiting<T> = Vec<oneshot::Sender<T>>;

/// One run per key at a time, shared by everyone waiting when it starts
/// (`docs/state/services/gateway/change-listing.md`). A key present in the
/// map has a run going; its list is who waits for the next run.
pub struct Listings<K, T> {
    roots: Arc<Mutex<HashMap<K, Waiting<T>>>>,
}

impl<K, T> Default for Listings<K, T> {
    fn default() -> Self {
        Self {
            roots: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl<K, T> Listings<K, T>
where
    K: Clone + Eq + Hash + Send + 'static,
    T: Clone + Send + 'static,
{
    /// The answer of the first run of `key` that starts after this call.
    /// `None` when that run ended without an answer (it panicked).
    pub async fn join<F, Fut>(&self, key: K, run: F) -> Option<T>
    where
        F: Fn() -> Fut + Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
    {
        let (answer, answered) = oneshot::channel();
        let start = {
            let mut roots = self.roots.lock().unwrap_or_else(PoisonError::into_inner);
            match roots.get_mut(&key) {
                Some(waiting) => {
                    waiting.push(answer);
                    false
                }
                None => {
                    roots.insert(key.clone(), vec![answer]);
                    true
                }
            }
        };
        if start {
            tokio::spawn(drive(self.roots.clone(), key, run));
        }
        answered.await.ok()
    }
}

/// Takes the key's entry out of the map when its driver ends any way other
/// than finding nobody waiting, so a panic never leaves a key that looks
/// busy forever.
struct Running<K: Eq + Hash, T> {
    roots: Arc<Mutex<HashMap<K, Waiting<T>>>>,
    key: K,
    settled: bool,
}

impl<K: Eq + Hash, T> Drop for Running<K, T> {
    fn drop(&mut self) {
        if !self.settled {
            self.roots
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&self.key);
        }
    }
}

async fn drive<K, T, F, Fut>(roots: Arc<Mutex<HashMap<K, Waiting<T>>>>, key: K, run: F)
where
    K: Eq + Hash,
    T: Clone,
    F: Fn() -> Fut,
    Fut: Future<Output = T>,
{
    let mut running = Running {
        roots,
        key,
        settled: false,
    };
    loop {
        let joined = {
            let mut roots = running.roots.lock().unwrap_or_else(PoisonError::into_inner);
            let waiting = roots
                .get_mut(&running.key)
                .map(std::mem::take)
                .unwrap_or_default();
            if waiting.is_empty() {
                roots.remove(&running.key);
                running.settled = true;
                return;
            }
            waiting
        };
        let answer = run().await;
        for waiter in joined {
            let _ = waiter.send(answer.clone());
        }
    }
}

#[cfg(test)]
#[path = "../../tests/application/listings.rs"]
mod tests;
