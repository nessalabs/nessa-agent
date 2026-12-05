use crate::{Pool, PoolOptions, PostgresError};
use std::{future::Future, sync::mpsc, sync::Arc};

#[derive(Clone)]
pub struct BlockingDatabase(Arc<Inner>);

struct Inner {
    pool: Pool,
    runtime: Option<tokio::runtime::Runtime>,
}

impl BlockingDatabase {
    pub fn open(url: &str, options: PoolOptions) -> Result<Self, PostgresError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("nessa-postgres-blocking")
            .enable_all()
            .build()
            .map_err(|error| PostgresError::Unavailable(error.to_string()))?;
        Ok(Self(Arc::new(Inner {
            pool: Pool::new(url, options)?,
            runtime: Some(runtime),
        })))
    }

    pub fn pool(&self) -> &Pool {
        &self.0.pool
    }

    pub fn spawn(&self, work: impl Future<Output = ()> + Send + 'static) {
        self.runtime().spawn(work);
    }

    pub fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = T> + Send + 'static,
    ) -> Result<T, PostgresError> {
        let (answer, answered) = mpsc::sync_channel(1);
        self.runtime().spawn(async move {
            let _ = answer.send(work.await);
        });
        answered
            .recv()
            .map_err(|_| PostgresError::Unavailable("the database runtime stopped".into()))
    }

    fn runtime(&self) -> &tokio::runtime::Runtime {
        self.0.runtime.as_ref().expect("present until drop")
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}
