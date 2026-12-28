use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    time::Duration,
};

use async_trait::async_trait;
use futures_util::{
    future::{pending, BoxFuture},
    stream, StreamExt,
};
use nessa_auth_ports::domain::CredentialId;
use nessa_product_values::{limits::MAX_LIVE_FEEDS_OF_ONE, shapes::LiveFeedEnd, Method};
use nessa_timer::clock;
use tokio::sync::watch;
use uuid::Uuid;

use crate::Standing;

pub const FEEDS_AT_ONCE: usize = 32;
pub const PACKETS_WAITING: usize = 3;
pub const OPENED_WITHIN: Duration = Duration::from_secs(15);
pub const TAKEN_WITHIN: Duration = Duration::from_secs(30);
const ASKED_AGAIN_EVERY: Duration = Duration::from_secs(1);

#[async_trait]
pub trait LiveSource: Send {
    async fn next(&mut self) -> Option<Vec<u8>>;

    fn stopped(&self) -> BoxFuture<'static, ()> {
        Box::pin(pending())
    }
}

#[async_trait]
pub trait LiveReader: Send {
    async fn send(&mut self, packet: Vec<u8>) -> bool;
    async fn took(&mut self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyFeeds;

#[derive(Default)]
struct Open {
    waiting: HashMap<Uuid, Feed>,
    of_each: HashMap<CredentialId, usize>,
}

pub struct Feeds {
    open: Mutex<Open>,
    gateway_closes: watch::Receiver<bool>,
}

struct Counted {
    feeds: Weak<Feeds>,
    of: CredentialId,
}

pub struct FeedPlace {
    standing: Standing,
    method: &'static str,
    counted: Counted,
}

pub struct Feed {
    source: Box<dyn LiveSource>,
    place: FeedPlace,
    gateway_closes: watch::Receiver<bool>,
}

impl Drop for Counted {
    fn drop(&mut self) {
        let Some(feeds) = self.feeds.upgrade() else {
            return;
        };
        let mut open = feeds.all();
        if let Some(count) = open.of_each.get_mut(&self.of) {
            *count -= 1;
            if *count == 0 {
                open.of_each.remove(&self.of);
            }
        }
    }
}

impl Feeds {
    pub fn new(gateway_closes: watch::Receiver<bool>) -> Arc<Self> {
        Arc::new(Self {
            open: Mutex::default(),
            gateway_closes,
        })
    }

    fn all(&self) -> MutexGuard<'_, Open> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn place<M: Method>(
        self: &Arc<Self>,
        standing: Standing,
    ) -> Result<FeedPlace, TooManyFeeds> {
        let of = standing.session().context().credential_id().clone();
        let mut open = self.all();
        let all: usize = open.of_each.values().sum();
        let theirs = open.of_each.get(&of).copied().unwrap_or_default();
        if all >= FEEDS_AT_ONCE || theirs >= MAX_LIVE_FEEDS_OF_ONE {
            return Err(TooManyFeeds);
        }
        open.of_each.insert(of.clone(), theirs + 1);
        Ok(FeedPlace {
            standing,
            method: M::NAME,
            counted: Counted {
                feeds: Arc::downgrade(self),
                of,
            },
        })
    }

    pub fn open(self: &Arc<Self>, place: FeedPlace, source: Box<dyn LiveSource>) -> Uuid {
        let ticket = Uuid::new_v4();
        let stopped = source.stopped();
        let mut gateway_closes = self.gateway_closes.clone();
        let feed = Feed {
            source,
            place,
            gateway_closes: gateway_closes.clone(),
        };
        self.all().waiting.insert(ticket, feed);
        let feeds = Arc::downgrade(self);
        tokio::spawn(async move {
            tokio::select! {
                () = closing(&mut gateway_closes) => {}
                () = stopped => {}
                () = clock::sleep(OPENED_WITHIN) => {}
            }
            if let Some(feeds) = feeds.upgrade() {
                drop(feeds.take(ticket));
            }
        });
        ticket
    }

    pub async fn closing(&self) {
        closing(&mut self.gateway_closes.clone()).await;
    }

    pub fn take(&self, ticket: Uuid) -> Option<Feed> {
        self.all().waiting.remove(&ticket)
    }
}

impl Feed {
    pub async fn run(self, reader: &mut dyn LiveReader) -> Option<LiveFeedEnd> {
        let Self {
            source,
            place,
            mut gateway_closes,
        } = self;
        let FeedPlace {
            standing,
            method,
            counted: _counted,
        } = place;
        let source_stopped = source.stopped();
        tokio::select! {
            biased;
            () = closing(&mut gateway_closes) => Some(LiveFeedEnd::Closing),
            () = not_allowed(standing, method) => Some(LiveFeedEnd::NotAllowed),
            () = source_stopped => Some(LiveFeedEnd::Ended),
            end = carried(source, reader) => end,
        }
    }
}

async fn closing(gateway_closes: &mut watch::Receiver<bool>) {
    drop(gateway_closes.wait_for(|closes| *closes).await);
}

async fn not_allowed(standing: Standing, method: &'static str) {
    let mut ask_again = clock::interval(ASKED_AGAIN_EVERY);
    loop {
        ask_again.tick().await;
        if !standing.may_still_call(method).await {
            return;
        }
    }
}

async fn carried(source: Box<dyn LiveSource>, reader: &mut dyn LiveReader) -> Option<LiveFeedEnd> {
    let packets = stream::unfold(source, |mut source| async move {
        let packet = source.next().await?;
        Some((packet, source))
    });
    let mut packets = std::pin::pin!(packets);
    let mut waiting = 0;
    let mut taken_by = clock::now() + TAKEN_WITHIN;
    loop {
        tokio::select! {
            biased;
            took = reader.took() => {
                if !took {
                    return None;
                }
                waiting = usize::saturating_sub(waiting, 1);
                taken_by = clock::now() + TAKEN_WITHIN;
            }
            () = clock::sleep_until(taken_by), if waiting > 0 => return Some(LiveFeedEnd::TooSlow),
            packet = packets.next(), if waiting < PACKETS_WAITING => {
                let Some(packet) = packet else {
                    return Some(LiveFeedEnd::Ended);
                };
                if waiting == 0 {
                    taken_by = clock::now() + TAKEN_WITHIN;
                }
                waiting += 1;
                match clock::timeout_at(taken_by, reader.send(packet)).await {
                    Ok(true) => {}
                    Ok(false) => return None,
                    Err(_) => return Some(LiveFeedEnd::TooSlow),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
