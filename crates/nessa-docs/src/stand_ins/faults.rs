use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::Semaphore;

#[derive(Clone)]
pub enum Fault {
    Offline,
    AnswerLost,
    Malformed,
    Slow(Arc<Semaphore>),
}

#[derive(Clone, Default)]
pub struct Faults {
    next: Arc<Mutex<VecDeque<Fault>>>,
}

impl Faults {
    pub fn push(&self, fault: Fault) {
        self.lock().push_back(fault);
    }

    pub fn clear(&self) {
        self.lock().clear();
    }

    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    pub(super) async fn take(&self) -> Option<Fault> {
        let fault = self.lock().pop_front();
        if let Some(Fault::Slow(gate)) = fault {
            if let Ok(permit) = gate.acquire().await {
                permit.forget();
            }
            return None;
        }
        fault
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<Fault>> {
        self.next.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
