mod handlers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{SessionsAddWork, SessionsGetWork, SessionsUndoWork};
use nessa_conversation::application::{WorkChange, WorkOutcome, WorkStanding};
use nessa_gateway_frame::Routes;

use crate::door::{ChatDoor, Opened};
use crate::failed::Failed;

pub const MOST_FILES: usize = 100;

#[async_trait]
pub trait ChatWork: Send + Sync {
    async fn standing(&self, chat: Opened) -> Result<Option<WorkStanding>, Failed>;

    async fn change(&self, chat: Opened, change: WorkChange) -> Result<WorkOutcome, Failed>;
}

pub struct ChatWorkArea {
    pub door: Arc<dyn ChatDoor>,
    pub work: Arc<dyn ChatWork>,
}

impl ChatWorkArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionsGetWork, _>(&area)
            .on::<SessionsAddWork, _>(&area)
            .on::<SessionsUndoWork, _>(&area)
    }
}
