use crate::application::{Job, Scheduler};
use std::future::Future;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinSet;

pub struct TermTasks {
    tasks: Mutex<Option<JoinSet<()>>>,
    shutdown: watch::Sender<bool>,
}

impl TermTasks {
    pub fn new() -> Self {
        let (shutdown, _) = watch::channel(false);
        Self {
            tasks: Mutex::new(Some(JoinSet::new())),
            shutdown,
        }
    }

    pub fn shutdown_signal(&self) -> watch::Receiver<bool> {
        self.shutdown.subscribe()
    }

    pub fn spawn_future<F>(&self, future: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let mut tasks = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(tasks) = tasks.as_mut() {
            while tasks.try_join_next().is_some() {}
            tasks.spawn(future);
        }
    }

    pub fn end(&self) {
        let _ = self.shutdown.send(true);
        let tasks = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        drop(tasks);
    }

    pub async fn drain(&self, timeout: Duration) -> usize {
        let _ = self.shutdown.send(true);
        let Some(mut tasks) = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        else {
            return 0;
        };
        while tasks.try_join_next().is_some() {}
        if tasks.is_empty() {
            return 0;
        }
        let _ = nessa_timer::clock::timeout(timeout, async {
            while tasks.join_next().await.is_some() {}
        })
        .await;
        while tasks.try_join_next().is_some() {}
        let aborted = tasks.len();
        tasks.abort_all();
        if aborted > 0 {
            let _ = nessa_timer::clock::timeout(Duration::from_millis(50), async {
                while tasks.join_next().await.is_some() {}
            })
            .await;
        }
        drop(tasks);
        aborted
    }

    pub fn running(&self) -> usize {
        let mut tasks = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(tasks) = tasks.as_mut() else {
            return 0;
        };
        while tasks.try_join_next().is_some() {}
        tasks.len()
    }
}

impl Default for TermTasks {
    fn default() -> Self {
        Self::new()
    }
}

impl Scheduler for TermTasks {
    fn spawn(&self, _name: &'static str, job: Job) {
        self.spawn_future(job);
    }
}

impl Drop for TermTasks {
    fn drop(&mut self) {
        self.end();
    }
}

#[cfg(test)]
mod tests {
    use super::TermTasks;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    #[tokio::test]
    async fn drain_waits_for_graceful_completion_within_timeout() {
        let tasks = TermTasks::new();
        let completed = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&completed);
        let mut shutdown = tasks.shutdown_signal();

        tasks.spawn_future(async move {
            let _ = shutdown.wait_for(|stopped| *stopped).await;
            done.store(true, Ordering::SeqCst);
        });

        assert_eq!(tasks.running(), 1);
        let aborted = tasks.drain(Duration::from_secs(2)).await;
        assert_eq!(aborted, 0);
        assert!(completed.load(Ordering::SeqCst));
        assert_eq!(tasks.running(), 0);
    }

    #[tokio::test]
    async fn drain_aborts_tasks_that_exceed_timeout() {
        let tasks = TermTasks::new();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let finished = Arc::new(AtomicBool::new(false));
        let finished_clone = Arc::clone(&finished);

        tasks.spawn_future(async move {
            let _ = started_tx.send(());
            std::future::pending::<()>().await;
            finished_clone.store(true, Ordering::SeqCst);
        });

        let _ = started_rx.await;
        assert_eq!(tasks.running(), 1);
        let aborted = tasks.drain(Duration::from_millis(20)).await;
        assert_eq!(aborted, 1);
        assert!(!finished.load(Ordering::SeqCst));
        assert_eq!(tasks.running(), 0);
        assert_eq!(tasks.drain(Duration::from_millis(20)).await, 0);
    }
}
