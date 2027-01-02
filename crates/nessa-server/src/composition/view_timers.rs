use std::{path::Path, sync::Arc};

use nessa_conversation::application::ConversationService;
use nessa_deployment::application::{each_run, Scheduler};
use nessa_view_timers::application::ViewTimers;
use nessa_view_timers_store::{GatewayAlarms, SqlViewTimers};

pub(super) fn open(root: &Path) -> Option<Arc<ViewTimers>> {
    match SqlViewTimers::open(&root.join("view-timers.sqlite3")) {
        Ok(store) => {
            let alarms = Arc::new(GatewayAlarms::on_the_wall_clock());
            Some(ViewTimers::new(Arc::new(store), alarms))
        }
        Err(error) => {
            tracing::error!(
                ?error,
                "timers are off this run: the store could not be opened"
            );
            None
        }
    }
}

pub(super) fn run(scheduler: &dyn Scheduler, conversations: Option<&ConversationService>) {
    let timers = conversations.and_then(ConversationService::view_timers);
    if let Some(timers) = timers.cloned() {
        scheduler.keep(
            "view_timers",
            each_run(timers, |timers| async move { timers.keep_time().await }),
        );
    }
}
