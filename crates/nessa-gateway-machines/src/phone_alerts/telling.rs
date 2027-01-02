use std::{collections::BTreeMap, sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_auth_ports::{application::ports::Clock, domain::CredentialId};
use nessa_device_pairing::alerts::application::{
    AlertChange, AlertKind, DeviceToken, PhoneAlerts, PushService, WantedAlerts,
};
use nessa_timer::{again::contained, clock};
use sha2::{Digest, Sha256};

use super::{
    news::{Moment, News, Watched},
    presence::Connected,
};

const GATHERS: Duration = Duration::from_secs(1);
const LOOKS_AGAIN: Duration = Duration::from_secs(60);
const READS_AGAIN: Duration = Duration::from_secs(10);
const LONGEST_ID: usize = 256;
const MOST_DOUBLINGS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable;

#[async_trait]
pub trait PhoneSees: Send + Sync {
    async fn moment(&self, phone: &CredentialId) -> Result<Option<Moment>, Unreadable>;

    async fn ended(
        &self,
        phone: &CredentialId,
        chat: &str,
    ) -> Result<Option<AlertKind>, Unreadable>;
}

#[async_trait]
pub trait SomethingChanged: Send {
    async fn next(&mut self);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneAlert {
    pub token: DeviceToken,
    pub service: PushService,
    pub kind: AlertKind,
    pub chat: Option<String>,
    pub thing: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Done,
    PhoneGone,
    Later(Duration),
}

#[async_trait]
pub trait SendsAlerts: Send + Sync {
    async fn send(&self, alert: PhoneAlert) -> Sent;
}

pub struct TellsPhones {
    pub phones: Arc<dyn PhoneAlerts>,
    pub connected: Arc<Connected>,
    pub sees: Arc<dyn PhoneSees>,
    pub sends: Arc<dyn SendsAlerts>,
    pub clock: Arc<dyn Clock>,
    told: BTreeMap<String, Told>,
}

struct Told {
    watched: Watched,
    quiet_until_ms: u64,
    failed: u32,
}

impl Told {
    fn quiet_for(&mut self, wait: Duration, now_ms: u64) {
        let wait = wait.saturating_mul(1 << self.failed.min(MOST_DOUBLINGS));
        let wait_ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
        self.quiet_until_ms = now_ms.saturating_add(wait_ms);
        self.failed += 1;
    }

    fn next_look_ms(&self, now_ms: u64) -> Option<u64> {
        let to_come = |at: &u64| *at > now_ms;
        let quiet_ends = Some(self.quiet_until_ms).filter(to_come);
        quiet_ends.or_else(|| self.watched.next_rest_ms().filter(to_come))
    }
}

fn named(id: String) -> String {
    let is_plain = id.bytes().all(|byte| byte.is_ascii_graphic());
    if is_plain && (1..=LONGEST_ID).contains(&id.len()) {
        return id;
    }
    hex::encode(Sha256::digest(id.as_bytes()))
}

impl TellsPhones {
    pub fn new(
        phones: Arc<dyn PhoneAlerts>,
        connected: Arc<Connected>,
        sees: Arc<dyn PhoneSees>,
        sends: Arc<dyn SendsAlerts>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            phones,
            connected,
            sees,
            sends,
            clock,
            told: BTreeMap::new(),
        }
    }

    pub async fn run(&mut self, changes: &mut dyn SomethingChanged) {
        loop {
            let gathered = clock::now() + GATHERS;
            let wait = self.look().await;
            tokio::select! {
                () = changes.next() => clock::sleep_until(gathered).await,
                () = clock::sleep(wait) => {}
            }
        }
    }

    pub async fn look(&mut self) -> Duration {
        let Some(kept) = self.kept().await else {
            return LOOKS_AGAIN;
        };
        self.told
            .retain(|phone, _| kept.iter().any(|(kept, _)| kept == phone));
        for (phone, _) in kept {
            if let Ok(credential) = CredentialId::new(&phone) {
                while self.told_one(&phone, &credential).await {}
            }
        }
        let now_ms = self.clock.unix_milliseconds();
        let next = self
            .told
            .values()
            .filter_map(|told| told.next_look_ms(now_ms));
        let next_ms = next.min();
        next_ms.map_or(LOOKS_AGAIN, |at| {
            Duration::from_millis(at.saturating_sub(now_ms)).min(LOOKS_AGAIN)
        })
    }

    async fn kept(&self) -> Option<Vec<(String, WantedAlerts)>> {
        let phones = self.phones.clone();
        nessa_telemetry::blocking(move || phones.kept())
            .await
            .ok()?
            .ok()
    }

    async fn told_one(&mut self, phone: &str, credential: &CredentialId) -> bool {
        let now_ms = self.clock.unix_milliseconds();
        let moment = match self.sees.moment(credential).await {
            Ok(Some(moment)) => moment,
            Ok(None) => {
                self.told.remove(phone);
                return false;
            }
            Err(Unreadable) => return false,
        };
        let Some(told) = self.told.get_mut(phone) else {
            let told = Told {
                watched: Watched::starting_with(moment, now_ms),
                quiet_until_ms: 0,
                failed: 0,
            };
            self.told.insert(phone.to_owned(), told);
            return false;
        };
        told.watched.sees(moment, now_ms);
        if self.connected.is_here(credential) {
            told.watched.knows_all();
            return false;
        }
        if now_ms < told.quiet_until_ms {
            return false;
        }
        let Some(news) = told.watched.next(now_ms) else {
            return false;
        };
        let about = about(self.sees.as_ref(), credential, news.clone()).await;
        let Some(kept) = self.kept().await else {
            return false;
        };
        let wanted = kept.into_iter().find(|(kept, _)| kept == phone);
        let (Some((_, wanted)), Some(told)) = (wanted, self.told.get_mut(phone)) else {
            self.told.remove(phone);
            return false;
        };
        if self.connected.is_here(credential) {
            told.watched.knows_all();
            return false;
        }
        let sent = match about {
            Ok(Some((kind, chat, thing))) if wanted.kinds.contains(&kind) => {
                let alert = PhoneAlert {
                    token: wanted.token.clone(),
                    service: wanted.service,
                    kind,
                    chat,
                    thing: named(thing),
                };
                let sending = contained(self.sends.send(alert)).await;
                sending.unwrap_or_else(|crash| {
                    tracing::error!(%crash, "telling a phone crashed; it is told later");
                    Sent::Later(READS_AGAIN)
                })
            }
            Ok(_) => {
                told.watched.knows(news);
                return true;
            }
            Err(Unreadable) => Sent::Later(READS_AGAIN),
        };
        match sent {
            Sent::Done => {
                told.failed = 0;
                told.watched.knows(news);
            }
            Sent::PhoneGone => {
                forget(self.phones.clone(), phone, &wanted.token).await;
                self.told.remove(phone);
                return false;
            }
            Sent::Later(wait) => told.quiet_for(wait, self.clock.unix_milliseconds()),
        }
        true
    }
}

type About = (AlertKind, Option<String>, String);

async fn about(
    sees: &dyn PhoneSees,
    phone: &CredentialId,
    news: News,
) -> Result<Option<About>, Unreadable> {
    Ok(match news {
        News::Waits(waiting) => {
            let thing = format!("{}/{}", waiting.chat, waiting.asked);
            Some((AlertKind::NeedsYou, Some(waiting.chat), thing))
        }
        News::Rests(chat) => {
            let ended = sees.ended(phone, &chat).await?;
            ended.map(|kind| (kind, Some(chat.clone()), chat))
        }
        News::Offered(invitation) => Some((AlertKind::Handoff, None, invitation)),
    })
}

async fn forget(phones: Arc<dyn PhoneAlerts>, phone: &str, token: &DeviceToken) {
    let (phone, token) = (phone.to_owned(), token.clone());
    let forgotten = nessa_telemetry::blocking(move || {
        let change = AlertChange {
            credential: &phone,
            request: "phone_gone",
            by: "apple",
        };
        phones.forget_gone(change, &token)
    });
    if !matches!(forgotten.await, Ok(Ok(()))) {
        tracing::warn!("a phone Apple no longer reaches is still kept");
    }
}
