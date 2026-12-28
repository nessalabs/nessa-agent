use super::*;
use nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock;

pub async fn open_session_manager(
    id: Option<SessionId>,
    storage: Arc<dyn SessionStorage>,
) -> SessionManager {
    SessionManager::open(id, storage, Arc::new(RuntimeMessageCommitClock::new()))
        .await
        .unwrap()
}
