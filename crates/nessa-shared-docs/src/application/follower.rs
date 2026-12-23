use super::key_keeper::KeyKeeper;
use super::ports::{KeyProblem, NotKnown};
use super::shared_docs::{Shared, SharedDocs};
use async_trait::async_trait;
use nessa_cloud_contract::Mode;
use nessa_telemetry::Run;
use nessa_timer::clock;
use nessa_timer::clock::Instant;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;

const LOOK_SOON: Duration = Duration::from_secs(5);
const LOOK_LATER: Duration = Duration::from_secs(60);
const LOOK_SELDOM: Duration = Duration::from_secs(3_600);
const LOOKS_SOON: u32 = 60;
const MOST_DOUBLINGS: u32 = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedNow {
    pub carried: Vec<Shared>,
    pub private_without_content: Vec<String>,
}

impl SharedNow {
    pub fn private(&self) -> HashSet<String> {
        let carried = self.carried.iter();
        carried
            .filter(|one| one.mode() == Mode::Private)
            .map(|one| one.page().to_owned())
            .chain(self.private_without_content.iter().cloned())
            .collect()
    }
}

impl From<Vec<Shared>> for SharedNow {
    fn from(carried: Vec<Shared>) -> Self {
        Self {
            carried,
            private_without_content: Vec::new(),
        }
    }
}

#[async_trait]
pub trait SharedPages: Send + Sync {
    async fn shared(&self) -> Result<SharedNow, NotKnown>;

    fn changes(&self) -> watch::Receiver<()>;
}

struct HandingOut(JoinHandle<()>);

#[derive(Default)]
struct Retries(BTreeMap<String, Retry>);

struct Retry {
    problem: KeyProblem,
    failures: u32,
    due: Instant,
}

impl Retries {
    fn not_yet(&self, now: Instant) -> BTreeMap<String, KeyProblem> {
        let waiting = self.0.iter().filter(|(_, retry)| retry.due > now);
        waiting
            .map(|(person, retry)| (person.clone(), retry.problem))
            .collect()
    }

    fn heard(&mut self, now: Instant, failed: &BTreeMap<String, KeyProblem>) {
        self.0.retain(|person, _| failed.contains_key(person));
        for (person, problem) in failed {
            let failures = match self.0.get(person) {
                Some(retry) if retry.due > now => continue,
                Some(retry) => retry.failures + 1,
                None => 1,
            };
            let retry = Retry {
                problem: *problem,
                failures,
                due: now + after_failures(failures - 1),
            };
            self.0.insert(person.clone(), retry);
        }
    }

    fn next(&self) -> Option<Instant> {
        self.0.values().map(|retry| retry.due).min()
    }
}

impl Drop for HandingOut {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub struct Follower {
    pages: Arc<dyn SharedPages>,
    docs: Arc<SharedDocs>,
    keeper: Arc<KeyKeeper>,
}

fn after_failures(failures: u32) -> Duration {
    LOOK_SOON * 2_u32.pow(failures.min(MOST_DOUBLINGS))
}

async fn hand_out(
    keeper: Arc<KeyKeeper>,
    page: String,
    mut people: watch::Receiver<u64>,
    mut moved: watch::Receiver<u64>,
) {
    let mut looks = 0;
    let mut failures = 0;
    let mut retries = Retries::default();
    loop {
        let now = clock::now();
        let round = async {
            let turn = keeper.turn(&page).await;
            keeper.follow(&turn, &retries.not_yet(now)).await
        };
        let followed = Run::of_work("page_keys").carry(round).await;
        let next = match followed {
            Ok(followed) if !followed.is_public => {
                failures = 0;
                looks += 1;
                retries.heard(now, &followed.failed);
                let wait = match followed.still_invited {
                    0 => LOOK_SELDOM,
                    _ if looks <= LOOKS_SOON => LOOK_SOON,
                    _ => LOOK_LATER,
                };
                let next = clock::now() + wait;
                retries.next().map_or(next, |retry| next.min(retry))
            }
            _ => {
                failures += 1;
                clock::now() + after_failures(failures - 1)
            }
        };
        let changed = tokio::select! {
            () = clock::sleep_until(next) => continue,
            changed = people.changed() => changed,
            changed = moved.changed() => changed,
        };
        if changed.is_err() {
            return;
        }
        looks = 0;
        failures = 0;
        retries = Retries::default();
    }
}

impl Follower {
    pub fn new(pages: Arc<dyn SharedPages>, docs: Arc<SharedDocs>, keeper: Arc<KeyKeeper>) -> Self {
        Self {
            pages,
            docs,
            keeper,
        }
    }

    pub fn people_changed(&self) {
        self.keeper.people_changed();
    }

    pub async fn run(&self) {
        let mut changes = self.pages.changes();
        let mut people = self.keeper.people();
        let mut handing: HashMap<String, HandingOut> = HashMap::new();
        let mut failures = 0;
        loop {
            changes.borrow_and_update();
            people.borrow_and_update();
            let as_of = self.docs.settles();
            let looked = Run::of_work("shared_pages").carry(self.pages.shared());
            let wait = if let Ok(shared) = looked.await {
                failures = 0;
                self.follow(shared, as_of, &mut handing);
                LOOK_SELDOM
            } else {
                failures += 1;
                after_failures(failures - 1)
            };
            tokio::select! {
                () = clock::sleep(wait) => {}
                Ok(()) = people.changed() => failures = 0,
                changed = changes.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    failures = 0;
                }
            }
        }
    }

    fn follow(&self, shared: SharedNow, as_of: u64, handing: &mut HashMap<String, HandingOut>) {
        let private = shared.private();
        let carried = shared.carried;
        let now: HashSet<String> = carried.iter().map(|one| one.page().to_owned()).collect();
        self.docs.leave_others(&now, as_of);
        handing.retain(|page, _| private.contains(page));
        self.keeper.forget_others(&private);
        for page in private {
            handing.entry(page.clone()).or_insert_with(|| {
                let people = self.keeper.people();
                let moved = self.docs.moved();
                let handing = hand_out(self.keeper.clone(), page, people, moved);
                HandingOut(tokio::spawn(handing))
            });
        }
        for one in carried {
            self.docs.follow(one, as_of);
        }
    }
}
