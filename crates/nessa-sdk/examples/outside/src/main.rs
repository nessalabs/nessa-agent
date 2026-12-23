use nessa_sdk::application::agent_execution::sessions::{
    SessionManager, SessionStorage, StorageError,
};
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use nessa_sdk::infrastructure::session_storage::{RecordStorage, RuntimeMessageCommitClock};
use std::{error::Error, sync::Arc};

type Failure = Box<dyn Error + Send + Sync>;

async fn open(
    storage: &Arc<RecordStorage>,
    id: &SessionId,
) -> Result<SessionManager, StorageError> {
    SessionManager::open(
        Some(id.clone()),
        storage.clone(),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
}

async fn hold_and_reopen(storage: &Arc<RecordStorage>) -> Result<(), Failure> {
    let id = SessionId::new("outside-example")?;
    let held = open(storage, &id).await?;
    match open(storage, &id).await {
        Err(StorageError::Busy) => println!("a second owner of {} is refused", id.as_str()),
        Err(error) => return Err(error.into()),
        Ok(_) => return Err("two owners hold one session".into()),
    }
    drop(held);
    let again = open(storage, &id).await?;
    println!("session {} opened again", again.id().as_str());
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let folder = std::env::args_os()
        .nth(1)
        .ok_or("usage: outside-example <folder for the records>")?;
    let storage = Arc::new(RecordStorage::new(folder)?);
    storage.initialize().await?;
    let result = hold_and_reopen(&storage).await;
    storage.shutdown().await?;
    result
}
