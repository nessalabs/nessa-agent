use crate::application::{Job, Scheduler};
use std::future::Future;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinSet;

pub struct TermTasks {
    tasks: Mutex<Option<JoinSet<()>>>,
    shutdown: watch::Sender<bool>,
    drained: watch::Sender<bool>,
}

impl TermTasks {
    pub fn new() -> Self {
        let (shutdown, _) = watch::channel(false);
        let (drained, _) = watch::channel(false);
        Self {
            tasks: Mutex::new(Some(JoinSet::new())),
            shutdown,
            drained,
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
        self.shutdown.send_replace(true);
        let tasks = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        drop(tasks);
        self.drained.send_replace(true);
    }

    pub async fn drain(&self, timeout: Duration) -> usize {
        self.shutdown.send_replace(true);
        let Some(mut tasks) = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        else {
            let mut drained = self.drained.subscribe();
            let _ = drained.wait_for(|done| *done).await;
            return 0;
        };
        struct FinishDrain<'a>(&'a watch::Sender<bool>);
        impl Drop for FinishDrain<'_> {
            fn drop(&mut self) {
                self.0.send_replace(true);
            }
        }
        let _finish = FinishDrain(&self.drained);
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
    use crate::application::{each_run, Scheduler};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

    #[tokio::test]
    async fn shutdown_signal_persists_without_prior_subscribers() {
        let drained = TermTasks::new();
        assert_eq!(drained.drain(Duration::from_millis(20)).await, 0);
        assert!(*drained.shutdown_signal().borrow());

        let ended = TermTasks::new();
        ended.end();
        assert!(*ended.shutdown_signal().borrow());
    }

    #[tokio::test]
    async fn concurrent_drain_waits_for_in_progress_drain() {
        let tasks = Arc::new(TermTasks::new());
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = tokio::sync::oneshot::channel();
        let completed = Arc::new(AtomicBool::new(false));
        let completed_flag = Arc::clone(&completed);

        tasks.spawn_future(async move {
            let _ = started_tx.send(());
            let _ = release_rx.await;
            completed_flag.store(true, Ordering::SeqCst);
        });

        let _ = started_rx.await;

        let first_tasks = Arc::clone(&tasks);
        let first = tokio::spawn(async move { first_tasks.drain(Duration::from_secs(2)).await });
        while !*tasks.shutdown_signal().borrow() {
            tokio::task::yield_now().await;
        }

        let second_tasks = Arc::clone(&tasks);
        let second = tokio::spawn(async move { second_tasks.drain(Duration::from_secs(2)).await });
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        assert!(!second.is_finished());

        let _ = release_tx.send(());
        assert_eq!(first.await.unwrap(), 0);
        assert_eq!(second.await.unwrap(), 0);
        assert!(completed.load(Ordering::SeqCst));
        assert_eq!(tasks.running(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_keptjob_001_a_kept_job_runs_again_beside_the_others() {
        let tasks = TermTasks::new();
        let rounds = Arc::new(AtomicUsize::new(0));
        let once = Arc::new(AtomicUsize::new(0));
        let counted = once.clone();
        tasks.spawn(
            "once",
            Box::pin(async move {
                counted.fetch_add(1, Ordering::SeqCst);
                panic!("this one is not kept");
            }),
        );
        tasks.keep(
            "kept",
            each_run(rounds.clone(), |rounds| async move {
                loop {
                    let round = rounds.fetch_add(1, Ordering::SeqCst);
                    assert!(round != 2, "one bad row");
                    nessa_timer::clock::sleep(Duration::from_millis(10)).await;
                }
            }),
        );
        nessa_timer::clock::sleep(Duration::from_secs(5)).await;
        assert!(rounds.load(Ordering::SeqCst) > 100);
        assert_eq!(once.load(Ordering::SeqCst), 1);
        assert_eq!(tasks.running(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn spec_keptjob_003_the_end_of_the_term_ends_a_kept_job() {
        let tasks = TermTasks::new();
        let runs = Arc::new(AtomicUsize::new(0));
        let crashing = || {
            each_run(runs.clone(), |runs| async move {
                runs.fetch_add(1, Ordering::SeqCst);
                panic!("always");
            })
        };
        tasks.keep("crashing", crashing());
        nessa_timer::clock::sleep(Duration::from_millis(500)).await;
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        tasks.end();
        tasks.keep("too_late", crashing());
        nessa_timer::clock::sleep(Duration::from_secs(300)).await;
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!(tasks.running(), 0);
    }

    #[tokio::test]
    async fn spec_keptjob_003_a_kept_job_that_ends_by_itself_stays_ended() {
        let tasks = TermTasks::new();
        let runs = Arc::new(AtomicUsize::new(0));
        tasks.keep(
            "ending",
            each_run(runs.clone(), |runs| async move {
                runs.fetch_add(1, Ordering::SeqCst);
            }),
        );
        while tasks.running() > 0 {
            tokio::task::yield_now().await;
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1);
    }
}
