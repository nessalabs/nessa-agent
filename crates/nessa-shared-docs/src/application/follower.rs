use super::carrier::SharedDoc;
use super::key_keeper::KeyKeeper;
use super::ports::NotKnown;
use super::shared_docs::SharedDocs;
use async_trait::async_trait;
use nessa_cloud_contract::Mode;
use nessa_timer::clock;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;

const LOOK_SOON: Duration = Duration::from_secs(5);
const LOOK_LATER: Duration = Duration::from_secs(60);
const LOOK_SELDOM: Duration = Duration::from_secs(3_600);
const LOOKS_SOON: u32 = 60;
const MOST_DOUBLINGS: u32 = 6;

#[async_trait]
pub trait SharedPages: Send + Sync {
    async fn shared(&self) -> Result<Vec<SharedDoc>, NotKnown>;

    fn changes(&self) -> watch::Receiver<u64>;
}

struct HandingOut(JoinHandle<()>);

impl Drop for HandingOut {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub struct Follower {
    pages: Arc<dyn SharedPages>,
    docs: Arc<SharedDocs>,
    keeper: Arc<KeyKeeper>,
    people: watch::Sender<u64>,
}

fn after_failures(failures: u32) -> Duration {
    LOOK_SOON * 2_u32.pow(failures.min(MOST_DOUBLINGS))
}

async fn hand_out(keeper: Arc<KeyKeeper>, page: String, mut people: watch::Receiver<u64>) {
    let mut looks = 0;
    let mut failures = 0;
    loop {
        let followed = {
            let turn = keeper.turn(&page).await;
            keeper.follow(&turn).await
        };
        let wait = match followed {
            Ok(followed) if followed.failed.is_empty() => {
                failures = 0;
                looks += 1;
                match followed.still_invited {
                    0 => LOOK_SELDOM,
                    _ if looks <= LOOKS_SOON => LOOK_SOON,
                    _ => LOOK_LATER,
                }
            }
            _ => {
                failures += 1;
                after_failures(failures - 1)
            }
        };
        tokio::select! {
            () = clock::sleep(wait) => {}
            changed = people.changed() => {
                if changed.is_err() {
                    return;
                }
                looks = 0;
                failures = 0;
            }
        }
    }
}

impl Follower {
    pub fn new(pages: Arc<dyn SharedPages>, docs: Arc<SharedDocs>, keeper: Arc<KeyKeeper>) -> Self {
        Self {
            pages,
            docs,
            keeper,
            people: watch::Sender::new(0),
        }
    }

    pub fn people_changed(&self) {
        self.people.send_modify(|times| *times += 1);
    }

    pub async fn run(&self) {
        let mut changes = self.pages.changes();
        let mut handing: HashMap<String, HandingOut> = HashMap::new();
        let mut followed: HashSet<String> = HashSet::new();
        let mut failures = 0;
        loop {
            changes.borrow_and_update();
            let wait = if let Ok(shared) = self.pages.shared().await {
                failures = 0;
                followed = self.follow(shared, &followed, &mut handing);
                LOOK_SELDOM
            } else {
                failures += 1;
                after_failures(failures - 1)
            };
            tokio::select! {
                () = clock::sleep(wait) => {}
                changed = changes.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
            }
        }
    }

    fn follow(
        &self,
        shared: Vec<SharedDoc>,
        followed: &HashSet<String>,
        handing: &mut HashMap<String, HandingOut>,
    ) -> HashSet<String> {
        let now: HashSet<String> = shared.iter().map(|one| one.page.clone()).collect();
        for gone in followed.difference(&now) {
            self.docs.leave(gone);
        }
        let private: HashSet<String> = shared
            .iter()
            .filter(|one| one.mode == Mode::Private)
            .map(|one| one.page.clone())
            .collect();
        handing.retain(|page, _| private.contains(page));
        for page in private {
            handing.entry(page.clone()).or_insert_with(|| {
                let people = self.people.subscribe();
                HandingOut(tokio::spawn(hand_out(self.keeper.clone(), page, people)))
            });
        }
        shared.into_iter().for_each(|one| self.docs.follow(one));
        now
    }
}
