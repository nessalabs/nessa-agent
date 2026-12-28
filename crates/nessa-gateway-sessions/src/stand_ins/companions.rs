use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_conversation::application::{Companion, CompanionKey, PlacedCompanion};

use crate::companions::{ChatCompanions, CompanionFailed};
use crate::door::Opened;

#[derive(Default)]
pub struct KeptCompanions {
    kept: Mutex<Vec<Companion>>,
    refuses: bool,
}

impl KeptCompanions {
    pub fn refusing() -> Self {
        Self {
            refuses: true,
            ..Self::default()
        }
    }

    fn admitted(&self) -> Result<MutexGuard<'_, Vec<Companion>>, CompanionFailed> {
        if self.refuses {
            return Err(CompanionFailed::NotAllowed);
        }
        Ok(self.kept.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn all(&self) -> Vec<Companion> {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[async_trait]
impl ChatCompanions for KeptCompanions {
    async fn set(&self, _: Opened, placed: PlacedCompanion) -> Result<bool, CompanionFailed> {
        let mut kept = self.admitted()?;
        if kept.contains(&placed.companion) {
            return Ok(false);
        }
        kept.retain(|one| one.key != placed.companion.key);
        kept.push(placed.companion);
        Ok(true)
    }

    async fn remove(
        &self,
        _: Opened,
        key: CompanionKey,
        at: Option<String>,
    ) -> Result<bool, CompanionFailed> {
        let mut kept = self.admitted()?;
        let before = kept.len();
        kept.retain(|one| one.key != key || (at.is_some() && one.words.at != at));
        Ok(kept.len() < before)
    }
}
