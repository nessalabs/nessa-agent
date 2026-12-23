use std::sync::{Arc, Mutex, MutexGuard};

use nessa_auth::application::ports::PortFuture;

pub type StoreWork = Box<dyn FnOnce() + Send>;

pub type StoreRunner = fn(StoreWork) -> PortFuture<'static, (), StoreWorkLost>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreWorkLost;

pub(super) struct HeldStore<S> {
    held: Arc<Mutex<S>>,
    run: StoreRunner,
}

impl<S: Send + 'static> HeldStore<S> {
    pub(super) fn new(store: S, run: StoreRunner) -> Self {
        Self {
            held: Arc::new(Mutex::new(store)),
            run,
        }
    }

    pub(super) fn lock(&self) -> Result<MutexGuard<'_, S>, StoreWorkLost> {
        self.held.lock().map_err(|_| StoreWorkLost)
    }

    pub(super) async fn away<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut S) -> T + Send + 'static,
    ) -> Result<T, StoreWorkLost> {
        let (told, answer) = tokio::sync::oneshot::channel();
        let held = self.held.clone();
        (self.run)(Box::new(move || {
            let answer = held.lock().map(|mut store| work(&mut store));
            let _ = told.send(answer.map_err(|_| StoreWorkLost));
        }))
        .await?;
        answer.await.map_err(|_| StoreWorkLost)?
    }
}

#[cfg(test)]
#[path = "../../tests/installed_apps/store_work.rs"]
mod tests;
