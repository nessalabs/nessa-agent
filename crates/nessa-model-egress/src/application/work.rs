use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;

#[derive(Default)]
pub struct Work {
    open: AtomicUsize,
    idle: Notify,
    shutting_down: AtomicBool,
    shutdown: Notify,
}

pub struct Working(Arc<Work>);

impl Work {
    pub fn begin(self: &Arc<Self>) -> Working {
        self.open.fetch_add(1, Ordering::SeqCst);
        Working(Arc::clone(self))
    }

    pub fn open(&self) -> usize {
        self.open.load(Ordering::SeqCst)
    }

    pub fn cancel(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        self.shutdown.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.shutting_down.load(Ordering::SeqCst)
    }

    pub async fn cancelled(&self) {
        loop {
            let notified = self.shutdown.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }

    pub async fn drained(&self, within: Duration) -> bool {
        let wait = async {
            loop {
                let idle = self.idle.notified();
                if self.open() == 0 {
                    return;
                }
                idle.await;
            }
        };
        tokio::select! {
            () = wait => true,
            () = nessa_timer::clock::sleep(within) => self.open() == 0,
        }
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        if self.0.open.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.0.idle.notify_waiters();
        }
    }
}
