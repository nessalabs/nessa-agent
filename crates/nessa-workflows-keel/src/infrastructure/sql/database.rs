use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::UNIX_EPOCH,
};

use nessa_local_database::{
    open,
    rusqlite::{Connection, Transaction, TransactionBehavior},
    OpenError, Schema,
};
use nessa_timer::clock;
use tokio::sync::watch;

use nessa_workflows::application::StoreProblem;

const SCHEMA: &str = include_str!("schema.sql");

#[derive(Clone)]
pub struct WorkflowDatabase {
    connection: Arc<Mutex<Connection>>,
    after_each_write: Arc<dyn Fn() + Send + Sync>,
    writes: watch::Sender<u64>,
}

pub fn unavailable(problem: impl std::fmt::Display) -> StoreProblem {
    StoreProblem::Unavailable(problem.to_string())
}

pub fn now_ms() -> u64 {
    let since = clock::wall_now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

impl WorkflowDatabase {
    pub fn open(file: &Path) -> Result<Self, OpenError> {
        Self::open_watched(file, Arc::new(|| {}))
    }

    pub fn open_watched(
        file: &Path,
        after_each_write: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, OpenError> {
        let connection = open(file, &Schema::new(SCHEMA)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            after_each_write,
            writes: watch::Sender::new(0),
        })
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.writes.subscribe()
    }

    pub async fn write<Out: Send + 'static>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<Out, StoreProblem> + Send + 'static,
    ) -> Result<Out, StoreProblem> {
        let (connection, written_once) = (self.connection.clone(), self.after_each_write.clone());
        let writes = self.writes.clone();
        let written = nessa_telemetry::blocking(move || {
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            let begun = connection.transaction_with_behavior(TransactionBehavior::Immediate);
            let transaction = begun.map_err(unavailable)?;
            let out = work(&transaction)?;
            transaction.commit().map_err(unavailable)?;
            writes.send_modify(|count| *count = count.wrapping_add(1));
            written_once();
            Ok(out)
        });
        written.await.map_err(unavailable)?
    }

    pub async fn read<Out: Send + 'static>(
        &self,
        work: impl FnOnce(&Connection) -> Result<Out, StoreProblem> + Send + 'static,
    ) -> Result<Out, StoreProblem> {
        let connection = self.connection.clone();
        let read = nessa_telemetry::blocking(move || {
            work(&connection.lock().unwrap_or_else(PoisonError::into_inner))
        });
        read.await.map_err(unavailable)?
    }
}
