use crate::application::{Job, Scheduler};
use std::sync::Mutex;
use tokio::task::JoinSet;

/// The in-process [`Scheduler`]: tokio tasks that all stop when the term ends.
pub struct TermTasks {
    tasks: Mutex<Option<JoinSet<()>>>,
}

impl TermTasks {
    pub fn new() -> Self {
        Self {
            tasks: Mutex::new(Some(JoinSet::new())),
        }
    }

    /// Stop every job, and refuse new ones from now on.
    pub fn end(&self) {
        let tasks = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        drop(tasks);
    }

    /// Jobs still running.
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
        let mut tasks = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(tasks) = tasks.as_mut() {
            while tasks.try_join_next().is_some() {}
            tasks.spawn(job);
        }
    }
}

impl Drop for TermTasks {
    fn drop(&mut self) {
        self.end();
    }
}
