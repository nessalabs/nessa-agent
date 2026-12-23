use std::collections::HashMap;
use std::future::Future;

use nessa_cloud_contract::LivePage;
use tokio::sync::Mutex;

use super::{Pages, Session};
use crate::domain::{Page, PageProblem};

#[derive(Clone)]
pub(super) struct Sight {
    pub(super) page: Page,
    pub(super) live: Option<LivePage>,
}

struct Given {
    seen: u64,
    sight: Sight,
}

#[derive(Default)]
struct Account {
    newest: u64,
    pages: HashMap<String, Given>,
}

#[derive(Default)]
pub(super) struct Sightings(Mutex<HashMap<String, Account>>);

impl Sight {
    fn is_no_older_than(&self, given: &Self) -> bool {
        let page = self.page == given.page || self.page.revision > given.page.revision;
        let live = match (&self.live, &given.live) {
            (Some(live), Some(given)) => live == given || live.revision > given.revision,
            _ => true,
        };
        page && live
    }
}

impl Account {
    fn overtook(&self, before: u64, sight: &Sight) -> bool {
        self.pages
            .get(&sight.page.page)
            .is_some_and(|given| given.seen > before && !sight.is_no_older_than(&given.sight))
    }

    fn give(&mut self, seen: u64, sight: &Sight) {
        let live = sight.live.clone().or_else(|| {
            let given = self.pages.get(&sight.page.page)?;
            given.sight.live.clone()
        });
        let page = sight.page.clone();
        let sight = Sight { page, live };
        self.newest = seen;
        self.pages
            .insert(sight.page.page.clone(), Given { seen, sight });
    }
}

impl Pages {
    pub(super) async fn sighted<Answer, Read, Reading>(
        &self,
        session: &Session,
        read: Read,
        sights: impl Fn(&Answer) -> Vec<Sight>,
    ) -> Result<(u64, Answer), PageProblem>
    where
        Read: Fn() -> Reading,
        Reading: Future<Output = Result<Answer, PageProblem>>,
    {
        let account = &session.account.id;
        loop {
            let before = {
                let accounts = self.sightings.0.lock().await;
                accounts.get(account).map_or(0, |given| given.newest)
            };
            let answer = read().await?;
            let sights = sights(&answer);
            let mut accounts = self.sightings.0.lock().await;
            let given = accounts.entry(account.clone()).or_default();
            if sights.iter().any(|sight| given.overtook(before, sight)) {
                continue;
            }
            let seen = self.world.ledger.next_seen(account).await?;
            for sight in &sights {
                given.give(seen, sight);
            }
            return Ok((seen, answer));
        }
    }
}
