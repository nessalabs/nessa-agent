use std::collections::{BTreeMap, BTreeSet};

pub const RESTS_FOR_MS: u64 = 2_000;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Waiting {
    pub chat: String,
    pub asked: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    pub waiting: BTreeSet<Waiting>,
    pub running: BTreeSet<String>,
    pub offered: Option<BTreeSet<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Waits(Waiting),
    Rests(String),
    Offered(String),
}

#[derive(Debug)]
pub struct Watched {
    now: Moment,
    known_waiting: BTreeSet<Waiting>,
    known_offers: Option<BTreeSet<String>>,
    resting: BTreeMap<String, u64>,
}

impl Watched {
    pub fn starting_with(now: Moment) -> Self {
        Self {
            known_waiting: now.waiting.clone(),
            known_offers: now.offered.clone(),
            resting: BTreeMap::new(),
            now,
        }
    }

    pub fn sees(&mut self, now: Moment, now_ms: u64) {
        let stopped = self.now.running.difference(&now.running);
        self.resting
            .extend(stopped.map(|chat| (chat.clone(), now_ms)));
        let waits_in: BTreeSet<_> = now.waiting.iter().map(|one| &one.chat).collect();
        self.resting
            .retain(|chat, _| !now.running.contains(chat) && !waits_in.contains(chat));
        self.known_waiting.retain(|one| now.waiting.contains(one));
        if let Some(offered) = &now.offered {
            let known = self.known_offers.get_or_insert_with(|| offered.clone());
            known.retain(|one| offered.contains(one));
        }
        self.now = now;
    }

    pub fn next(&self, now_ms: u64) -> Option<News> {
        let mut waits = self.now.waiting.difference(&self.known_waiting);
        if let Some(waiting) = waits.next() {
            return Some(News::Waits(waiting.clone()));
        }
        let rested = |since: &u64| now_ms.saturating_sub(*since) >= RESTS_FOR_MS;
        if let Some((chat, _)) = self.resting.iter().find(|(_, since)| rested(since)) {
            return Some(News::Rests(chat.clone()));
        }
        let (known, offered) = (self.known_offers.as_ref()?, self.now.offered.as_ref()?);
        offered.difference(known).next().cloned().map(News::Offered)
    }

    pub fn knows(&mut self, news: News) {
        match news {
            News::Waits(waiting) => {
                self.known_waiting.insert(waiting);
            }
            News::Rests(chat) => {
                self.resting.remove(&chat);
            }
            News::Offered(invitation) => {
                self.known_offers
                    .get_or_insert_with(BTreeSet::new)
                    .insert(invitation);
            }
        }
    }

    pub fn knows_all(&mut self) {
        self.known_waiting.clone_from(&self.now.waiting);
        if self.now.offered.is_some() {
            self.known_offers.clone_from(&self.now.offered);
        }
        self.resting.clear();
    }

    pub fn next_rest_ms(&self) -> Option<u64> {
        self.resting
            .values()
            .min()
            .map(|since| since + RESTS_FOR_MS)
    }
}
