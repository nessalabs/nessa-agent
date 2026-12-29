use super::ports::NotKnown;
use super::shared_docs::{Shared, SharedDocs};
use async_trait::async_trait;
use nessa_telemetry::Run;
use nessa_timer::clock;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{watch, Notify};

const LOOK_SOON: Duration = Duration::from_secs(5);
const LOOK_SELDOM: Duration = Duration::from_secs(3_600);
const MOST_DOUBLINGS: u32 = 6;

#[async_trait]
pub trait SharedPages: Send + Sync {
    async fn shared(&self) -> Result<Vec<Shared>, NotKnown>;

    fn changes(&self) -> watch::Receiver<()>;
}

pub struct Follower {
    pages: Arc<dyn SharedPages>,
    docs: Arc<SharedDocs>,
    look: Notify,
}

fn after_failures(failures: u32) -> Duration {
    LOOK_SOON * 2_u32.pow(failures.min(MOST_DOUBLINGS))
}

impl Follower {
    pub fn new(pages: Arc<dyn SharedPages>, docs: Arc<SharedDocs>) -> Self {
        Self {
            pages,
            docs,
            look: Notify::new(),
        }
    }

    pub fn look_now(&self) {
        self.look.notify_one();
    }

    pub async fn run(&self) {
        let mut changes = self.pages.changes();
        let mut failures = 0;
        loop {
            changes.borrow_and_update();
            let as_of = self.docs.settles();
            let looked = Run::of_work("shared_pages").carry(self.pages.shared());
            let wait = if let Ok(shared) = looked.await {
                failures = 0;
                self.follow(shared, as_of);
                LOOK_SELDOM
            } else {
                failures += 1;
                after_failures(failures - 1)
            };
            tokio::select! {
                () = clock::sleep(wait) => {}
                () = self.look.notified() => failures = 0,
                changed = changes.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    failures = 0;
                }
            }
        }
    }

    fn follow(&self, shared: Vec<Shared>, as_of: u64) {
        let now: HashSet<String> = shared.iter().map(|one| one.page().to_owned()).collect();
        self.docs.leave_others(&now, as_of);
        for one in shared {
            self.docs.follow(one, as_of);
        }
    }
}
