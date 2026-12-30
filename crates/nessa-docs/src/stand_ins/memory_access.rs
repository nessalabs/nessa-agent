use super::{Fault, Faults};
use crate::application::{AccessAsk, DocAccess};
use crate::domain::{Caller, DocId, PersonId};
use async_trait::async_trait;
use nessa_timer::WallClock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Default)]
pub struct MemoryAccess {
    pub faults: Faults,
    allowed: Arc<Mutex<HashMap<(DocId, PersonId), AccessAsk>>>,
}

impl MemoryAccess {
    pub fn allow(&self, doc: &DocId, person: &PersonId, most: Option<AccessAsk>) {
        let key = (doc.clone(), person.clone());
        let mut allowed = self.allowed.lock().unwrap_or_else(PoisonError::into_inner);
        match most {
            Some(most) => allowed.insert(key, most),
            None => allowed.remove(&key),
        };
    }
}

#[async_trait]
impl DocAccess for MemoryAccess {
    async fn may(&self, doc: &DocId, caller: &Caller, ask: AccessAsk) -> Option<bool> {
        if let Some(Fault::Offline | Fault::AnswerLost | Fault::Malformed) =
            self.faults.take().await
        {
            return None;
        }
        let allowed = self.allowed.lock().unwrap_or_else(PoisonError::into_inner);
        let most = allowed.get(&(doc.clone(), caller.author.person.clone()));
        Some(most.is_some_and(|most| *most == AccessAsk::Write || ask == AccessAsk::Read))
    }
}

#[derive(Clone, Default)]
pub struct ManualClock(Arc<AtomicU64>);

impl ManualClock {
    pub fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl WallClock for ManualClock {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}
