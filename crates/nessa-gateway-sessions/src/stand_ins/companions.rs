use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use nessa_conversation::application::{Companion, CompanionKey};

use crate::companions::ChatCompanions;
use crate::door::Opened;
use crate::failed::Failed;

#[derive(Default)]
pub struct KeptCompanions(Mutex<Vec<Companion>>);

impl KeptCompanions {
    pub fn all(&self) -> Vec<Companion> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[async_trait]
impl ChatCompanions for KeptCompanions {
    async fn set(&self, _: Opened, companion: Companion) -> Result<bool, Failed> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.contains(&companion) {
            return Ok(false);
        }
        kept.retain(|one| one.key != companion.key);
        kept.push(companion);
        Ok(true)
    }

    async fn remove(&self, _: Opened, key: CompanionKey) -> Result<bool, Failed> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let before = kept.len();
        kept.retain(|one| one.key != key);
        Ok(kept.len() < before)
    }
}
