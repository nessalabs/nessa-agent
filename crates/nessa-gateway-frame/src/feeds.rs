use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use futures_util::{stream, StreamExt};
use nessa_auth::domain::CredentialId;
use nessa_product_values::Method;
use nessa_timer::clock;
use tokio::sync::watch;
use uuid::Uuid;

use crate::Standing;

const FEEDS_OF_ONE: usize = 8;
const OPEN_AT_ONCE: usize = 32;
const WAITING_AT_MOST: usize = 3;
const OPENED_WITHIN: Duration = Duration::from_secs(15);
const TAKEN_WITHIN: Duration = Duration::from_secs(30);
const ASKED_AGAIN_EVERY: Duration = Duration::from_secs(1);

#[async_trait]
pub trait LiveSource: Send {
    async fn next(&mut self) -> Option<Vec<u8>>;
}

#[async_trait]
pub trait LiveReader: Send {
    async fn send(&mut self, packet: Vec<u8>) -> bool;
    async fn took(&mut self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedEnd {
    SourceEnded,
    NotAllowed,
    GatewayCloses,
    TooSlow,
    ReaderLeft,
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

struct Place {
    feeds: Arc<Feeds>,
    of: CredentialId,
}

pub struct Feed {
    source: Box<dyn LiveSource>,
    standing: Standing,
    method: &'static str,
    gateway_closes: watch::Receiver<bool>,
    _place: Place,
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut open = self.feeds.all();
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

    fn place(self: &Arc<Self>, of: &CredentialId) -> Result<Place, TooManyFeeds> {
        let mut open = self.all();
        let all: usize = open.of_each.values().sum();
        let theirs = open.of_each.get(of).copied().unwrap_or_default();
        if all >= OPEN_AT_ONCE || theirs >= FEEDS_OF_ONE {
            return Err(TooManyFeeds);
        }
        open.of_each.insert(of.clone(), theirs + 1);
        Ok(Place {
            feeds: self.clone(),
            of: of.clone(),
        })
    }

    pub fn open<M: Method>(
        self: &Arc<Self>,
        standing: Standing,
        source: Box<dyn LiveSource>,
    ) -> Result<Uuid, TooManyFeeds> {
        let place = self.place(standing.session().context().credential_id())?;
        let ticket = Uuid::new_v4();
        let feed = Feed {
            source,
            standing,
            method: M::NAME,
            gateway_closes: self.gateway_closes.clone(),
            _place: place,
        };
        self.all().waiting.insert(ticket, feed);
        let feeds = Arc::downgrade(self);
        tokio::spawn(async move {
            clock::sleep(OPENED_WITHIN).await;
            if let Some(feeds) = feeds.upgrade() {
                drop(feeds.take(ticket));
            }
        });
        Ok(ticket)
    }

    pub fn take(&self, ticket: Uuid) -> Option<Feed> {
        self.all().waiting.remove(&ticket)
    }
}

impl Feed {
    pub async fn run(self, reader: &mut dyn LiveReader) -> FeedEnd {
        let Self {
            source,
            standing,
            method,
            gateway_closes,
            _place,
        } = self;
        tokio::select! {
            biased;
            end = stopped(standing, method, gateway_closes) => end,
            end = carried(source, reader) => end,
        }
    }
}

async fn closing(gateway_closes: &mut watch::Receiver<bool>) {
    drop(gateway_closes.wait_for(|closes| *closes).await);
}

async fn stopped(
    standing: Standing,
    method: &'static str,
    mut gateway_closes: watch::Receiver<bool>,
) -> FeedEnd {
    let mut ask_again = clock::interval(ASKED_AGAIN_EVERY);
    loop {
        tokio::select! {
            () = closing(&mut gateway_closes) => return FeedEnd::GatewayCloses,
            _ = ask_again.tick() => {
                if !standing.may_still_call(method).await {
                    return FeedEnd::NotAllowed;
                }
            }
        }
    }
}

async fn carried(source: Box<dyn LiveSource>, reader: &mut dyn LiveReader) -> FeedEnd {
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
                    return FeedEnd::ReaderLeft;
                }
                waiting = usize::saturating_sub(waiting, 1);
                taken_by = clock::now() + TAKEN_WITHIN;
            }
            () = clock::sleep_until(taken_by), if waiting > 0 => return FeedEnd::TooSlow,
            packet = packets.next(), if waiting < WAITING_AT_MOST => {
                let Some(packet) = packet else {
                    return FeedEnd::SourceEnded;
                };
                if waiting == 0 {
                    taken_by = clock::now() + TAKEN_WITHIN;
                }
                waiting += 1;
                match clock::timeout_at(taken_by, reader.send(packet)).await {
                    Ok(true) => {}
                    Ok(false) => return FeedEnd::ReaderLeft,
                    Err(_) => return FeedEnd::TooSlow,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
