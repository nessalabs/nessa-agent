mod box_machines;
mod key_sign_ins;

use self::{box_machines::BoxMachines, key_sign_ins::KeySignIns};
use crate::{
    conversation::application::{ConversationRepository, OtherMachines},
    core::RunError,
    limits::ThreadLimits,
};
use async_trait::async_trait;
use nessa_away::{
    application::{AwaySettings, Aways, ThreadStands, Threads},
    domain::AwayError,
    infrastructure::{AwayThreads, Carrier, FileAwayAudit, FileAwayRecords, GitWorktrees},
};
use nessa_gateway_machines::{
    away_keys::application::AwayKeys, workspaces::application::CloudBoxes,
};
use nessa_session_view::domain::ConversationId;
use std::{path::Path, sync::Arc, time::Duration};

const LONGEST_LOOK: Duration = Duration::from_secs(30);

pub(super) fn compose(
    namespace: &Path,
    boxes: Arc<CloudBoxes>,
    keys: Arc<AwayKeys>,
    limits: ThreadLimits,
) -> Result<Arc<Aways>, RunError> {
    let root = namespace.join("away-threads");
    let mut settings = AwaySettings::new(root.join("folders"), limits.machines);
    settings.idle = limits.machine_idle;
    settings.look_every = limits
        .machine_idle
        .clamp(Duration::from_secs(1), LONGEST_LOOK);
    let carrier =
        Carrier::new(root.join("moves")).map_err(|error| RunError::Agent(error.to_string()))?;
    Ok(Arc::new(Aways::new(
        Arc::new(BoxMachines::new(boxes)),
        Arc::new(KeySignIns::new(keys)),
        Arc::new(carrier),
        Arc::new(GitWorktrees::default()),
        Arc::new(FileAwayRecords::new(root.join("records"))),
        Arc::new(FileAwayAudit::new(namespace.join("away-threads-audit"))),
        settings,
    )))
}

pub(super) fn other_machines(aways: &Arc<Aways>) -> Arc<dyn OtherMachines> {
    Arc::new(AwayThreads::new(aways.clone()))
}

pub(super) struct SavedThreads(pub Arc<dyn ConversationRepository>);

#[async_trait]
impl Threads for SavedThreads {
    async fn stands(&self, thread: &str) -> Result<ThreadStands, AwayError> {
        let unread = |error: String| AwayError::Record(error);
        let id = ConversationId::new(thread).map_err(|error| unread(format!("{error:?}")))?;
        let saved = self
            .0
            .load(&id)
            .await
            .map_err(|error| unread(error.to_string()))?;
        let Some(saved) = saved else {
            return Ok(ThreadStands::NeverMade);
        };
        if saved.deletion().is_some() {
            return Ok(ThreadStands::Deleted);
        }
        let closed = self
            .0
            .thread_closed(&id)
            .await
            .map_err(|error| unread(error.to_string()))?;
        Ok(if closed {
            ThreadStands::Closed
        } else {
            ThreadStands::Open
        })
    }
}
