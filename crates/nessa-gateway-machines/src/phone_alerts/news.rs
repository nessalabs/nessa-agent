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
    seen: Moment,
    resting: BTreeMap<String, u64>,
}

impl Watched {
    pub fn starting_with(seen: Moment) -> Self {
        Self {
            seen,
            resting: BTreeMap::new(),
        }
    }

    pub fn take(&mut self, now: Moment, now_ms: u64) -> Vec<News> {
        let waits = now.waiting.difference(&self.seen.waiting).cloned();
        let mut news: Vec<_> = waits.map(News::Waits).collect();
        let stopped = self.seen.running.difference(&now.running);
        self.resting
            .extend(stopped.map(|chat| (chat.clone(), now_ms)));
        let waits_in: BTreeSet<_> = now.waiting.iter().map(|one| &one.chat).collect();
        self.resting
            .retain(|chat, _| !now.running.contains(chat) && !waits_in.contains(chat));
        let rested = |since: &u64| now_ms.saturating_sub(*since) >= RESTS_FOR_MS;
        let over = self.resting.iter().filter(|(_, since)| rested(since));
        news.extend(over.map(|(chat, _)| News::Rests(chat.clone())));
        self.resting.retain(|_, since| !rested(since));
        if let (Some(before), Some(offered)) = (&self.seen.offered, &now.offered) {
            news.extend(offered.difference(before).cloned().map(News::Offered));
        }
        let offered = now.offered.or_else(|| self.seen.offered.take());
        self.seen = Moment { offered, ..now };
        news
    }

    pub fn rests_are_known(&mut self) {
        self.resting.clear();
    }

    pub fn not_told(&mut self, news: News, now_ms: u64) {
        match news {
            News::Waits(waiting) => {
                self.seen.waiting.remove(&waiting);
            }
            News::Rests(chat) => {
                self.resting.insert(chat, now_ms);
            }
            News::Offered(invitation) => {
                if let Some(offered) = &mut self.seen.offered {
                    offered.remove(&invitation);
                }
            }
        }
    }

    pub fn next_rest_ms(&self) -> Option<u64> {
        self.resting
            .values()
            .min()
            .map(|since| since + RESTS_FOR_MS)
    }
}
