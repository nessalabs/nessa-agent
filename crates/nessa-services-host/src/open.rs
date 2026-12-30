use std::{ffi::OsString, path::Path, sync::Arc, time::Duration};

use nessa_agent_ports::agent_execution::search_path::LaunchSearchPath;
use nessa_services::application::Services;

use crate::{LogFiles, LoopbackPorts, ShepherdKeeper, SqlServices};

const OLD_GATEWAY_GOES_WITHIN: Duration = Duration::from_secs(10);

pub async fn open(
    namespace: &Path,
    environment: Vec<(OsString, OsString)>,
    search_path: Arc<dyn LaunchSearchPath>,
) -> Option<Services> {
    let opened = opened(&namespace.join("services"), environment, search_path).await;
    opened
        .inspect_err(|why| tracing::error!(%why, "services are off this run"))
        .ok()
}

async fn opened(
    root: &Path,
    environment: Vec<(OsString, OsString)>,
    search_path: Arc<dyn LaunchSearchPath>,
) -> Result<Services, String> {
    nessa_local_storage::create_directory(root).map_err(|error| error.to_string())?;
    let logs = LogFiles::new(root.join("logs"));
    let records = root.join("kept");
    let keeper = ShepherdKeeper::new(records, logs.clone(), environment, search_path)
        .map_err(|why| format!("{why:?}"))?;
    let store = SqlServices::open(&root.join("services.sqlite3"), OLD_GATEWAY_GOES_WITHIN)
        .await
        .map_err(|problem| problem.0)?;
    Services::open(
        Arc::new(keeper),
        Arc::new(store),
        Arc::new(LoopbackPorts),
        Arc::new(logs),
    )
    .await
    .map_err(|problem| problem.0)
}
